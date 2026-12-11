package com.joel.redmiaudio;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ServiceInfo;
import android.media.AudioAttributes;
import android.media.AudioFormat;
import android.media.AudioPlaybackCaptureConfiguration;
import android.media.AudioRecord;
import android.media.AudioTrack;
import android.media.MediaRecorder;
import android.media.projection.MediaProjection;
import android.media.projection.MediaProjectionManager;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.TimeUnit;
import okhttp3.OkHttpClient;
import okhttp3.Request;
import okhttp3.Response;
import okhttp3.WebSocket;
import okhttp3.WebSocketListener;
import okio.ByteString;

public class AudioService extends Service {
    public static final String PLAY = "com.joel.redmiaudio.PLAY";
    public static final String SEND_MIC = "com.joel.redmiaudio.SEND_MIC";
    public static final String SEND_INTERNAL = "com.joel.redmiaudio.SEND_INTERNAL";
    public static final String STOP = "com.joel.redmiaudio.STOP";
    public static final String TOGGLE_PAUSE = "com.joel.redmiaudio.TOGGLE_PAUSE";
    public static volatile String mode = "Detenido";
    public static volatile String connectionStatus = "Detenido";
    public static volatile String activePairing = "";
    static volatile String activeDirection = "";
    static volatile boolean playbackPaused;
    private static volatile int level;
    private static volatile long levelAt;

    private static final OkHttpClient CLIENT = new OkHttpClient.Builder()
            .connectTimeout(8, TimeUnit.SECONDS).pingInterval(15, TimeUnit.SECONDS).build();
    private static volatile AudioTrack currentTrack;
    private final Handler reconnectHandler = new Handler(Looper.getMainLooper());
    private volatile boolean running;
    private volatile WebSocket socket;
    private volatile Thread worker;
    private volatile long playbackWorkerSession = -1;
    private volatile AudioRecord recorder;
    private volatile MediaProjection projection;
    private PowerManager.WakeLock wakeLock;
    private WifiManager.WifiLock wifiLock;
    private final ArrayBlockingQueue<byte[]> queue = new ArrayBlockingQueue<>(12);
    private int bufferChunks;
    private int maxQueueChunks;
    private int profile;
    private boolean directNetwork;
    private volatile long session;

    @Override public IBinder onBind(Intent intent) { return null; }

    public static void setVolume(float volume) {
        AudioTrack track = currentTrack;
        if (track != null) track.setVolume(volume);
    }

    static int audioLevel() {
        return android.os.SystemClock.elapsedRealtime() - levelAt < 300 ? level : 0;
    }

    private static void sampleLevel(byte[] samples, int length) {
        long now = android.os.SystemClock.elapsedRealtime();
        if (now - levelAt < 80) return;
        int peak = 0;
        for (int i = 0; i + 1 < length; i += 2) {
            int sample = (short) ((samples[i] & 255) | (samples[i + 1] << 8));
            peak = Math.max(peak, Math.abs(sample));
        }
        level = Math.min(100, Math.round((float) Math.sqrt(peak / 32768.0) * 100));
        levelAt = now;
    }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && TOGGLE_PAUSE.equals(intent.getAction())) {
            if (running && PLAY.equals(activeDirection)) {
                playbackPaused = !playbackPaused;
                if (playbackPaused) {
                    queue.clear();
                    level = 0;
                }
            }
            return START_NOT_STICKY;
        }
        if (intent == null || STOP.equals(intent.getAction())) {
            connectionStatus = "Detenido";
            DirectWifi.endTemporaryConnection();
            stopSelf();
            return START_NOT_STICKY;
        }
        cleanup();
        String action = intent.getAction();
        String pairing = intent.getStringExtra("pairing");
        if (pairing == null || !(PLAY.equals(action) || SEND_MIC.equals(action) || SEND_INTERNAL.equals(action))) {
            stopSelf();
            return START_NOT_STICKY;
        }
        profile = Math.max(0, Math.min(2, intent.getIntExtra("buffer", 1)));
        bufferChunks = new int[]{4, 4, 3}[profile];
        maxQueueChunks = new int[]{8, 9, 10}[profile];
        directNetwork = intent.getBooleanExtra("directNetwork", false);
        running = true;
        activeDirection = action;
        session++;
        long activeSession = session;
        mode = PLAY.equals(action) ? "Escuchando el PC" :
                (SEND_MIC.equals(action) ? "Enviando micrófono" : "Enviando audio del celular");
        connectionStatus = "Conectando";
        int type = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION;
        if (PLAY.equals(action)) {
            type = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK;
        } else if (SEND_MIC.equals(action)) {
            type = Build.VERSION.SDK_INT >= 30 ? ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
                    : ServiceInfo.FOREGROUND_SERVICE_TYPE_NONE;
        }
        startForeground(1, notification(mode), type);
        holdAwake();

        try {
            if (PLAY.equals(action)) {
                createPlayer(intent.getFloatExtra("volume", 1f));
            } else {
                createRecorder(action, intent, activeSession);
            }
        } catch (Exception error) {
            Log.e("RedmiAudio", "Unable to start audio", error);
            mode = "Error al iniciar audio: " + error.getMessage();
            connectionStatus = mode;
            stopSelf();
            return START_NOT_STICKY;
        }

        String endpoint = PLAY.equals(action) ? "/listen" : "/send";
        String profileName = new String[]{"performance", "balanced", "quality"}[profile];
        Request request;
        try {
            request = new Request.Builder().url(pairing.replaceFirst("^http", "ws")
                    + endpoint + "?profile=" + profileName).build();
        } catch (IllegalArgumentException error) {
            connectionStatus = "El enlace del PC no es válido. Escanea un QR nuevo.";
            stopSelf();
            return START_NOT_STICKY;
        }
        activePairing = pairing;
        int[] reconnectAttempts = {0};
        connectSocket(request, action, activeSession, reconnectAttempts, reconnectHandler);
        return START_NOT_STICKY;
    }

    private void connectSocket(Request request, String action, long activeSession,
                               int[] reconnectAttempts, Handler reconnectHandler) {
        boolean[] failed = {false};
        OkHttpClient client = CLIENT;
        if (directNetwork) {
            if (DirectWifi.internetRestricted) {
                connectionStatus = DirectWifi.status;
                stopSelf();
                return;
            }
            android.net.Network network = DirectWifi.networkFor(activePairing);
            if (network == null) {
                if (!scheduleReconnect(request, action, activeSession, reconnectAttempts, reconnectHandler)) {
                    connectionStatus = "Se perdió la red directa. Vuelve a escanear el QR.";
                    stopSelf();
                }
                return;
            }
            client = CLIENT.newBuilder().socketFactory(network.getSocketFactory())
                    .proxy(java.net.Proxy.NO_PROXY).build();
        }
        socket = client.newWebSocket(request, new WebSocketListener() {
            @Override public void onOpen(WebSocket webSocket, Response response) {
                if (activeSession != session || !running) return;
                connectionStatus = "Conectado";
                reconnectHandler.postDelayed(() -> {
                    if (activeSession == session && socket == webSocket && !failed[0])
                        reconnectAttempts[0] = 0;
                }, 30000);
                if (PLAY.equals(action)) startPlaybackWorker();
                else startCaptureWorker(webSocket);
            }

            @Override public void onMessage(WebSocket webSocket, ByteString bytes) {
                if (activeSession != session || !running || socket != webSocket || !PLAY.equals(action)
                        || playbackPaused || bytes.size() % 4 != 0) return;
                while (queue.size() >= maxQueueChunks) queue.poll();
                queue.offer(bytes.toByteArray());
            }

            @Override public void onFailure(WebSocket webSocket, Throwable error, Response response) {
                if (activeSession == session && running && socket == webSocket) {
                    Log.e("RedmiAudio", "Connection failed", error);
                    failed[0] = true;
                    socket = null;
                    if (response != null && (response.code() == 404 || response.code() == 409)) {
                        connectionStatus = response.code() == 404 ? "Escanea un QR actualizado del PC."
                                : "El PC rechazó esta dirección de audio. Revisa los ajustes de audio.";
                        stopSelf();
                        return;
                    }
                    if (scheduleReconnect(request, action, activeSession,
                            reconnectAttempts, reconnectHandler)) return;
                    mode = "No se pudo conectar al PC";
                    connectionStatus = "No se pudo conectar al PC: " + error.getMessage();
                    stopSelf();
                }
            }
            @Override public void onClosed(WebSocket webSocket, int code, String reason) {
                if (activeSession == session && running && socket == webSocket) {
                    failed[0] = true;
                    socket = null;
                    if (scheduleReconnect(request, action, activeSession,
                            reconnectAttempts, reconnectHandler)) return;
                    connectionStatus = "El PC cerró la conexión";
                    stopSelf();
                }
            }
        });
    }

    private boolean scheduleReconnect(Request request, String action, long activeSession,
                                               int[] attempts, Handler handler) {
        if (attempts[0] >= 5) return false;
        int attempt = ++attempts[0];
        long delay = Math.min(15000L, 1000L << (attempt - 1));
        connectionStatus = "Reconectando con el PC… (" + attempt + "/5)";
        if (PLAY.equals(action)) queue.clear();
        handler.postDelayed(() -> {
            if (activeSession == session && running) {
                connectSocket(request, action, activeSession, attempts, handler);
            }
        }, delay);
        return true;
    }

    private Notification notification(String text) {
        NotificationManager manager = getSystemService(NotificationManager.class);
        manager.createNotificationChannel(new NotificationChannel("reexaudio", "ReExAudio",
                NotificationManager.IMPORTANCE_LOW));
        PendingIntent open = PendingIntent.getActivity(this, 1, new Intent(this, MainActivity.class),
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        PendingIntent stop = PendingIntent.getService(this, 2,
                new Intent(this, AudioService.class).setAction(STOP),
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        return new Notification.Builder(this, "reexaudio")
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentTitle("ReExAudio")
                .setContentText(text)
                .setContentIntent(open)
                .setOngoing(true)
                .addAction(android.R.drawable.ic_media_pause, "Detener", stop)
                .build();
    }

    private void holdAwake() {
        PowerManager power = getSystemService(PowerManager.class);
        wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RedmiAudio:stream");
        wakeLock.acquire();
        WifiManager wifi = getSystemService(WifiManager.class);
        wifiLock = wifi.createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "RedmiAudio:network");
        wifiLock.acquire();
    }

    private void createPlayer(float volume) {
        int min = AudioTrack.getMinBufferSize(48000, AudioFormat.CHANNEL_OUT_STEREO,
                AudioFormat.ENCODING_PCM_16BIT);
        AudioFormat format = new AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setSampleRate(48000).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).build();
        AudioTrack track = new AudioTrack.Builder()
                .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
                .setAudioFormat(format)
                .setTransferMode(AudioTrack.MODE_STREAM)
                .setBufferSizeInBytes(Math.max(min, new int[]{8192, 16384, 32768}[profile]))
                .setPerformanceMode(profile == 2 ? AudioTrack.PERFORMANCE_MODE_NONE :
                        AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
                .build();
        if (track.getState() != AudioTrack.STATE_INITIALIZED) throw new IllegalStateException("AudioTrack");
        track.setVolume(volume);
        currentTrack = track;
    }

    private void startPlaybackWorker() {
        long activeSession = session;
        if (worker != null && worker.isAlive() && playbackWorkerSession == activeSession) return;
        Thread previous = worker;
        if (previous != null) previous.interrupt();
        playbackWorkerSession = activeSession;
        worker = new Thread(() -> {
            android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_AUDIO);
            try {
                boolean prebuffering = true;
                boolean paused = false;
                int target = bufferChunks;
                int packetMillis = new int[]{10, 20, 40}[profile];
                int underruns = 0;
                while (running && activeSession == session) {
                    AudioTrack track = currentTrack;
                    if (track == null || activeSession != session) return;
                    if (playbackPaused) {
                        if (!paused) {
                            track.pause();
                            track.flush();
                            queue.clear();
                            prebuffering = true;
                            paused = true;
                        }
                        Thread.sleep(40);
                        continue;
                    }
                    paused = false;
                    if (prebuffering) {
                        if (queue.size() < target) {
                            Thread.sleep(5);
                            continue;
                        }
                        underruns = track.getUnderrunCount();
                        track.play();
                        prebuffering = false;
                    }
                    byte[] data = queue.poll(Math.max(40, packetMillis * 2), TimeUnit.MILLISECONDS);
                    if (!running || activeSession != session) return;
                    if (playbackPaused) continue;
                    if (data == null) {
                        if (track.getUnderrunCount() != underruns) {
                            track.pause();
                            target = Math.min(target + 1, maxQueueChunks - 1);
                            prebuffering = true;
                        }
                        continue;
                    }
                    for (int offset = 0; offset < data.length && running && activeSession == session;) {
                        int written = track.write(data, offset, data.length - offset, AudioTrack.WRITE_BLOCKING);
                        if (written <= 0) {
                            if (running && activeSession == session) {
                                connectionStatus = "Error de reproducción: " + written;
                                stopSelf();
                            }
                            return;
                        }
                        offset += written;
                    }
                    if (!playbackPaused && activeSession == session) sampleLevel(data, data.length);
                }
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            } catch (IllegalStateException error) {
                if (running && activeSession == session) {
                    Log.e("RedmiAudio", "Playback failed", error);
                    connectionStatus = "No se pudo mantener la salida de audio.";
                    stopSelf();
                }
            }
        }, "RedmiAudioPlayback");
        worker.start();
    }

    private void createRecorder(String action, Intent intent, long activeSession) {
        if (checkSelfPermission(android.Manifest.permission.RECORD_AUDIO)
                != PackageManager.PERMISSION_GRANTED) {
            throw new SecurityException("Falta permiso para grabar audio");
        }
        int min = AudioRecord.getMinBufferSize(48000, AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT);
        AudioFormat format = new AudioFormat.Builder().setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                .setSampleRate(48000).setChannelMask(AudioFormat.CHANNEL_IN_MONO).build();
        AudioRecord.Builder builder = new AudioRecord.Builder().setAudioFormat(format)
                .setBufferSizeInBytes(Math.max(min, 8192));
        if (SEND_MIC.equals(action)) {
            builder.setAudioSource(MediaRecorder.AudioSource.MIC);
        } else {
            Intent data = (Intent) intent.getParcelableExtra("projectionData");
            if (data == null) throw new IllegalArgumentException("Falta permiso de captura");
            MediaProjectionManager manager = getSystemService(MediaProjectionManager.class);
            projection = manager.getMediaProjection(intent.getIntExtra("projectionCode", 0), data);
            projection.registerCallback(new MediaProjection.Callback() {
                @Override public void onStop() {
                    if (running && activeSession == session) stopSelf();
                }
            }, new Handler(Looper.getMainLooper()));
            AudioPlaybackCaptureConfiguration capture = new AudioPlaybackCaptureConfiguration.Builder(projection)
                    .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
                    .addMatchingUsage(AudioAttributes.USAGE_GAME)
                    .build();
            builder.setAudioPlaybackCaptureConfig(capture);
        }
        recorder = builder.build();
        if (recorder.getState() != AudioRecord.STATE_INITIALIZED) throw new IllegalStateException("AudioRecord");
        recorder.startRecording();
    }

    private void startCaptureWorker(WebSocket webSocket) {
        AudioRecord activeRecorder = recorder;
        Thread previous = worker;
        if (previous != null) previous.interrupt();
        worker = new Thread(() -> {
            byte[] buffer = new byte[new int[]{960, 1920, 3840}[profile]];
            try {
                while (running && socket == webSocket && activeRecorder != null) {
                    int count = activeRecorder.read(buffer, 0, buffer.length, AudioRecord.READ_BLOCKING);
                    if (count <= 0) break;
                    if (!running || socket != webSocket) break;
                    if (webSocket.queueSize() < 262144) {
                        if (!webSocket.send(ByteString.of(buffer, 0, count))) {
                            webSocket.cancel();
                            break;
                        }
                        if (socket == webSocket) sampleLevel(buffer, count);
                    }
                }
            } catch (IllegalStateException error) {
                if (running && socket == webSocket) {
                    Log.e("RedmiAudio", "Audio capture stopped unexpectedly", error);
                    webSocket.cancel();
                }
            }
        }, "RedmiAudioCapture");
        worker.start();
    }

    private void cleanup() {
        running = false;
        session++;
        reconnectHandler.removeCallbacksAndMessages(null);
        activePairing = "";
        activeDirection = "";
        playbackPaused = false;
        level = 0;
        levelAt = 0;
        WebSocket oldSocket = socket;
        socket = null;
        if (oldSocket != null) oldSocket.cancel();
        Thread oldWorker = worker;
        worker = null;
        if (oldWorker != null) oldWorker.interrupt();
        AudioRecord oldRecorder = recorder;
        recorder = null;
        if (oldRecorder != null) {
            try { oldRecorder.stop(); } catch (IllegalStateException ignored) {}
            oldRecorder.release();
        }
        AudioTrack oldTrack = currentTrack;
        currentTrack = null;
        if (oldTrack != null) {
            oldTrack.pause();
            oldTrack.flush();
            oldTrack.release();
        }
        if (projection != null) {
            projection.stop();
            projection = null;
        }
        if (wakeLock != null && wakeLock.isHeld()) wakeLock.release();
        if (wifiLock != null && wifiLock.isHeld()) wifiLock.release();
        queue.clear();
    }

    @Override public void onDestroy() {
        cleanup();
        if ("Conectado".equals(connectionStatus) || "Conectando".equals(connectionStatus))
            connectionStatus = "Conexión terminada";
        mode = "Detenido";
        super.onDestroy();
    }
}
