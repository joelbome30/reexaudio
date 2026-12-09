use anyhow::{Result, bail};
use reexaudio::{
    config::Profile,
    peer::{Mode, Source},
};

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() != 3 {
        bail!(
            "Uso: reexaudio-peer ws://IP:53317/TOKEN <receive-desktop|receive-microphone|send-desktop|send-microphone|duplex>"
        );
    }
    let mode = match args[2].as_str() {
        "receive-desktop" => Mode::Receive(Source::Desktop),
        "receive-microphone" => Mode::Receive(Source::Microphone),
        "send-desktop" => Mode::Send(Source::Desktop),
        "send-microphone" => Mode::Send(Source::Microphone),
        "duplex" => Mode::Duplex,
        _ => bail!("Modo desconocido: {}", args[2]),
    };
    reexaudio::peer::run(&args[1], mode, Profile::Balanced).await
}
