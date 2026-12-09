//! Windows WASAPI loopback capture and speaker playback through CPAL.
//! The wire format remains 48 kHz signed 16-bit PCM: stereo PC audio, mono phone audio.
use anyhow::{Context, Result, bail};
use cpal::{
    SampleFormat, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
    },
};
use tokio::sync::mpsc;

const WIRE_RATE: f64 = 48_000.0;
const MAX_QUEUED_SAMPLES: usize = 12_000; // 250 ms of mono audio.
static CAPTURE_VOLUME: AtomicU16 = AtomicU16::new(100);

pub fn set_volume(volume: u16) {
    CAPTURE_VOLUME.store(volume.min(150), Ordering::Relaxed);
}

pub fn outputs() -> Result<Vec<String>> {
    let mut names = Vec::new();
    for device in cpal::default_host().output_devices()? {
        names.push(device.to_string());
    }
    Ok(names)
}

pub fn default_output() -> Option<String> {
    cpal::default_host()
        .default_output_device()
        .map(|device| device.to_string())
}

struct CaptureConverter {
    rate: f64,
    channels: usize,
    wire_channels: usize,
    input_frames: u64,
    next_output: f64,
    previous: [f32; 2],
}

impl CaptureConverter {
    fn convert<T: Copy>(&mut self, data: &[T], sample: impl Fn(T) -> f32) -> Vec<u8> {
        let mut pcm = Vec::with_capacity(data.len() * self.wire_channels * 2 / self.channels);
        let volume = CAPTURE_VOLUME.load(Ordering::Relaxed) as f32 / 100.0;
        for frame in data.chunks_exact(self.channels) {
            let left = sample(frame[0]);
            let right = if self.channels > 1 {
                sample(frame[1])
            } else {
                left
            };
            let position = self.input_frames as f64;
            while self.next_output <= position {
                let mix = if self.input_frames == 0 {
                    1.0
                } else {
                    (self.next_output - (position - 1.0)).clamp(0.0, 1.0) as f32
                };
                for channel in 0..self.wire_channels {
                    let (before, now) = if self.wire_channels == 1 {
                        (
                            (self.previous[0] + self.previous[1]) * 0.5,
                            (left + right) * 0.5,
                        )
                    } else {
                        (self.previous[channel], [left, right][channel])
                    };
                    let value = ((before + (now - before) * mix) * volume).clamp(-1.0, 1.0);
                    pcm.extend_from_slice(&((value * i16::MAX as f32) as i16).to_le_bytes());
                }
                self.next_output += self.rate / WIRE_RATE;
            }
            self.previous = [left, right];
            self.input_frames += 1;
        }
        pcm
    }
}

pub struct Capture {
    _stream: Stream,
    receiver: mpsc::Receiver<Vec<u8>>,
}

impl Capture {
    pub fn start(volume: u16) -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .context("Windows no tiene una salida de audio predeterminada")?;
        Self::start_device(device, volume, 2)
    }

    pub fn start_microphone(volume: u16) -> Result<Self> {
        let device = cpal::default_host()
            .default_input_device()
            .context("Windows no tiene un micrófono predeterminado")?;
        Self::start_device(device, volume, 1)
    }

    fn start_device(device: cpal::Device, volume: u16, wire_channels: usize) -> Result<Self> {
        set_volume(volume);
        let supported = if wire_channels == 1 {
            device.default_input_config()?
        } else {
            device.default_output_config()?
        };
        let config = supported.config();
        let channels = config.channels as usize;
        if channels == 0 {
            bail!("La salida de audio no tiene canales");
        }
        let (sender, receiver) = mpsc::channel(8);
        let converter = CaptureConverter {
            rate: config.sample_rate as f64,
            channels,
            wire_channels,
            input_frames: 0,
            next_output: 0.0,
            previous: [0.0; 2],
        };
        let error = |error| eprintln!("Captura WASAPI: {error}");
        let stream = match supported.sample_format() {
            SampleFormat::F32 => {
                let mut converter = converter;
                let sender = sender.clone();
                device.build_input_stream(
                    config,
                    move |data: &[f32], _| {
                        let pcm = converter.convert(data, |value| value);
                        if !pcm.is_empty() {
                            let _ = sender.try_send(pcm);
                        }
                    },
                    error,
                    None,
                )?
            }
            SampleFormat::I16 => {
                let mut converter = converter;
                let sender = sender.clone();
                device.build_input_stream(
                    config,
                    move |data: &[i16], _| {
                        let pcm = converter.convert(data, |value| value as f32 / 32768.0);
                        if !pcm.is_empty() {
                            let _ = sender.try_send(pcm);
                        }
                    },
                    error,
                    None,
                )?
            }
            SampleFormat::U16 => {
                let mut converter = converter;
                device.build_input_stream(
                    config,
                    move |data: &[u16], _| {
                        let pcm =
                            converter.convert(data, |value| (value as f32 - 32768.0) / 32768.0);
                        if !pcm.is_empty() {
                            let _ = sender.try_send(pcm);
                        }
                    },
                    error,
                    None,
                )?
            }
            other => bail!("Formato de captura WASAPI no compatible: {other:?}"),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            receiver,
        })
    }

    pub async fn recv(&mut self) -> Option<Vec<u8>> {
        self.receiver.recv().await
    }
}

struct PlaybackState {
    queue: VecDeque<i16>,
    phase: f64,
    current: f32,
    next: f32,
    step: f64,
}

impl PlaybackState {
    fn sample(&mut self) -> f32 {
        while self.phase >= 1.0 {
            self.current = self.next;
            self.next = self.queue.pop_front().unwrap_or(0) as f32 / 32768.0;
            self.phase -= 1.0;
        }
        let value = self.current + (self.next - self.current) * self.phase as f32;
        self.phase += self.step;
        value
    }
}

pub struct Playback {
    _stream: Stream,
    state: Arc<Mutex<PlaybackState>>,
}

impl Playback {
    pub fn start(output_name: &str) -> Result<Self> {
        let host = cpal::default_host();
        let device = if output_name.is_empty() {
            host.default_output_device()
        } else {
            host.output_devices()?
                .find(|device| device.to_string() == output_name)
        }
        .context("No se encontró la salida de audio seleccionada")?;
        let supported = device.default_output_config()?;
        let config = supported.config();
        let channels = config.channels as usize;
        if channels == 0 {
            bail!("La salida de audio no tiene canales");
        }
        let state = Arc::new(Mutex::new(PlaybackState {
            queue: VecDeque::with_capacity(MAX_QUEUED_SAMPLES),
            phase: 1.0,
            current: 0.0,
            next: 0.0,
            step: WIRE_RATE / config.sample_rate as f64,
        }));
        let error = |error| eprintln!("Reproducción WASAPI: {error}");
        let stream = match supported.sample_format() {
            SampleFormat::F32 => {
                let state = state.clone();
                device.build_output_stream(
                    config,
                    move |data: &mut [f32], _| {
                        let mut audio = state.lock().unwrap();
                        for frame in data.chunks_mut(channels) {
                            frame.fill(audio.sample());
                        }
                    },
                    error,
                    None,
                )?
            }
            SampleFormat::I16 => {
                let state = state.clone();
                device.build_output_stream(
                    config,
                    move |data: &mut [i16], _| {
                        let mut audio = state.lock().unwrap();
                        for frame in data.chunks_mut(channels) {
                            frame.fill((audio.sample() * i16::MAX as f32) as i16);
                        }
                    },
                    error,
                    None,
                )?
            }
            SampleFormat::U16 => {
                let state = state.clone();
                device.build_output_stream(
                    config,
                    move |data: &mut [u16], _| {
                        let mut audio = state.lock().unwrap();
                        for frame in data.chunks_mut(channels) {
                            frame.fill(((audio.sample() + 1.0) * 32767.5) as u16);
                        }
                    },
                    error,
                    None,
                )?
            }
            other => bail!("Formato de reproducción WASAPI no compatible: {other:?}"),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            state,
        })
    }

    pub fn enqueue(&self, bytes: &[u8]) -> Result<()> {
        if !bytes.len().is_multiple_of(2) {
            bail!("PCM mono s16le incompleto");
        }
        let mut audio = self.state.lock().unwrap();
        enqueue_pcm(&mut audio.queue, bytes);
        Ok(())
    }

    pub fn enqueue_stereo(&self, bytes: &[u8]) -> Result<()> {
        self.enqueue(&downmix_stereo(bytes)?)
    }
}

fn downmix_stereo(bytes: &[u8]) -> Result<Vec<u8>> {
    if !bytes.len().is_multiple_of(4) {
        bail!("PCM estéreo s16le incompleto");
    }
    let mono = bytes
        .chunks_exact(4)
        .flat_map(|frame| {
            let left = i16::from_le_bytes([frame[0], frame[1]]) as i32;
            let right = i16::from_le_bytes([frame[2], frame[3]]) as i32;
            ((left + right) / 2) as i16
        })
        .flat_map(i16::to_le_bytes)
        .collect::<Vec<_>>();
    Ok(mono)
}

fn enqueue_pcm(queue: &mut VecDeque<i16>, bytes: &[u8]) {
    let samples = bytes.as_chunks::<2>().0;
    let samples = &samples[samples.len().saturating_sub(MAX_QUEUED_SAMPLES)..];
    let discard = (queue.len() + samples.len()).saturating_sub(MAX_QUEUED_SAMPLES);
    queue.drain(..discard);
    queue.extend(samples.iter().map(|sample| i16::from_le_bytes(*sample)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_packet_keeps_only_the_newest_samples() {
        let mut queue = VecDeque::with_capacity(MAX_QUEUED_SAMPLES);
        let capacity = queue.capacity();
        queue.extend([1, 2, 3]);
        let bytes = (0..MAX_QUEUED_SAMPLES + 100)
            .flat_map(|sample| (sample as i16).to_le_bytes())
            .collect::<Vec<_>>();
        enqueue_pcm(&mut queue, &bytes);
        assert_eq!(queue.len(), MAX_QUEUED_SAMPLES);
        assert_eq!(queue.front(), Some(&(100_i16)));
        assert_eq!(queue.back(), Some(&((MAX_QUEUED_SAMPLES + 99) as i16)));
        assert_eq!(queue.capacity(), capacity);
    }

    #[test]
    fn stereo_downmix_preserves_frame_alignment_and_avoids_overflow() {
        let pcm = [i16::MAX, i16::MAX, i16::MIN, i16::MAX]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect::<Vec<_>>();
        let mixed = downmix_stereo(&pcm).unwrap();
        assert_eq!(mixed.len(), 4);
        assert_eq!(i16::from_le_bytes([mixed[0], mixed[1]]), i16::MAX);
        assert_eq!(i16::from_le_bytes([mixed[2], mixed[3]]), 0);
        assert!(downmix_stereo(&pcm[..3]).is_err());
    }
}
