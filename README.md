<div align="center">
  <img src="docs/images/logo-readme.svg" width="200" alt="Logo de ReExAudio: dinosaurio con ondas de audio">
  <h1>ReExAudio</h1>
  <p>Audio entre Windows, Linux y Android. Escucha el PC desde el teléfono o envía el micrófono y el audio del teléfono al PC.</p>
  <p><a href="https://github.com/joelbome30/reexaudio/releases"><strong>Descargas · Releases</strong></a> · <a href="https://github.com/joelbome30/reexaudio/releases/latest">Última versión</a></p>
</div>

## ReExAudio 4.0.4

- **Audio** en Android reúne el volumen, la dirección de audio y un medidor de señal real. Puedes pausar la escucha y detener la sesión desde cualquier pestaña.
- **Audio** en el PC separa el envío, la salida de recepción y el micrófono compartido. **Diagnóstico** muestra el estado de emparejamiento y la actividad disponible.
- Temas claro, oscuro, AMOLED y del sistema. Android conserva los estilos Burbuja y Bloque.
- Android protege la conexión a Internet al unirse por Wi-Fi Direct a un PC Windows. Si el teléfono solo admite una red Wi-Fi, recomienda usar Wi-Fi local.

### Versión 4.0.2

- Corregida la búsqueda de celulares por Wi-Fi Direct en Windows y mejorados los mensajes de emparejamiento.
- Reorganizadas las pantallas de escritorio y los controles de audio.
- Ajustado el logo en Android y su icono de inicio para conservar sus proporciones.

### Versión 4.0.1

- **Añadido:** nueva interfaz de escritorio con navegación por Inicio, Dispositivos, Audio, Diagnóstico y Ajustes.
- **Corregido:** en Windows el servidor se inicia al abrir la app; el QR se muestra cuando ya está listo.
- **Añadido:** silencio automático de los altavoces del PC durante el envío a Android en Windows 11 24H2 o posterior, con restauración al desconectar y recuperación si el controlador silencia también la captura.

### Versión 4.0.0

- **Añadido:** audio PC a PC entre Windows y Linux para enviar, recibir o intercambiar micrófonos; selección de micrófono y altavoces, controles en la ventana y reconexión automática.
- **Añadido:** conexión Wi-Fi Direct para Windows y emparejamiento por QR con Android.
- **Corregido:** Android acepta el QR Direct de Windows, conserva la conexión al reabrir la app y evita que una captura antigua detenga una nueva.

## Empezar

1. Instala ReExAudio en Windows o Linux y en Android.
2. En Windows, el servidor inicia al abrir ReExAudio. Elige la conexión y muestra el QR. En Linux, pulsa **Iniciar audio**.
3. Escanea el QR desde Android y elige **Escuchar el PC**, **Enviar audio del celular** o **Enviar micrófono**.

Wi-Fi Direct conecta los equipos sin router cuando ambos dispositivos lo admiten. Para Wi-Fi local, ambos deben estar en la misma red. El escáner QR de Android funciona en vivo y no guarda fotos; también puedes pegar el enlace de emparejamiento.

En Windows, elige **Wi-Fi Direct** y escanea el QR desde ReExAudio en Android. Acepta la solicitud de red si Android la muestra. Si el teléfono solo puede mantener una red Wi-Fi, cambia el PC a **Wi-Fi local** y escanea su nuevo QR para conservar Internet. Si necesitas usar Wi-Fi Direct de todas formas, pulsa **Conectar de todos modos** en Android. El permiso dura un intento y la red directa se libera al detener el audio. En Linux, sigue las instrucciones que aparecen junto al QR.

## Audio

| Perfil | Búfer de captura | Búfer de reproducción | Para qué sirve |
| --- | ---: | ---: | --- |
| Rendimiento | 10 ms | 15 ms | Menor retardo, red estable |
| Equilibrado | 20 ms | 40 ms | Opción inicial |
| Calidad | 40 ms | 80 ms | Más tolerancia a fluctuaciones |

Son objetivos de búfer, no la latencia total. El audio es PCM a 48 kHz. **Enviar sonido del PC** captura el audio de las aplicaciones; desactívalo si solo recibirás audio desde Android. Al detener el servicio, ReExAudio restaura la salida de audio anterior.

## Descargas

Descarga el ZIP de Windows, los paquetes Linux y el APK desde [GitHub Releases](https://github.com/joelbome30/reexaudio/releases). También puedes descargar el APK desde el enlace de emparejamiento cuando el servidor está activo.

### PC a PC

Inicia ReExAudio en el PC al que vas a conectar y copia su enlace de emparejamiento en el otro PC. El cliente `reexaudio-peer` acepta el enlace HTTP del QR y los modos `receive-desktop`, `receive-microphone`, `send-desktop`, `send-microphone` y `duplex`. Por ejemplo:

```text
~/.local/lib/reexaudio/reexaudio-peer 'http://192.168.1.20:53317/TOKEN?profile=balanced' duplex
```

`duplex` intercambia micrófonos en ambos sentidos; así evita la realimentación digital de la captura de altavoces. Para escuchar el escritorio remoto usa `receive-desktop` de forma independiente. También puedes pegar el enlace en la sección **PC a PC** de la ventana. En Linux, selecciona **Wi-Fi local** antes de copiar el enlace para otro PC y elige una salida física antes de escuchar. La conexión se reintenta automáticamente tras un corte. El audio remoto se reproduce dentro de ReExAudio y no aparece como dispositivo virtual en otras aplicaciones.

## Compilar

### Windows

Descarga el ZIP para Windows desde Releases y extráelo. Abre `reexaudio.exe` para usarlo sin instalar. Para añadir ReExAudio al menú Inicio, ejecuta `powershell -NoProfile -ExecutionPolicy Bypass -File .\Install-ReExAudio.ps1` desde la carpeta extraída. Permite el acceso a la red local cuando Windows lo solicite. Para Wi-Fi local, el PC y Android deben estar en la misma red; Wi-Fi Direct requiere adaptadores compatibles. El servidor está integrado en la ventana; también puedes usar `reexaudio-server.exe` desde una terminal.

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
- **Windows:** Wi-Fi local y ruta Wi-Fi Direct con adaptadores compatibles. La captura de sonido usa WASAPI y puede incluir el audio del celular que reproduzcas en la misma salida; desactiva **Enviar sonido del PC** cuando solo recibas audio del celular. En Windows 11 24H2 o posterior, al enviar sonido del PC la app silencia sus altavoces y restaura su estado al terminar. Si el controlador también silencia la captura, la app vuelve a activar los altavoces para conservar el audio remoto. En versiones anteriores mantiene el sonido local.
- **macOS:** todavía no disponible.
- **Red:** puerto 53317; hasta ocho sesiones de audio.
- **Privacidad:** no requiere servidores externos. El token protege el emparejamiento; el transporte local no está cifrado.

El proyecto conserva las rutas WebSocket y el formato de audio que usa la app Android. Consulta [THIRD_PARTY.md](THIRD_PARTY.md) para licencias y atribuciones.
