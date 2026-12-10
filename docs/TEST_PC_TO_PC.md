# Prueba PC a PC de 4.0.0-dev

Esta guía usa la rama `phase2-4.0.0-dev`, no la release estable 0.3.9. Descarga los artefactos **Windows/Linux smoke** del mismo commit en [Quality baseline](https://github.com/joelbome30/reexaudio/actions/workflows/qa.yml) o compila ambos PC desde ese commit con `cargo build --locked --bins`. Los artefactos de CI son compilaciones de desarrollo. El ZIP de Linux incluye `install.py`; ejecútalo desde la carpeta extraída con `python3 install.py --bin-dir target/debug`.

## Preparación

1. Usa dos PC en la misma red local, o con conectividad IP directa. Anota el sistema operativo y la versión de cada uno, el commit y los dispositivos de audio.
2. Abre ReExAudio en el PC **B**. En Linux instala primero el servicio y cambia **Conexión** a **Wi-Fi local**. En ambos sistemas, selecciona los altavoces físicos en **Ajustes** y pulsa **Iniciar audio** si el servidor no está activo. Si A es Linux y va a usar `send-desktop`, inicia también el audio de A para habilitar su monitor de escritorio.
3. Copia el enlace `http://IP:53317/TOKEN?profile=...` de B. En el PC **A**, abre ReExAudio y pega el enlace en **PC a PC**, o ejecuta `~/.local/lib/reexaudio/reexaudio-peer '<enlace>' receive-desktop` en Linux. En PowerShell usa `& .\reexaudio-peer.exe '<enlace>' receive-desktop` desde la carpeta extraída.
4. Si no conecta, comprueba que B escucha en el puerto TCP 53317, que el firewall permite ReExAudio en la red privada y que A puede abrir la página del enlace en un navegador. El token del enlace da acceso al audio: compártelo solo con el PC de prueba.

El estado de la interfaz cambia a **PC remoto conectado · audio activo** cuando el transporte y los dispositivos locales están abiertos. **Conectando** indica que aún se está estableciendo el enlace o que se está reintentando. Un cierre por token incorrecto o dispositivo ausente debe mostrar un error, no quedarse como conexión activa.

Para los modos con micrófono, elige **Micrófono compartido con otros PC** en Ajustes del equipo que captura. Puedes usar el dispositivo predeterminado del sistema. Vuelve a abrir la sesión tras cambiarlo.

## Matriz mínima

Ejecuta cada fila con Windows↔Windows, Windows↔Linux y Linux↔Linux. Cambia A y B para comprobar ambos sentidos. Usa una fuente de audio conocida y baja el volumen antes de activar el micrófono.

| En A | Resultado esperado | Comprobación |
| --- | --- | --- |
| `receive-desktop` | Suena el escritorio de B en los altavoces de A | Reproduce música en B; no debe aumentar la latencia con el tiempo. |
| `receive-microphone` | Suena el micrófono de B en A | Habla en B y comprueba mute y corte al desconectar. |
| `send-desktop` | Suena el escritorio de A en los altavoces de B | Selecciona la salida física de B antes de conectar. |
| `send-microphone` | Suena el micrófono de A en B | Verifica que el canal sea mono y no se mezclen sesiones. |
| `duplex` | Cada PC oye el micrófono del otro | Usa auriculares para evitar eco acústico. |

Para todas las filas: corta la red y restablécela, detén y reinicia el servidor de B, prueba un token falso, cambia el dispositivo de salida, repite 20 conexiones y observa CPU/RAM. Registra tiempos reales de recuperación, cortes y errores. Para Android, repite PC→Android y Android→PC con la misma compilación del servidor. No conviertas una prueba de compilación en validación de audio o latencia.

## Límites actuales

El audio remoto se reproduce dentro de ReExAudio y todavía no aparece como micrófono/altavoz virtual del sistema. El Wi-Fi Direct nativo de Windows se implementó para Android y está pendiente de validación en equipos reales. El descubrimiento PC a PC, el cifrado y la prevención completa de eco acústico siguen pendientes. La prueba de integración automática de `tests/peer.rs` usa procesos de PCM controlados; valida el protocolo y los ejecutables, no el hardware.
