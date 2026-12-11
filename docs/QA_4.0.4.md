# Verificación de ReExAudio 4.0.4

| Comprobación | Estado | Evidencia |
| --- | --- | --- |
| Compilación y regresión Windows | PASS | `cargo test --release --offline --locked -j 1`. 13 pruebas, incluida persistencia de tema y configuración anterior. |
| Compilación Android, pruebas unitarias y lint | PASS | `assembleDebug testDebugUnitTest lintDebug`. Seis pruebas, tres de la política de Wi-Fi Direct. Lint conserva avisos de mantenimiento. |
| Interfaz Windows | PASS | Ventana real de 996 × 699 en claro y oscuro. Se revisaron Dispositivos, Audio, Diagnóstico y Ajustes. El selector guardó Claro, AMOLED y Sistema. En 716 × 560 se plegó la barra, se vio el QR y se abrió el perfil después de desplazar Audio. |
| Wi-Fi Direct Windows–Android | PASS | El usuario confirmó que la compilación de prueba funciona correctamente en su teléfono. |
| Wi-Fi Direct e Internet simultáneos en el teléfono | PENDIENTE | La solución actual permite aceptar la conexión directa. La investigación para mantener Internet continúa en la siguiente versión. |
| Android en pantalla y audio real | VALIDACIÓN PARCIAL | El usuario aprobó la compilación probada. No se registró una matriz por orientación, modelo ni dirección de audio. |
| Escritorio Linux, DPI adicionales y accesibilidad | BLOCKED | Verificación completa pendiente. |
| CPU y memoria durante transmisión, latencia y jitter | BLOCKED | La medición actual cubre el reposo del proceso Windows. |
| Publicación de 4.0.4 | AUTORIZADA | El usuario aprobó la prueba y pidió publicar con el comportamiento actual de Wi-Fi Direct. |

## Comparación de Windows en reposo

Tres arranques independientes por versión en el mismo equipo. Se usaron estados desechables con la bienvenida marcada como vista, el mismo transporte Wi-Fi local y un servidor aislado en loopback. El arranque se midió hasta la aparición del identificador de la ventana. Se esperaron 850 ms antes de muestrear CPU y memoria en reposo.

| Métrica (mediana) | 4.0.3 | 4.0.4 |
| --- | ---: | ---: |
| Tiempo hasta la ventana | 63 ms | 47 ms |
| Memoria residente | 29,4 MiB | 29,2 MiB |
| Memoria privada | 8,3 MiB | 8,3 MiB |
| CPU acumulada durante 1,6 s de reposo | 0 ms | 0 ms |

El primer arranque fue de 917 ms en 4.0.3 y de 692 ms en 4.0.4. La muestra es pequeña y depende de la carga y caché del equipo. No mide el tiempo de emparejamiento ni el coste del audio en ejecución.

## Verificación final de Wi-Fi Direct

Windows anuncia un grupo autónomo y Android se une como cliente mediante una solicitud local. La concurrencia de esa solicitud y el Wi-Fi de Internet depende del teléfono. El emparejamiento P2P nativo de Windows y Android usa otra negociación, también sujeta a las combinaciones de interfaces del adaptador. Queda pendiente ensayarla en hardware antes de cambiar el transporte. [Solicitud local de Android](https://developer.android.com/reference/android/net/wifi/WifiNetworkSpecifier) · [Combinaciones de interfaces de Android](https://source.android.com/docs/core/connect/wifi-hal) · [Ejemplo de emparejamiento nativo de Microsoft](https://github.com/microsoft/Windows-universal-samples/blob/main/Samples/WiFiDirect/cs/Scenario1_Advertiser.xaml.cs)

Se repitieron las 13 pruebas en Windows y las 6 de Android tras el ajuste final. En la ventana real de Windows se confirmó el engranaje y el oscurecimiento de la barra y las tarjetas AMOLED. La red de una excepción temporal se libera al detener el audio o si no hay emparejamiento tras 45 segundos.

1. Con el teléfono conectado al Wi-Fi con Internet, escanea el QR de Windows en modo Wi-Fi Direct.
2. Si aparece **Conectar de todos modos**, abre el aviso y cancélalo. Comprueba que el teléfono sigue con Internet y que el PC sigue preparado.
3. Acepta **Conectar de todos modos**, inicia la escucha, detén el audio y comprueba que el teléfono recupera su conexión habitual. Un siguiente intento debe volver a aplicar la protección.
4. Si el teléfono admite ambas redes y se conecta directamente, comprueba que recibe audio y que puede abrir una página de Internet durante la misma sesión.
