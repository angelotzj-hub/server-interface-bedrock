# PROGRESO — Server Bedrock Interface

Revisión: 2026-12-04
Servidor configurado: `C:\Users\Usuario\Downloads\bedrock-server-1.26.66.11231`

## Verificado en ejecución

- **Arranque y parada en producción:** pruebas anteriores desde Dev y EXE Release con la ruta configurada. Bedrock produjo `Server started.`, respondió `list` (`0/10`) y se detuvo con código 0, sin proceso huérfano. El EXE Release usó el PID 74444; Dev usó el PID 68168.
- **Proceso duplicado:** antes de corregir el frontend, un proceso externo (PID 42496) hizo que la protección rechazara el inicio, pero la promesa rechazada no se mostraba en la UI. Después, con un proceso controlado (PID 71080), la Release corrigió el aviso: mostró el PID, no creó una segunda instancia y el proceso externo terminó limpiamente. Esto reproduce el rechazo silencioso por duplicado, no el síntoma exacto “iniciado” sin proceso; ese caso exacto no se reprodujo en los inicios normales.
- **Inicio confirmado:** el Dashboard quedó en “Iniciando” mientras el proceso vivía y antes de `Server started.`; después pasó a ejecutándose. En la prueba final del EXE Release, Bedrock inició como PID 100148, mostró readiness, respondió `list` (`0/10`) y se detuvo desde la UI con código 0; `tasklist` no encontró proceso huérfano.
- **Hashes del ciclo final:** antes había 8 archivos; después, 9. Cambiaron 3 hashes, se añadieron 3 archivos y se retiraron 2 durante el guardado normal. No se restauró el snapshot.
- **Backup/restauración:** en una copia aislada de un mundo real, se hizo backup en caliente, se añadió un marcador y se restauró desde la UI. El backup previo conservó el marcador; la restauración lo eliminó y los SHA-256 de los 8 archivos restaurados coincidieron con el backup.
- **Mundos, prueba aislada:** un `.mcworld` válido creado desde una copia real pasó inspección e importación; la UI mostró el mundo. Se pulsó la nueva acción “Cambiar mundo”, se aceptó su confirmación en WebView2 y la tabla cambió el mundo activo. La selección mediante el diálogo nativo de archivos no se verificó.
- **Addons, prueba aislada:** se instaló mediante el comando de importación una copia del pack real Chemistry; Instalados lo mostró con su aviso de dependencia faltante. Se desinstaló desde el botón de UI y quedó fuera de la lista. La selección mediante el diálogo nativo no se verificó.
- **Integridad del original en la prueba aislada:** los 8 hashes SHA-256 de `Bedrock level` coincidieron antes y después; se restauró la configuración de producción y se eliminaron la copia, los archivos de prueba y el addon de prueba de la papelera. Esto no revierte ni niega cambios observados en hashes durante pruebas productivas anteriores de arranque/parada.
- **Playit y packs:** la prueba E2E anterior en una copia aislada conectó Playit (2 túneles), mostró 159 packs y detuvo Bedrock/Playit sin huérfanos. Playit volvió a iniciarse desde la app en la fase final de producción; evidencia en la sección final.
- **Parser de jugadores:** 2 pruebas unitarias con líneas **de ejemplo**, cubren conexión, XUID y desconexión; no equivalen a una conexión real.
- `cargo check`, `cargo test --lib` (14/14), `cargo fmt -- --check` y `npm run build` pasan.

## Compilado/generado, pero no verificado funcionalmente

- La Release final y los bundles MSI/NSIS se generaron y se probó el EXE Release. La app instalada desde MSI/NSIS no se probó.
- El intento de instalación silenciosa del MSI final terminó con código 1603 / MSI 1925: el paquete requiere privilegios de administrador para instalar para todos los usuarios. No se elevó ni se eludió esa restricción.
- Los bundles no se instalaron y la app instalada no se probó.
- Las acciones kick/op/deop y allowlist/blocklist no se probaron con un jugador conectado.
- El diálogo nativo de selección `.mcworld`/addon no se probó; importación, instalación y sus pantallas se ejercitaron parcialmente mediante comandos reales de la app y UI local.
- El sufijo nuevo de log para fallos previos al spawn compila, pero no se forzó un fallo de spawn en esta última prueba.

## Rutas finales

- MSI entregado: `entrega\SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi` (8,605,696 bytes)
- NSIS entregado: `entrega\SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe` (4,406,961 bytes)
- El EXE Release se usó para las pruebas, pero `cargo clean` lo eliminó de `src-tauri\target`.
- Log persistente: `%APPDATA%\com.serverbedrockinterface.app\logs\server-start.log`

## Registro de esta revisión

- Arranque: readiness de 15 s, error con últimas líneas/código, registro persistente y parser testeable; se esperó la salida del proceso al detener para recoger su código.
- Mundos: el arranque sincroniza la lista con el servidor configurado; Worlds incorpora acción para cambiar mundo con confirmación y mensajes de resultado/avisos.
- Formato y validaciones: `cargo fmt` aplicado; se repitieron tests, build frontend y build de Release/MSI/NSIS.

## Pestaña Rendimiento

- Implementada en el menú: CPU y RAM del proceso detectado con `sysinfo`, PID, y lista/conteo de jugadores actualizados en vivo.
- Incluye editor para `view-distance`, `tick-distance` y `max-threads`; valida rangos en UI y backend, preserva comentarios y otras propiedades, crea y registra una copia de `server.properties` antes de guardar y avisa que se requiere reiniciar.
- Validación de código: `cargo fmt --check`, `cargo check`, `cargo test --lib` (18/18) y `npm run build` pasan.
- Prueba en producción: con Bedrock activo, la pestaña mostró PID real, 0.0% CPU, aproximadamente 303–308 MB de RAM y 0/10 jugadores. Guardar `view-distance=10`, `tick-distance=4`, `max-threads=8` creó un backup previo cuyo contenido coincide con la configuración anterior salvo esos valores; la UI mostró el aviso de reinicio. Tras reiniciar, los campos mostraron 10/4/8.
- El ping opcional a 8.8.8.8 y al túnel Playit no está implementado.

## Pruebas finales de producción — 2026-12-04

### Verificado

- Cinco ciclos de estrés desde el EXE Release, con la ruta de producción: cada inicio llegó a `Server started.`, `list` respondió `There are 0/10 players online`, la parada terminó con código 0 y no quedó proceso huérfano. PIDs: 115676, 115200, 113316, 116424 y 114884.
- Dos reinicios consecutivos desde la UI: 117304 → 119436 → 116452. Ambos procesos nuevos llegaron a readiness y cada parada previa terminó con código 0.
- Caída externa controlada: se terminó el PID 123288; el log registró código -1 y el Dashboard mostró “Caído” y `Código de salida: -1`. El reinicio desde la UI creó el PID 124884 y volvió a `Server started.`.
- Ajustes de Rendimiento guardados en producción: `view-distance=10`, `tick-distance=4`, `max-threads=8`. El backup previo fue `C:\Users\Usuario\AppData\Local\SERVER BEDROCK INTERFACE\Backups\config\server.properties.891cca4603e341aba964fb9f9b994758.bak`; se comprobó que conserva los valores anteriores 32/4/8 y el resto de líneas coincide.
- Diagnóstico reversible del puerto: con `transport=nethernet`, Windows mostraba UDP 7551 y no 19132. El intento `transport=raknet` sí abrió UDP 19132, pero Bedrock registró `TRANSPORT TYPE ERROR` y advirtió explícitamente que NetherNet es el único transporte soportado y que los jugadores no podrían conectarse. Por eso se revirtió a `nethernet` (backup del intento: `C:\Users\Usuario\AppData\Local\SERVER BEDROCK INTERFACE\Backups\config\server.properties.raknet-attempt.20261204-011457.bak`; backup previo: `server.properties.transport-test.20261204-011014.bak`). La configuración final conserva `transport=nethernet`; UDP 19132 no queda escuchando.
- La prueba diagnóstica RakNet respondió `list` (0/10) y paró con código 0, pero se descartó por el error explícito de transporte. Con la configuración soportada NetherNet, un nuevo `list` desde la consola de la UI respondió `There are 0/10 players online`.
- Snapshot del mundo detenido antes de la prueba de transporte: `C:\Users\Usuario\.copilot\session-state\192bab2d-11b1-4289-8e1a-455ff15587fc\files\production-world-transport-test-pre-20261204` (8 archivos, 475,936 bytes; hashes de copia verificados). Se guardó también un manifiesto SHA-256 posterior. En las pruebas de arranque/parada, `level.dat` y LevelDB cambiaron; no se restauró el snapshot y el servidor volvió a iniciar correctamente.
- Playit se inició desde la app. El PID 125040 quedó vinculado a una cuenta verificada, con túnel conectado y 2 túneles cargados. El Dashboard mostró “Playit conectado”. La app informa que el servicio de fondo no está instalado y que los túneles permanecen activos mientras esta ventana siga abierta.
- Estado dejado abierto: EXE Release PID 113880; Bedrock PID 127848; Playit PID 125040. El Dashboard muestra “En ejecución”, readiness confirmada y Playit conectado con 2 túneles; al usar NetherNet, la verificación RakNet indica “No aplica”. Windows muestra UDP 7551 para Bedrock, no UDP 19132.

### No verificado o bloqueado

- Playit no proporcionó una dirección pública en la UI (`No disponible`) ni en las últimas líneas visibles del agente. No se inventa una dirección; un jugador externo real no se conectó.
- No se puede cumplir a la vez el requisito de UDP 19132 y el transporte soportado por esta versión de Bedrock: el único transporte que abre 19132 (`raknet`) produce el error que prohíbe conexiones de jugadores; se dejó la configuración soportada `nethernet` activa, que usa UDP 7551. No se afirma que la conexión externa funcione.
- La UI impide el segundo inicio cuando el estado ya está ejecutándose (botón deshabilitado); no se forzó una segunda instancia sobre el mismo mundo productivo. La protección y el rechazo visible ante un proceso externo se habían comprobado en las pruebas anteriores documentadas arriba.
- El MSI final no se instaló: el intento silencioso devolvió 1603 / MSI 1925 porque requiere privilegios de administrador. No se elevó ni se eludió esa restricción; la prueba con app instalada y NSIS instalado queda pendiente.
- No hubo jugador real para probar kick/op/deop ni allowlist/blocklist.

## Cierre rápido — 2026-12-04

### Verificado en esta continuación

- Dos ciclos completos con el EXE Release y la ruta real de producción. Ciclo 1: Bedrock PID 196108, Playit PID 196404; ciclo 2: Bedrock PID 198372, Playit PID 198200. En ambos, `Server started.` apareció, `list` respondió `There are 0/10 players online`, Playit reportó agente conectado y 2 túneles, y detener desde la UI dio código 0 sin procesos huérfanos.
- Se recorrieron las 16 páginas disponibles de la aplicación Release; no se observaron excepciones JavaScript ni rechazos no controlados. Addons mostró 156 packs y Mundos, 1/1 mundos.
- No existe una pestaña “Internos/Externos” en esta UI; esa vista/conteo no se pudo probar y queda pendiente, no se infiere a partir de otras pantallas.
- Backup ZIP y restauración probados en una copia aislada: 10 archivos, 384,081 bytes; ZIP de 380,698 bytes, SHA-256 `4d2dc0369fb72261ed11938db26a703848156554f6d13c875a2a895e8f6c8b45`. Los 10 SHA-256 restaurados coincidieron con los originales y el marcador temporal desapareció. No se restauró el mundo productivo.
- MSI y NSIS se generaron, copiaron a `entrega` y se verificó que el SHA-256 de cada copia coincide con el bundle generado. **No se instalaron**; la prueba en esta fase usó el EXE Release.
- Se retiraron los dos archivos/registros de backup creados exclusivamente para la prueba aislada, la copia temporal del mundo, sus manifiestos y `server-bedrock-verify-target`.
- `cargo clean` falló inicialmente porque Rust Analyzer mantenía abiertos dos DLL de macros. Tras confirmar que eran sus procesos `rust-analyzer-proc-macro-srv.exe` (PIDs 10112 y 8184), se cerraron esos helpers y `cargo clean` terminó: eliminó 25,136 archivos / 20.3 GiB y quitó `src-tauri\target`.

### Pendiente / no verificado

- MSI/NSIS generados, pero no instalados; no se probó la app instalada.
- La vista “Internos/Externos” no existe en la navegación disponible.
- No hubo jugador conectado; ninguna respuesta de `list` con 0 jugadores prueba conectividad externa.

## Addons Internos/Externos y prioridad de packs - 2026-12-04

Alcance estricto: solo estos dos cambios.

### 1. Pestanas Externos/Internos en Instalados

- **Verificada y funcional (backend):** `scan_installed_addons` clasifica como interno si el UUID esta en la lista oficial del servidor base, si la carpeta empieza por `vanilla`, `chemistry`, `experimental`, `editor`, `education`, `debug` o `server_`, o si el manifiesto declara autores con "Mojang". El resto queda como externo. Prueba real de solo lectura: 161 packs detectados, 141 internos y 20 externos; `vanilla` y `chemistry` quedaron en Internos.
- **Verificada y funcional (persistencia):** el boton manual guarda la decision en `%LOCALAPPDATA%\SERVER BEDROCK INTERFACE\addon_classification.json` por UUID y por nombre de carpeta. Las instalaciones hechas por la app se registran en `addon_origins.json` y quedan como externas salvo que el usuario las mueva manualmente.
- **Compilada pero no probada (UI):** pestanas `Externos` (por defecto) e `Internos` con contador, boton `A internos`/`A externos`, sin boton de desinstalar ni avisos para los internos. `npm run build` pasa; no se hicieron clics reales en esta sesion.
- **Limitacion real:** las instalaciones hechas por la app antes de este cambio no tienen registro de origen; se clasifican con las reglas normales. Las nuevas instalaciones si quedan registradas.

### 2. Prioridad de resource/behavior packs del mundo activo

- **Verificada y funcional (backend):** prueba unitaria `pack_order_is_written_with_backup_and_versions` crea un mundo temporal con dos packs, mueve uno hacia arriba, comprueba el orden devuelto, que se creo el backup y que `world_behavior_packs.json` conserva `pack_id` y `version` de cada entrada. Tambien comprueba que mover el primero otra vez devuelve error sin corromper nada.
- **Verificada y funcional (backend):** antes de escribir se copia el JSON real a `%LOCALAPPDATA%\SERVER BEDROCK INTERFACE\Backups\addons\pack_order_<fecha>_<tipo>\`. La escritura usa archivo temporal y reemplazo; solo se reordena el arreglo, no se reconstruyen los objetos.
- **Compilada pero no probada (UI):** seccion con listas separadas de Behavior Packs y Resource Packs del mundo activo, botones subir/bajar, numero de posicion y aviso de reinicio. La nota explica que arriba hay mayor prioridad porque Bedrock carga de abajo hacia arriba. `npm run build` pasa; no se pulsaron los botones en la app.
- **No probado en produccion:** el reordenamiento se probo sobre un mundo temporal, no sobre `Bedrock level` en ejecucion. No se reinicio el servidor para comprobar el efecto en el juego.

### Validacion de codigo de este alcance

- `cargo check`: pasa.
- `npm run build`: pasa.
- `cargo test pack_order_is_written_with_backup_and_versions`: pasa (1/1).
- `cargo test scan_real_server_read_only`: pasa y comprueba sobre el servidor real que los packs `vanilla` y `chemistry` quedan como internos.

- Al cierre no se dejó ningún proceso de la app, Bedrock ni Playit en ejecución.

## Updater
- tauri-plugin-updater integrado; clave publica en tauri.conf.json; privada en C:\Users\Usuario\.tauri\server-bedrock.key (fuera del repo). Endpoint configurable (vacio por defecto). scripts/release.ps1 y RELEASING.md creados. cargo check y npm run build OK.
