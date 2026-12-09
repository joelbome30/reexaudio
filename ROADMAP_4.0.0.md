# ReExAudio 4.0.0 — seguimiento

## Fase actual

**Fase 1: estabilización 0.3.9.** La base es el commit `e872938` (`v0.3.8-beta`). Las fases 2 y 3 no han comenzado. No se publicará 0.3.9 ni 4.0.0 sin cumplir sus condiciones de aceptación.

## Línea base y problemas

| Estado | Hallazgo | Causa | Acción y evidencia pendiente |
| --- | --- | --- | --- |
| FAIL | La suite Rust de integración no compilaba en Windows. | `tests/server.rs`, `tests/routing.rs` y `tests/p2p.rs` importaban `std::os::unix` sin una condición de plataforma. | Limitar esos casos a Linux; ejecutar la nueva CI en Windows y Linux. |
| FAIL | Dos guardados simultáneos podían usar el mismo archivo temporal de configuración. | `atomic_json` usaba solo el PID en el nombre y abría con `truncate(true)`. | Añadidos un contador por proceso, creación exclusiva y una regresión concurrente. Pendiente resultado de CI. |
| FAIL | La cola de reproducción Windows crecía con paquetes grandes antes de recortarse. | Se añadían todas las muestras y luego se eliminaban las sobrantes. | Recortar antes de insertar y probar que la capacidad y los datos más recientes se conservan. Pendiente resultado de CI. |
| FAIL | La vista previa de escritorio no compilaba. | Seguía llamando `set_peers` tras el cambio de nombre a `set_p2p_peers`. | Actualizar la vista previa; pendiente resultado de CI. |
| FAIL | Android lint detectó accesos Wi-Fi Direct sin comprobación inmediata de permisos. | El permiso se solicitaba al iniciar, pero no se comprobaba en las llamadas asíncronas. | Comprobarlo antes de descubrir, consultar y conectar; pendiente resultado de CI. |
| FAIL | Android no reconectaba al enviar micrófono o audio interno. | El backoff solo se aplicaba a reproducción y el hilo de captura no estaba ligado al socket actual. | Aplicar backoff a los tres modos y detener captura del socket anterior; pendiente CI y prueba con dispositivo. |
| FAIL | Al reiniciar audio Android, un hilo antiguo podía actuar sobre la nueva sesión o sobre una pista liberada. | El bucle comprobaba `running`, reutilizado por sesiones nuevas, y consultaba `currentTrack` dos veces. | Asociar el hilo a su sesión, usar referencia local a la pista/grabador y cortar envíos al socket antiguo; pendiente CI y prueba con dispositivo. |
| BLOCKED | No existe una línea base medida de latencia, CPU, RAM, batería ni estabilidad prolongada. | Este entorno no tiene un par de dispositivos de audio/red bajo control ni instrumentación de energía. | Ejecutar la matriz de hardware con Windows, Linux y Android antes de afirmar resultados. |
| BLOCKED | Wi‑Fi Direct Windows no está implementado. | La implementación actual usa NetworkManager en Linux y la UI de Windows oculta P2P. | Trabajo de fase 2; validar con adaptador Windows compatible y teléfono Android reales. |

## Pruebas y evidencias

| Estado | Comprobación | Evidencia |
| --- | --- | --- |
| PASS | Rust: formato, Clippy y suite de integración en Windows/Linux | [CI del commit `74b3d18`](https://github.com/joelbome30/reexaudio/actions/runs/48215478209): ambos trabajos terminaron con éxito. |
| PASS | Android: compilación, lint y pruebas unitarias | [CI del commit `74b3d18`](https://github.com/joelbome30/reexaudio/actions/runs/48215478209): trabajo Android terminado con éxito. Quedan 20 avisos de lint por clasificar. |
| BLOCKED | Binarios de prueba del mismo commit para validación real | CI ahora prepara artefactos temporales de Windows, Linux y Android; pendiente primera ejecución completa y pruebas en hardware. Son compilaciones de desarrollo, no instaladores oficiales. |
| PASS | Sintaxis de scripts Python | `ast.parse` local sobre `app.py`, `server.py`, `install.py`, `packaging/build.py` y `packaging/make_windows_icon.py`. |
| BLOCKED | Sesiones de audio reales, cambios de dispositivo, suspensión y reconexión | Requiere hardware y observación controlada. |
| BLOCKED | Fuzzing, estrés y sesiones prolongadas | Pendiente diseñar corpus y entorno reproducible. |

## Pendientes de fase 1

1. Auditar completamente código, protocolo, audio, UI, empaquetado y dependencias.
2. Resolver fallos críticos y altos reproducibles; añadir regresiones.
3. Ejecutar CI y matriz de hardware disponible; documentar métricas reales.
4. Subir versión a 0.3.9, generar changelog, verificar artefactos y publicar `v0.3.9`.

## Alcance ampliado de fase 2: PC a PC

La fase 2 incluye audio bidireccional entre dos instancias de escritorio en las tres combinaciones: Windows↔Windows, Windows↔Linux y Linux↔Linux. Cada instancia podrá ser emisor, receptor o ambos a la vez. Debe poder elegir el micrófono o la mezcla de audio local como origen y los altavoces locales como destino remoto, de modo que un PC pueda escuchar el audio o utilizar el micrófono de otro. El diseño reutilizará las rutas de audio y el token de emparejamiento actuales, y extenderá descubrimiento y autenticación sin romper las conexiones Android.

Antes de implementar, definir el contrato de dispositivos y sesiones: identidad de cada PC, origen y destino por flujo, permisos, reconexión y selección de dispositivos. Evitar que el audio recibido vuelva a capturarse y enviarse al mismo par; ofrecer control de monitorización y detección de ciclos. Acotar colas y tareas por sesión para mantener latencia y consumo medibles.

Matriz de aceptación: para cada combinación de sistemas, verificar PC→PC, PC←PC, audio bidireccional simultáneo, micrófono remoto, altavoces remotos, reconexión, cambio de dispositivo, rechazo de token, aislamiento entre pares y prevención de realimentación. Añadir pruebas de integración del protocolo y regresiones de audio; medir latencia, CPU y memoria en hardware real. Repetir los flujos Android↔PC para asegurar interoperabilidad. Todo este alcance permanece **BLOCKED** hasta completar la fase 1.

## Gates para 4.0.0

Todos están **BLOCKED** hasta completar las fases 1 y 2. En particular, Wi‑Fi Direct Windows debe funcionar con hardware compatible y Android antes de marcarlo PASS. Ninguna métrica o validación de hardware se considerará PASS por compilar el código.
