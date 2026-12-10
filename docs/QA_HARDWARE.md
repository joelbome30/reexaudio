# Validación de hardware para ReExAudio

Usa binarios y APK del **mismo commit**. Los artefactos temporales de la CI `Quality baseline` sirven para ensayos; una release requiere probar sus paquetes definitivos otra vez. Anota modelo de dispositivo, versión de sistema, adaptador de red/audio, tipo de red, perfil y commit. No marques PASS por una compilación.

## Fase 1: 0.3.9

| Caso | Equipos | Procedimiento | Evidencia mínima |
| --- | --- | --- | --- |
| PC→Android | Windows 10/11 y Linux; Android 10+ | Conectar en red local, reproducir audio en el PC, escuchar en Android y cambiar los tres perfiles. | Sonido correcto, cortes, latencia medida y CPU/RAM de ambos procesos. |
| Micrófono Android→PC | Ambas plataformas de PC | Enviar voz durante cinco minutos y cambiar salida física del PC. | Voz recibida, ausencia de bloqueo y recuperación del dispositivo. |
| Audio interno Android→PC | Android compatible con captura de reproducción | Conceder MediaProjection, reproducir una app que permita captura y revocar el permiso durante la sesión. | Audio recibido y cierre limpio al revocar. |
| Wi‑Fi Direct Linux↔Android | Adaptador Linux compatible y Android | Descubrir, emparejar por QR, transmitir en ambas direcciones y desconectar el grupo. | Dirección del enlace, estado P2P real y recuperación de la ruta de audio. |
| Reconexión | Todos los modos anteriores | Cortar la red 20 veces, reiniciar el servicio PC y volver a conectarlo. | Tiempo por reconexión, sesiones duplicadas, hilos/procesos sobrantes y memoria al final. |
| Cierre y recuperación | Ambas plataformas de PC | Cerrar app, forzar cierre, suspender/reanudar y desconectar salida de audio. | Ruta de audio restaurada, servicio terminado y ausencia de cuelgues. |
| Seguridad de emparejamiento | Red local propia | Probar token erróneo, URL incompleta y paquete PCM impar/grande. | Rechazo controlado, sin reproducción de datos ajenos ni aumento continuo de memoria. |
| Duración | Cada combinación disponible | Mantener transmisión continua al menos una hora; extender a 24 h si se dispone del equipo. | Cortes, CPU/RAM inicial y final, batería y temperatura disponibles. |

Mide latencia de extremo a extremo con una señal de impulso y grabación simultánea de origen y destino; registra equipo y método. RTT de red y tamaño de buffer son métricas distintas y deben etiquetarse así. Para p50/p95/p99 recoge suficientes muestras y conserva los datos crudos. Si falta hardware o una medición, usa **BLOCKED** con motivo, no PASS.

## Fase 2: audio PC a PC

Repite la siguiente matriz con Windows↔Windows, Windows↔Linux y Linux↔Linux. Identifica emisor y receptor por separado y usa el protocolo y token de emparejamiento del producto.

| Flujo | Comprobación |
| --- | --- |
| A→B y B→A | Audio del sistema y micrófono como fuentes; altavoces y entrada remota disponibles según la implementación. |
| A↔B simultáneo | Dos sesiones activas, mezcla/selección explícita, sin que el audio recibido vuelva al mismo par. |
| Cambios y recuperación | Cambiar dispositivo, desconectar red, reiniciar un PC y reanudar sin hilos ni colas acumulados. |
| Autenticación | Token incorrecto y par no confiable rechazados; un cliente no controla las sesiones de otro. |
| Concurrencia | Dos receptores y dos emisores sin crecimiento sostenido de memoria ni degradación no documentada. |
| Compatibilidad Android | Repetir PC→Android y Android→PC después de incorporar PC a PC. |

Las pruebas automatizadas deben cubrir negociación, autorización, límites de mensajes/colas, dirección de flujo, cancelación y reconexión. Los resultados de sonido y latencia necesitan equipos reales.

## Wi-Fi Direct Windows a Android

1. Instala el APK y abre ReExAudio en Windows con los artefactos del mismo commit.
2. Selecciona **Wi-Fi Direct · P2P** en Windows y escanea el QR en el teléfono. Concede el permiso de dispositivos cercanos.
3. En Windows, pulsa **Buscar celular**, elige el teléfono y pulsa **Conectar P2P**. Acepta las solicitudes del sistema en los dos equipos.
4. Comprueba que el teléfono puede escuchar el PC, enviar su micrófono y enviar audio interno. Para verificar que el enlace es directo, mantén activada la radio Wi-Fi en ambos y desconéctalos del router durante el ensayo. Registra el modelo del adaptador, la versión de Windows, la versión de Android y los errores que aparezcan.
5. Cambia Windows a **Wi-Fi local**, vuelve a escanear el QR y prueba audio en ambos sentidos por el router.

## Registro de resultados

| Commit | Caso | Plataforma/equipos | Estado | Métrica y enlace a evidencia | Defecto asociado |
| --- | --- | --- | --- | --- | --- |
| Pendiente | Matriz de hardware | Pendiente | BLOCKED | Sin ensayos controlados aún | — |
