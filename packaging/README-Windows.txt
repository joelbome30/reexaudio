ReExAudio para Windows
======================

1. Extrae todos los archivos del ZIP en una carpeta.
2. Abre reexaudio.exe. Si Windows pregunta por acceso a la red local, permítelo.
3. Conecta el PC y el celular a la misma red Wi-Fi.
4. En el PC, pulsa «Iniciar audio» y escanea el QR desde ReExAudio para Android.
5. En Android, elige escuchar el PC, enviar el audio del celular o enviar el micrófono.

Mantén abierta la ventana del PC durante la sesión. Al cerrarla, el servidor se detiene.

La aplicación captura el audio del PC con WASAPI y lo envía a Android en formato PCM.
También reproduce en la salida seleccionada el audio enviado desde Android.
Windows guarda su configuración en %LOCALAPPDATA%\ReExAudio.

Wi-Fi Direct aún no está disponible en Windows. Usa la opción Wi-Fi local.
reexaudio-server.exe permite iniciar solo el servidor desde una terminal.
