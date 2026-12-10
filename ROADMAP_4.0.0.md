# ReExAudio 4.0.0 — seguimiento

## Fase actual

**Fases 2 y 3: 4.0.0-dev en desarrollo y auditoría «devil mode» iniciada.** La fase 1 se publicó como [v0.3.9](https://github.com/joelbome30/reexaudio/releases/tag/v0.3.9), desde el commit `d5abfdd`. La publicación documenta las limitaciones de verificación en hardware. La auditoría no sustituye los criterios de aceptación aún pendientes de la fase 2.

## Línea base y problemas

| Estado | Hallazgo | Causa | Acción y evidencia |
| --- | --- | --- | --- |
| PASS | La suite Rust de integración no compilaba en Windows. | `tests/server.rs`, `tests/routing.rs` y `tests/p2p.rs` importaban `std::os::unix` sin una condición de plataforma. | Limitados a Linux; CI de Windows y Linux aprobada. |
| PASS | Dos guardados simultáneos podían usar el mismo archivo temporal de configuración. | `atomic_json` usaba solo el PID en el nombre y abría con `truncate(true)`. | Contador por proceso, creación exclusiva y regresión concurrente aprobada en CI. |
| PASS | La cola de reproducción Windows crecía con paquetes grandes antes de recortarse. | Se añadían todas las muestras y luego se eliminaban las sobrantes. | Recorte previo y test de capacidad/datos recientes aprobado en CI. Falta comprobar sonido en hardware. |
| PASS | La vista previa de escritorio no compilaba. | Seguía llamando `set_peers` tras el cambio de nombre a `set_p2p_peers`. | Vista previa actualizada y compilada en CI. |
| PASS | Android lint detectó accesos Wi-Fi Direct sin comprobación inmediata de permisos. | El permiso se solicitaba al iniciar, pero no se comprobaba en las llamadas asíncronas. | Comprobación antes de descubrir, consultar y conectar; lint aprobado en CI. |
| BLOCKED | Android no reconectaba al enviar micrófono o audio interno. | El backoff solo se aplicaba a reproducción y el hilo de captura no estaba ligado al socket actual. | Backoff aplicado a los tres modos y compilación/lint aprobados; falta prueba de reconexión en dispositivo. |
| BLOCKED | Al reiniciar audio Android, un hilo antiguo podía actuar sobre la nueva sesión o sobre una pista liberada. | El bucle comprobaba `running`, reutilizado por sesiones nuevas, y consultaba `currentTrack` dos veces. | Hilo asociado a su sesión y referencias locales a pista/grabador; falta prueba de cierre/reinicio en dispositivo. |
| BLOCKED | No existe una línea base medida de latencia, CPU, RAM, batería ni estabilidad prolongada. | Hay Windows y Android disponibles para una prueba manual, pero esta sesión no controla ambos dispositivos ni dispone de instrumentación de energía. Tampoco hay un equipo Linux confirmado. | Ejecutar primero la matriz Windows↔Android y después las combinaciones PC a PC con hardware Linux y Windows antes de afirmar resultados. |
| BLOCKED | Inventario de audio y red del Windows local. | `Get-CimInstance Win32_SoundDevice` y `Get-NetAdapter` devolvieron «Acceso denegado» en este entorno. | Comprobar dispositivos en una sesión Windows con acceso al sistema antes de probar audio o Wi-Fi Direct. |
| BLOCKED | Wi‑Fi Direct Windows queda por validar en hardware. | La rama de desarrollo incorpora descubrimiento y conexión WinRT y reutiliza la confirmación del QR de Android. | Probar con un adaptador Windows compatible y un teléfono Android. |
| BLOCKED | El workflow de release publica un APK de depuración. | `.github/workflows/linux-release.yml` usa `assembleDebug`; no hay firma de distribución configurada. | Definir y verificar el empaquetado oficial antes de publicar una versión estable. |

## Pruebas y evidencias

| Estado | Comprobación | Evidencia |
| --- | --- | --- |
| PASS | Rust: formato, Clippy, pruebas y compilación de binarios en Windows/Linux | [CI del commit `d246f5d`](https://github.com/joelbome30/reexaudio/actions/runs/48216962642): los tres trabajos terminaron con éxito. |
| PASS | Android: compilación, lint y pruebas unitarias | [Misma CI](https://github.com/joelbome30/reexaudio/actions/runs/48216962642): trabajo Android terminado con éxito. Quedan 20 avisos de lint por clasificar. |
| PASS | Artefactos temporales del mismo commit | [CI `48216962642`](https://github.com/joelbome30/reexaudio/actions/runs/48216962642): Windows, Linux y Android generados. ZIP Windows contiene ejecutables, instalador, licencias y APK; el APK incluido coincide por SHA-256 con el artefacto Android (`3b24e54393dc41a3…`). Compilaciones de desarrollo, sin validación funcional en hardware. |
| PASS | Sintaxis de scripts Python y PowerShell | `ast.parse` local sobre `app.py`, `server.py`, `install.py`, `packaging/build.py` y `packaging/make_windows_icon.py`; parser de PowerShell sobre `packaging/Install-ReExAudio.ps1`. |
| BLOCKED | Sesiones de audio reales, cambios de dispositivo, suspensión y reconexión | Requiere hardware y observación controlada; procedimiento reproducible en [docs/QA_HARDWARE.md](docs/QA_HARDWARE.md). |
| BLOCKED | Fuzzing, estrés y sesiones prolongadas | Pendiente diseñar corpus y entorno reproducible. |

## Verificaciones pendientes de la versión publicada 0.3.9

1. Auditar completamente código, protocolo, audio, UI, empaquetado y dependencias.
2. Resolver fallos críticos y altos reproducibles; añadir regresiones.
3. Ejecutar CI y matriz de hardware disponible; documentar métricas reales.
4. Publicación completada: [v0.3.9](https://github.com/joelbome30/reexaudio/releases/tag/v0.3.9) incluye APK, ZIP Windows, AppImage, DEB y paquete Arch. El APK usa firma de depuración; queda pendiente una firma de distribución.

## Alcance ampliado de fase 2: PC a PC

La fase 2 incluye audio bidireccional entre dos instancias de escritorio en las tres combinaciones: Windows↔Windows, Windows↔Linux y Linux↔Linux. Cada instancia podrá ser emisor, receptor o ambos a la vez. Debe poder elegir el micrófono o la mezcla de audio local como origen y los altavoces locales como destino remoto, de modo que un PC pueda escuchar el audio o utilizar el micrófono de otro. El diseño reutilizará las rutas de audio y el token de emparejamiento actuales, y extenderá descubrimiento y autenticación sin romper las conexiones Android.

Antes de implementar, definir el contrato de dispositivos y sesiones: identidad de cada PC, origen y destino por flujo, permisos, reconexión y selección de dispositivos. Evitar que el audio recibido vuelva a capturarse y enviarse al mismo par; ofrecer control de monitorización y detección de ciclos. Acotar colas y tareas por sesión para mantener latencia y consumo medibles.

Matriz de aceptación: para cada combinación de sistemas, verificar PC→PC, PC←PC, audio bidireccional simultáneo, micrófono remoto, altavoces remotos, reconexión, cambio de dispositivo, rechazo de token, aislamiento entre pares y prevención de realimentación. Añadir pruebas de integración del protocolo y regresiones de audio; medir latencia, CPU y memoria en hardware real. Repetir los flujos Android↔PC para asegurar interoperabilidad.

Primera entrega en la rama `phase2-4.0.0-dev`: rutas nuevas para micrófono mono y audio de escritorio estéreo, cliente PC a PC en CLI y controles básicos en Slint para enviar, recibir y usar ambos sentidos con micrófonos. Reutiliza el token y WebSocket actuales; reconecta con backoff ante cortes de transporte. Las rutas Android originales se conservan. [CI del commit `b1e05e8`](https://github.com/joelbome30/reexaudio/actions/runs/48441022682): formato, Clippy, pruebas y compilación aprobados en Windows/Linux; Android compila y pasa lint/pruebas unitarias.

Entrega de prueba posterior: el cliente CLI y la GUI aceptan directamente el enlace HTTP del QR; el estado PC a PC distingue conexión abierta de reintentos y el QR de red local intenta la ruta multicast local antes de la ruta predeterminada. `tests/peer.rs` ejercita los binarios reales con PCM controlado en los modos enviar, recibir y dúplex, y comprueba rechazo de token. [CI del commit `033f38e`](https://github.com/joelbome30/reexaudio/actions/runs/48454379152): Linux, Windows y Android terminaron con éxito; el ZIP Linux de CI contiene binarios, instalador, licencias y guía de prueba. Los procesos PCM de esa prueba no prueban altavoces ni micrófonos físicos. El procedimiento manual está en [docs/TEST_PC_TO_PC.md](docs/TEST_PC_TO_PC.md).

Quedan pendientes el rediseño completo de UI, descubrimiento, dispositivos virtuales del sistema, prevención de todos los bucles de audio, validación de Wi-Fi Direct Windows, DSP, cifrado y la matriz real de hardware. El modo dúplex actual intercambia micrófonos para evitar el bucle digital directo; no reemplaza la cancelación de eco acústico. La salida de audio remoto se reproduce dentro de ReExAudio y todavía no aparece como dispositivo virtual utilizable por otras aplicaciones. Esta entrega no constituye la aceptación de fase 2.

### Pendientes para cerrar fase 2 antes de iniciar «devil mode» de fase 3

| Estado | Requisito | Criterio todavía sin cumplir |
| --- | --- | --- |
| BLOCKED | Wi-Fi Direct Windows | Validar el flujo WinRT con Windows y Android reales. La primera implementación cubre el enlace iniciado por Windows hacia Android. |
| FAIL | Dispositivos remotos PC a PC | El audio remoto no se expone aún como entrada/salida virtual para otras aplicaciones. El selector de micrófono de la app se aplica a sesiones nuevas de escritorio. |
| FAIL | Motor de audio y DSP | Faltan Opus opcional, jitter adaptativo, compensación de reloj, ecualizador de diez bandas, limitador, reducción de ruido y cancelación de eco verificable. |
| FAIL | Seguridad | El token limita el acceso, pero el audio local aún viaja por WebSocket sin cifrado y no existe gestión/revocación de dispositivos de confianza. |
| FAIL | Conectividad y sesiones | Falta descubrimiento PC a PC, selección automática de transporte, favoritos, detección de ciclos y gestión de múltiples flujos independientes en la GUI. |
| FAIL | UI y diagnóstico | Faltan el rediseño de escritorio y Android, temas completos, accesibilidad, bandeja, controles multimedia y métricas reales de latencia, jitter, CPU y buffers. |
| FAIL | Distribución | Falta firmar el APK de distribución, verificar instaladores finales y generar checksums de la versión 4.0.0. |
| BLOCKED | Matriz de audio y red reales | El usuario dispone de Windows y Android para validación manual; esta sesión todavía no ha observado sus mediciones. Falta confirmar un segundo PC y hardware Linux para Windows↔Windows, Windows↔Linux y Linux↔Linux. |

La fase 3 está **iniciada** por petición del usuario, con los primeros hallazgos y regresiones en [docs/DEVIL_MODE_4.0.0.md](docs/DEVIL_MODE_4.0.0.md). Sigue abierta: faltan fuzzing, estrés, métricas y pruebas de hardware de las secciones 14–16 del plan. La CI de esta entrega no constituye su aprobación.

## Gates para 4.0.0

Todos siguen **BLOCKED** hasta completar la fase 2 y la auditoría independiente de la fase 3. En particular, Wi‑Fi Direct Windows debe funcionar con hardware compatible y Android antes de marcarlo PASS. Ninguna métrica o validación de hardware se considerará PASS por compilar el código.
