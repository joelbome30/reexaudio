# ReExAudio 4.0.0 — seguimiento

## Fase actual

**Fase 1: estabilización 0.3.9.** La base es el commit `e872938` (`v0.3.8-beta`). Las fases 2 y 3 no han comenzado. No se publicará 0.3.9 ni 4.0.0 sin cumplir sus condiciones de aceptación.

## Línea base y problemas

| Estado | Hallazgo | Causa | Acción y evidencia pendiente |
| --- | --- | --- | --- |
| FAIL | La suite Rust de integración no compilaba en Windows. | `tests/server.rs`, `tests/routing.rs` y `tests/p2p.rs` importaban `std::os::unix` sin una condición de plataforma. | Limitar esos casos a Linux; ejecutar la nueva CI en Windows y Linux. |
| FAIL | Dos guardados simultáneos podían usar el mismo archivo temporal de configuración. | `atomic_json` usaba solo el PID en el nombre y abría con `truncate(true)`. | Añadidos un contador por proceso, creación exclusiva y una regresión concurrente. Pendiente resultado de CI. |
| BLOCKED | No existe una línea base medida de latencia, CPU, RAM, batería ni estabilidad prolongada. | Este entorno no tiene un par de dispositivos de audio/red bajo control ni instrumentación de energía. | Ejecutar la matriz de hardware con Windows, Linux y Android antes de afirmar resultados. |
| BLOCKED | Wi‑Fi Direct Windows no está implementado. | La implementación actual usa NetworkManager en Linux y la UI de Windows oculta P2P. | Trabajo de fase 2; validar con adaptador Windows compatible y teléfono Android reales. |

## Pruebas y evidencias

| Estado | Comprobación | Evidencia |
| --- | --- | --- |
| BLOCKED | Rust: formato, Clippy y suite de integración en Windows/Linux | Flujo `.github/workflows/qa.yml` añadido; pendiente primer resultado. |
| BLOCKED | Android: compilación, lint y pruebas unitarias | Flujo `.github/workflows/qa.yml` añadido; pendiente primer resultado. |
| BLOCKED | Sesiones de audio reales, cambios de dispositivo, suspensión y reconexión | Requiere hardware y observación controlada. |
| BLOCKED | Fuzzing, estrés y sesiones prolongadas | Pendiente diseñar corpus y entorno reproducible. |

## Pendientes de fase 1

1. Auditar completamente código, protocolo, audio, UI, empaquetado y dependencias.
2. Resolver fallos críticos y altos reproducibles; añadir regresiones.
3. Ejecutar CI y matriz de hardware disponible; documentar métricas reales.
4. Subir versión a 0.3.9, generar changelog, verificar artefactos y publicar `v0.3.9`.

## Gates para 4.0.0

Todos están **BLOCKED** hasta completar las fases 1 y 2. En particular, Wi‑Fi Direct Windows debe funcionar con hardware compatible y Android antes de marcarlo PASS. Ninguna métrica o validación de hardware se considerará PASS por compilar el código.
