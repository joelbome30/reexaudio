<div align="center">
  <img src="docs/images/logo-readme.svg" width="200" alt="Logo de ReExAudio: dinosaurio con ondas de audio">
  <h1>ReExAudio</h1>
  <p>Audio entre Windows, Linux y Android. Escucha el PC desde el teléfono o envía el micrófono y el audio del teléfono al PC.</p>
  <p><a href="https://github.com/joelbome30/reexaudio/releases"><strong>Descargas · Releases</strong></a> · <a href="https://github.com/joelbome30/reexaudio/releases/latest">Última versión</a></p>
</div>

## Empezar

1. Instala ReExAudio en Windows o Linux y en Android.
2. En el PC, elige la conexión, pulsa **Iniciar audio** y muestra el QR. En Windows se usa **Wi-Fi local**.
3. Escanea el QR desde Android y elige **Escuchar el PC**, **Enviar audio del celular** o **Enviar micrófono**.

En Linux, Wi-Fi Direct conecta los equipos sin router. Para Wi-Fi local, ambos deben estar en la misma red. El escáner QR de Android funciona en vivo y no guarda fotos; también puedes pegar el enlace de emparejamiento.

## Audio

| Perfil | Búfer de captura | Búfer de reproducción | Para qué sirve |
| --- | ---: | ---: | --- |
| Rendimiento | 10 ms | 15 ms | Menor retardo, red estable |
| Equilibrado | 20 ms | 40 ms | Opción inicial |
| Calidad | 40 ms | 80 ms | Más tolerancia a fluctuaciones |

Son objetivos de búfer, no la latencia total. El audio es PCM a 48 kHz. **Enviar sonido del PC** captura el audio de las aplicaciones; desactívalo si solo recibirás audio desde Android. Al detener el servicio, ReExAudio restaura la salida de audio anterior.

## Descargas

Descarga el ZIP de Windows, los paquetes Linux y el APK desde [GitHub Releases](https://github.com/joelbome30/reexaudio/releases). También puedes descargar el APK desde el enlace de emparejamiento cuando el servidor está activo.

La versión 0.3.9 está en [Releases](https://github.com/joelbome30/reexaudio/releases/tag/v0.3.9).

### PC a PC en desarrollo (rama `phase2-4.0.0-dev`)

Inicia ReExAudio en el PC al que vas a conectar y copia su enlace de emparejamiento en el otro PC. El cliente `reexaudio-peer` acepta el enlace HTTP del QR y los modos `receive-desktop`, `receive-microphone`, `send-desktop`, `send-microphone` y `duplex`. Por ejemplo:

```text
~/.local/lib/reexaudio/reexaudio-peer 'http://192.168.1.20:53317/TOKEN?profile=balanced' duplex
```

`duplex` intercambia micrófonos en ambos sentidos; así evita la realimentación digital de la captura de altavoces. Para escuchar el escritorio remoto usa `receive-desktop` de forma independiente. También puedes pegar el enlace en la sección **PC a PC** de la ventana. En Linux, selecciona **Wi-Fi local** antes de copiar el enlace para otro PC y elige una salida física antes de escuchar. Esta función preliminar reintenta cortes de transporte con backoff; aún no incluye descubrimiento automático ni dispositivos de audio virtuales del sistema. Sigue la [guía de prueba PC a PC](docs/TEST_PC_TO_PC.md) para comprobar cada combinación.

## Compilar

### Windows

Descarga el ZIP para Windows desde Releases y extráelo. Abre `reexaudio.exe` para usarlo sin instalar. Para añadir ReExAudio al menú Inicio, ejecuta `powershell -NoProfile -ExecutionPolicy Bypass -File .\Install-ReExAudio.ps1` desde la carpeta extraída. Permite el acceso a la red local cuando Windows lo solicite. El PC y Android deben estar en la misma red Wi-Fi. El servidor está integrado en la ventana; también puedes usar `reexaudio-server.exe` desde una terminal.

Para compilarlo necesitas Rust/Cargo 1.92+ y Visual Studio Build Tools con C++. Ejecuta `cargo build --release --locked --bins`. El audio usa WASAPI del sistema, sin instalar PulseAudio ni herramientas externas.

### Linux

Necesitas Rust/Cargo 1.92+, un compilador C, `pkg-config`, Fontconfig y dependencias gráficas de Winit. Para ejecutar el audio se requieren PipeWire con `pipewire-pulse` o PulseAudio, `pactl`, `parec`, `pacat` y systemd de usuario. Wi-Fi Direct usa NetworkManager, `nmcli`, `iw` y `wpa_supplicant`.

```bash
git clone https://github.com/joelbome30/reexaudio.git
cd reexaudio
cargo build --release --locked -j 2
python3 install.py
```

### Android

Requiere JDK 17 y Android SDK 35. Incluye Gradle Wrapper 8.13.

```bash
cd android
./gradlew assembleDebug
```

El APK queda en `android/app/build/outputs/apk/debug/app-debug.apk`.

## Estado y compatibilidad

- **Escritorio:** Windows y Linux x86-64; Rust + Slint.
- **Android:** Java nativo; Android 10 o posterior.
- **Windows:** Wi-Fi local; Wi-Fi Direct aún no disponible. La captura de sonido usa WASAPI y puede incluir el audio del celular que reproduzcas en la misma salida; desactiva **Enviar sonido del PC** cuando solo recibas audio del celular.
- **macOS:** todavía no disponible.
- **Red:** puerto 53317; hasta ocho sesiones de audio.
- **Privacidad:** no requiere servidores externos. El token protege el emparejamiento; el transporte local no está cifrado.

El proyecto conserva las rutas WebSocket y el formato de audio que usa la app Android. Consulta [THIRD_PARTY.md](THIRD_PARTY.md) para licencias y atribuciones.

## Desarrollo

```bash
cargo fmt --all -- --check
cargo test --locked --no-default-features -j 2
cargo check --locked --bin reexaudio -j 2
```

Para diagnóstico del servicio: `journalctl --user -u redmi-audio.service -n 60`. No publiques el token ni el QR de emparejamiento.
