# Auditoría de verificación — Server Bedrock Interface

## Evidencia verificada en ejecución

- `cargo test --lib`: 12/12 pruebas pasan, incluida la regresión del parser de `save query`. `cargo check` y `npm run build` terminan correctamente.
- La Release regenerada se abrió y se probó con Bedrock 1.26.66.1 en una copia aislada del servidor real. El servidor productivo y su mundo no se modificaron.
- La pestaña Mundos encontró el mundo de prueba. Desde la UI se creó un backup caliente: estado completado, 8 archivos (7,639 bytes). Se verificó estructura/tamaño, se aceptó la confirmación de restauración y se creó el backup previo automáticamente.
- Para comprobar la restauración, se añadió un marcador después del backup. El backup previo conservó ese marcador; la restauración lo eliminó. Los SHA-256 de los 8 archivos restaurados coincidieron con el backup caliente. La interfaz indicó que el servidor quedó detenido.
- Desde la Release se inició Bedrock, se envió `list` por Consola y el servidor respondió `There are 0/10 players online`.
- Playit se inició desde su pestaña: ejecutable detectado, proceso iniciado, agente vinculado, túnel conectado y 2 túneles cargados. Después se detuvo desde la UI.
- Instalados escaneó y mostró 159 packs reales de la copia aislada.
- La UI detuvo Bedrock y Playit. La inspección posterior no encontró procesos Bedrock ni Playit huérfanos. Se cerró la Release, se restauró la configuración original y se retiraron el clon y los backups temporales de la prueba.
- Los clics se automatizaron en el WebView2 local mediante CDP; el harness capturó el texto de confirmación y resultado y aceptó la restauración. La primera espera de un diálogo nativo de backup expiró, pero el backup sí terminó y quedó confirmado como `completed` en la base de datos y en la lista de Backups. No se afirma que esos diálogos se probaran manualmente en escritorio.
- En una comprobación posterior de arranque, la Release actualizada inició Bedrock desde la UI (PID 41336) y lo detuvo desde la UI con código de salida 0. La ruta observada del ejecutable fue `C:\Users\Usuario\Downloads\bedrock-server-1.26.66.11231\bedrock_server.exe`; el mundo mostrado por la app era `SBI_Restore_Test`. No quedó proceso Bedrock ni instancia de la app de prueba en ejecución. No se tomó una copia/hash del mundo durante esta comprobación, por lo que no se afirma que sus archivos no hayan cambiado.

## Solo compilado o generado; no equivale a prueba funcional

- Los artefactos Release, MSI y NSIS se generaron; se ejecutó el EXE Release, pero no se instaló ni se probó la desinstalación de ninguno de los instaladores.
- El build de frontend y `cargo check` validan compilación, no el comportamiento de cada pantalla o comando.
- No se ejercitaron con jugadores conectados las acciones de jugadores (kick/op/deop/allowlist/blocklist) ni el parseo de una conexión real.
- No se verificaron en UI la importación `.mcworld`, el cambio de mundo, la activación/desinstalación de addons ni la papelera. La prueba E2E de addons se limitó al escaneo y la lista de packs instalados.
- No se probó un conflicto real de puertos. El servidor de prueba declara `transport=nethernet`; el ping RakNet de 19132 se muestra como “No aplica”.
- `cargo fmt --check` sigue detectando diferencias de formato en distintos módulos Rust; no se aplicó un reformateo global. La compilación muestra advertencias Rust preexistentes y Vite avisa que un import dinámico no puede crear un chunk separado.
- La validación del backup desde la aplicación es estructural y por tamaño; no implementa un manifiesto criptográfico. SHA-256 se usó como comprobación independiente de esta restauración concreta.
- El fallo original de inicio se reprodujo antes de la corrección: la protección detectó un servidor externo (PID 42496) y la interfaz no mostró el rechazo. La corrección de captura de errores pasa compilación y build; no se verificó visualmente el mensaje de duplicado después del cambio, porque ese PID ya no estaba activo al probar la Release actualizada. La prueba posterior sí verificó el inicio/parada normal desde la app, pero no el rechazo de una segunda instancia.
- Verificaciones del cambio de arranque: `cargo check`, `cargo test --lib` (12/12), `npm run build` y `npm run tauri build -- --no-bundle` pasan. El último comando generó la Release con frontend integrado; MSI y NSIS no se regeneraron para este cambio.

## Artefactos generados

- Release: `src-tauri/target/release/server-bedrock-interface.exe` (24,393,728 bytes)
- MSI: `src-tauri/target/release/bundle/msi/SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi` (10,952,704 bytes)
- NSIS: `src-tauri/target/release/bundle/nsis/SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe` (5,886,282 bytes)
