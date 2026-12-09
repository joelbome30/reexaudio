ReExAudio para Windows
======================

1. Extrae todos los archivos del ZIP en una carpeta.
2. Para usarlo sin instalar, abre reexaudio.exe.
   Para añadirlo al menú Inicio, abre PowerShell en esta carpeta y ejecuta:
   powershell -NoProfile -ExecutionPolicy Bypass -File .\Install-ReExAudio.ps1
   Esto copia la app a tu perfil de usuario; no requiere permisos de administrador.
   Si Windows pregunta por acceso a la red local, permítelo.
3. Conecta el PC y el celular a la misma red Wi-Fi.
4. En el PC, pulsa «Iniciar audio» y escanea el QR desde ReExAudio para Android.
5. En Android, elige escuchar el PC, enviar el audio del celular o enviar el micrófono.

Mantén abierta la ventana del PC durante la sesión. Al cerrarla, el servidor se detiene.

La aplicación captura el audio del PC con WASAPI y lo envía a Android en formato PCM.
También reproduce en la salida seleccionada el audio enviado desde Android.
Windows guarda su configuración en %LOCALAPPDATA%\ReExAudio.

Wi-Fi Direct aún no está disponible en Windows. Usa la opción Wi-Fi local.
reexaudio-server.exe permite iniciar solo el servidor desde una terminal.
reexaudio-peer.exe permite conectar dos PC con el enlace de emparejamiento:
  reexaudio-peer.exe ws://IP:53317/TOKEN duplex
Modos: receive-desktop, receive-microphone, send-desktop, send-microphone, duplex.
