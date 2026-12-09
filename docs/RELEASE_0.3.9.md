# ReExAudio 0.3.9

Versión de estabilización para Windows, Linux y Android.

## Cambios

- Corregida la compilación de pruebas Rust en Windows y la vista previa de escritorio.
- Corregida la escritura concurrente de la configuración y acotada la cola de reproducción de Windows.
- Mejorada la reconexión de los tres modos de audio Android y la seguridad de sus sesiones al reiniciar.
- Corregidas comprobaciones de permisos Wi-Fi Direct detectadas por Android Lint.
- Incluidos el logo, el instalador del menú Inicio y el APK en el paquete Windows.

## Descargas

Los archivos de esta página incluyen APK Android, ZIP Windows y paquetes Linux. El APK se genera con firma de depuración y sirve para instalación manual; no es una compilación firmada para tienda.

## Estado de verificación

La CI compiló y ejecutó pruebas, Clippy y lint en Windows, Linux y Android. La captura y reproducción en dispositivos reales, Wi-Fi Direct y la latencia no pudieron verificarse en este entorno. Windows usa Wi-Fi local; Wi-Fi Direct Windows y PC a PC forman parte de la siguiente fase. El transporte local usa token de emparejamiento, sin cifrado de extremo a extremo.
