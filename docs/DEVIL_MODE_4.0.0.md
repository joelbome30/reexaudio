# Auditoría «devil mode» de 4.0.0-dev

Estado: **en curso**. Esta auditoría empieza antes de cerrar la fase 2 por petición del usuario. Ninguna comprobación en CI equivale a una prueba de radio o audio físico.

## Hallazgos reproducibles por inspección del flujo

| Prioridad | Fallo | Evidencia | Corrección y regresión |
| --- | --- | --- | --- |
| Alta | El QR Wi-Fi Direct de Windows no incluye `peer`; Android rechazaba siempre el valor vacío antes de iniciar descubrimiento. | `src/desktop.rs` genera `redmiaudio://p2p/<token>?profile=...` en Windows; `MainActivity.startP2p()` exigía una MAC incluso cuando `discoverPc()` ya contempla el modo sin MAC. | `P2pPairing.isValid` acepta un par vacío con token válido y conserva la MAC obligatoriamente bien formada cuando existe. `P2pPairingTest` cubre QR Windows, QR Linux y entradas inválidas. Falta validar el enlace WinRT real. |
| Media | Al sustituir una sesión de captura interna de Android, el callback tardío `MediaProjection.onStop()` de la sesión anterior podía llamar `stopSelf()` sobre la nueva. | `cleanup()` detiene la proyección anterior y `onStartCommand()` pone `running = true` para la nueva; el callback solo comprobaba `running`. | El callback ahora comprueba también el identificador de sesión que lo creó. Falta reproducir cierre y reinicio repetidos en teléfono. |
| Media | Reabrir la actividad durante una sesión Wi-Fi Direct activa podía romperla. | `MainActivity.onCreate()` vaciaba siempre `pairing` y llamaba `startP2p()`; si ya había grupo, esa ruta ejecutaba `removeGroup()`. | La actividad recupera el enlace de la sesión de audio activa y solo renegocia cuando no existe uno. Falta probar recreación de actividad en Android real. |

## Áreas revisadas y límites

- Se inspeccionaron la creación de enlaces QR, el descubrimiento Android, el transporte WebSocket del servidor y cliente PC, las colas PCM de Windows y el ciclo de vida de `AudioService`.
- Las rutas WebSocket mantienen límites de mensaje, espera de escritura, latido y ocho sesiones simultáneas; esto es una revisión de código, no una medición de latencia o estabilidad.
- El enlace Windows↔Android continúa **BLOCKED** hasta usar un adaptador Wi-Fi Direct y un teléfono reales. La corrección de QR elimina un bloqueo lógico, pero no confirma negociación, dirección IP ni audio.
- Siguen **FAIL/BLOCKED** los requisitos de fase 2 enumerados en `ROADMAP_4.0.0.md`, incluidos dispositivos virtuales, DSP, cifrado y matriz PC a PC.

## Próximos experimentos de aceptación

1. En Windows y Android, escanear el QR Direct sin `peer`, buscar el teléfono, formar grupo, confirmar token y transferir audio en ambos sentidos. Repetir tras desconexión y suspensión; guardar logs y resultado de cada paso.
2. Repetir captura interna Android, detenerla e iniciarla de inmediato varias veces. Verificar que un callback antiguo no detenga la sesión nueva.
3. Ejecutar corpus de URLs, tokens, PCM truncado y configuración corrupta; realizar estrés de clientes concurrentes y reconexión con cortes. Registrar fallos y regresiones.
4. Medir latencia, jitter, CPU, RAM y batería en sesiones prolongadas. Completar matriz Windows↔Windows, Windows↔Linux, Linux↔Linux y Android↔PC cuando exista ese hardware.

La auditoría no se puede cerrar con estado PASS hasta resolver los fallos altos y completar las pruebas de hardware y rendimiento previstas.
