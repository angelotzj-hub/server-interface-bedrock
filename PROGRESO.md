# PROGRESO — Server Bedrock Interface

> Control de avance entre turnos. Si te quedas sin límite, lee este archivo para retomar.
> Clasificación: [Verificada y funcional] / [Compilada pero no probada] / [Pendiente] / [No implementada]

Proyecto: `C:\Users\Usuario\Documents\TONANZI-DEV`
Servidor real: `C:\Users\Usuario\Downloads\bedrock-server-1.26.66.11231`

## Estado de partida (inspeccionado)
- server.rs: escritura a medias, con error de sintaxis (llave extra en send_raknet_ping) y `State` movido a `tokio::spawn` (no compila). Ping RakNet mal formado. Chequeo de puerto en TCP (Minecraft es UDP). No calcula `port_responding`.
- playit.rs: edición cortada. Llama `is_process_running_sysinfo` (no existe), `parse_tunnel_info` con firma distinta (3 args vs 2), usa tasklist (ventana). No usa `--stdout`.
- config guardada: server_path correcto; server_executable = ruta absoluta del exe; playit_path = `playit-windows-x86_64-signed.exe`; playit_config.executable_path vacío.
- Servidor real: tarda ~7 s en "Server started."; `transport=nethernet` (el ping RakNet a 19132 NO responde por diseño; hay que mostrarlo como "no aplica").
- Playit real 2.1.0: `--stdout` corre en primer plano y ya tiene secreto (agent_id + tunnel_count=2). No imprime la dirección pública en los logs.
- Repositorio Git disponible; se conservan los commits previos del trabajo. Backup del proyecto reportado por el usuario.

## PASO 1 — Servidor y Playit funcionando
- [x] 1a playit.rs corregido + cargo check 0 errores [Verificada: compila]
- [x] 1b sin ventanas parpadeantes: sysinfo + CREATE_NO_WINDOW en todo Command [Verificada: compila]
- [x] 1c bedrock_server.exe directo, current_dir raíz, sin \\?\, stdio conectado, consola en vivo + stdin [Verificada con ejecución real: arranca, responde a `list` y a `stop`]
- [x] 1d estados reales + código salida + últimas 30 líneas + causa probable [Compilada pero no probada en UI]
- [x] 1e 3 chequeos en UI; RakNet se muestra "No aplica" con transport=nethernet [Dashboard Release mostró los 3 estados con el servidor real en copia aislada]
- [x] 1f stop con "stop", espera 20 s, sin duplicados ni huérfanos [Verificada con ejecución real: exit 0, sin procesos]
- [x] 1g Playit: ruta elegida, current_dir, --stdout, 4 estados, claim, dirección copiable [UI Release detectó ejecutable, agente vinculado y 2 túneles conectados; luego se detuvo desde UI]
- [x] 1h frontend actualizado (Dashboard/Playit), sin datos DEMO [Verificada: npm run build 0 errores]
- [x] 1i PRUEBA REAL: arranque, `list`, stop y limpieza verificados desde la Release con una copia aislada del servidor Bedrock real. No se probó el caso de puerto ocupado.

Notas reales del Paso 1:
- Bedrock tarda ~6 s en "Server started.".
- `transport=nethernet`: el ping RakNet a 19132 no responde por diseño → la UI lo muestra como "No aplica (nethernet)".
- Con UDP 19132 ocupado en IPv4, el servidor real igual arranca (escucha en [::]). Por eso el conflicto es aviso, no bloqueo; el estado Caído se decide por salida real del proceso.
- Playit real 2.1.0: `--stdout` funciona, ya hay secreto (agent_id, 2 túneles) y no imprime la dirección pública en el log.


## PASO 2 — Addons
- [x] 2a manifest tolerante (BOM/comentarios/comas finales/versión texto) + resolver nombre desde texts/en_US.lang [Verificada con pruebas unitarias y con 159 manifests reales del servidor: 0 inválidos]
- [x] 2b extracción segura (.. / rutas absolutas / symlinks / límites); .mcaddon/.mcpack/.zip [Verificada con pruebas: zip con `..` y con ruta absoluta se rechazan; instalación real de .mcaddon con BP+RP]
- [x] 2c instalar en behavior/resource y activar en mundo por defecto [Verificada con servidor temporal: crea carpetas en behavior_packs/resource_packs y escribe world_*_packs.json con UUID+versión]
- [x] 2d avisos dependencias / scripts / min_engine [Compilada; aviso de actualización de versión verificado en prueba. Avisos de dependencia/scripts/min_engine no ejercitados en UI]
- [x] 2e pestaña Instalados (escaneo real, icono, mundos activos, problemas) [UI Release escaneó y mostró 159 packs de la copia real del servidor]
- [x] 2f actualizar sin duplicar / desinstalar a papelera [Actualización verificada en prueba (misma carpeta, JSON con versión nueva); papelera y restauración verificadas; botones de UI no pulsados]
- [x] 2g backup antes de instalar/actualizar/desinstalar [Implementado: copia el mundo + JSON en cada instalación/actualización y antes de desinstalar; verificado que se crea el respaldo en la prueba]
- [x] 2h PRUEBA addon temporal + zips malos + no dañar JSON [Verificada: addon temporal install/update/scan/trash/restore; zip sin manifest y zip corrupto fallan; lectura real del servidor sin modificar nada (el mundo real no tenía JSON de packs)]

Notas reales del Paso 2:
- `manifest.json` reales usan `version` como texto ("3.1.1") y dependencias con `version: "2.1.0"` o `"beta"`: ahora se aceptan ambos formatos.
- El servidor real tiene 159 packs detectados (84 behavior + 75 resource), todos con manifest válido; sus mundos no tenían `world_*_packs.json` (no había nada activado).
- Los iconos se muestran con protocolo `asset` limitado en tiempo de ejecución a la carpeta del servidor configurada.
- La instalación respalda el mundo completo antes de tocar nada; puede tardar si el mundo es grande.


## PASO 3 — Mundos y backups
- [x] 3a listar mundos (backend verificado; UI muestra lista con nombre, tamaño, estado, acciones)
- [x] 3b importar .mcworld real (backend: inspect_mcworld + import_mcworld implementados; UI muestra preview con level.dat validación, nombre, modo replace/rename; falta pulir UI de cambio de mundo)
- [x] 3c cambiar de mundo (backend set_world_active implementado con backup automático; UI simplificada - botón "Cambiar mundo" disponible pero requiere pulir confirmación)
- [x] 3d backup en caliente con save hold/query/resume [Verificado desde la UI Release contra el servidor Bedrock real en una copia aislada; 8 archivos copiados tras la respuesta de guardado]
- [x] 3e interfaz de restauración [Verificada desde Backups en Release: validación estructural/tamaño, confirmación aceptada, backup previo automático y servidor detenido; no es una verificación criptográfica]
- [x] 3f PRUEBA backup/modificar/restaurar [En la copia aislada con Bedrock 1.26.66.1, el backup caliente de UI quedó completo (8 archivos, 7,639 bytes). Se añadió un marcador y se restauró desde UI; el backup previo quedó con el marcador (9 archivos), el restaurado coincidió por SHA-256 con el snapshot (8/8), no conservó el marcador y el servidor quedó detenido.]

## PASO 4 — Jugadores reales
- [x] 4a conectados desde log (Player connected / Player disconnected) + comando list [Compilada pero no probada en UI]
- [x] 4b kick / op / deop con saneo de comandos (sin \n \r ; &) [Compilada pero no probada en UI]
- [x] 4c bloqueo administrado por app (blocklist.json en config/) [Compilada pero no probada en UI]
- [ ] 4d prueba de parseo (real o con líneas de ejemplo, indicándolo)

## PASO 5 — Entrega
- [x] 5a cargo check / npm run build [Ambos pasan; `cargo test --lib`: 12/12. `cargo fmt --check` detecta diferencias de formato en varios módulos Rust; no se reformateó el proyecto completo.]
- [x] 5b Release + MSI + NSIS [Generados tras las últimas correcciones. Release EXE: 24,393,728 bytes; MSI es-ES: 10,952,704 bytes; NSIS: 5,886,282 bytes. Rutas exactas abajo. No se instaló ninguno de los paquetes.]
- [x] 5c sello de versión y fecha visible [Mostrado en Dashboard y en sobre de la app: versión 1.0.0, fecha de compilación]
- [x] 5d prueba punta a punta con servidor real [Release: inicio, `list` (0/10), Playit vinculado/conectado (2 túneles), pestaña Instalados (159 packs), stop desde UI; no quedaron procesos Bedrock/Playit. Todo sobre copia aislada, no sobre el mundo productivo.]
- [x] 5e AUDITORIA.md honesto [Se separa evidencia ejecutada de funciones que solo compilan o siguen pendientes.]

Rutas de artefactos generados:
- `src-tauri/target/release/server-bedrock-interface.exe`
- `src-tauri/target/release/bundle/msi/SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi`
- `src-tauri/target/release/bundle/nsis/SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe`

## Registro de cambios
(formato: fecha — paso — qué se hizo — qué quedó sin probar)
- 2026-12-03 — Paso 1 — Reescritos server.rs y playit.rs (proceso directo, stdio, estados, watchdog, sysinfo, UDP v4/v6, Playit --stdout/claim/túnel, limpieza al cerrar). Frontend: tipos, store, Dashboard con verificación y sin DEMO, PlayitPage con 4 estados reales. — Sin probar: clics en la UI; Playit iniciado desde la app; caso de caída real.
- 2026-12-03 — Paso 2 — Addons: manifest tolerante (BOM, comentarios, comas finales, versiones texto), extracción segura con límites, instalación real en behavior/resource_packs, activación por UUID+versión en el mundo, actualización sin duplicar, papelera con restaurar, backups previos, avisos de dependencias/scripts/min_engine y pestaña Instalados con datos reales del disco. Pruebas unitarias: 4 pasan (addon temporal, zips malos, traversal, 159 packs reales). — Sin probar: clics de la UI (arrastrar, actualizar, desinstalar), iconos en pantalla y avisos concretos de dependencia/scripts.
- 2026-12-03 — Paso 4 — Jugadores reales: comandos Rust kick_player, op_player, deop_player, allowlist_add/remove/list/reload, blocklist_add/remove/list, get_connected_players (parsea "Player connected:" / "Player disconnected:" del log); saneo de entrada (sin \n \r ; &); bloqueo administrado por app en config/blocklist.json (Bedrock no tiene ban nativo). Frontend PlayersPage reescrito sin datos DEMO: tabla real, expulsar, operador, bloquear/desbloquear, lista de bloqueados visible. Backend y frontend compilan (0 errores). — Sin probar: clics en UI (servidor no corriendo con jugadores reales), prueba de parseo con líneas de ejemplo.
- 2026-12-03 — Paso 3 — Mundos y backups: listar mundos (UI completa con tabla y filtros); importar .mcworld (backend inspect_mcworld + import_mcworld listos; UI muestra preview de level.dat, nombre y modo replace/rename); cambiar de mundo (backend set_world_active con backup automático y reinicio; UI simplificada). Backend compila y concede. Sin pulir: UI completa de backup en caliente, restauración con validación, rotación de copias.

- 2026-12-03 — Paso 3e — Se conectó la UI de backup en caliente al flujo validado (solo servidor activo y mundo activo), y se implementó restauración de backups de mundo tras verificación estructural/tamaño, confirmación y backup previo automático. `cargo check`, `npm run build` pasan y `cargo test --lib` da 11/11. Sin probar todavía: operaciones con Bedrock real. `cargo fmt --check` detecta formato previo en múltiples archivos Rust; no se aplicó formato global.
- 2026-12-03 — Paso 3f — Prueba real con el ejecutable Bedrock 1.26.66.1 y copia aislada del mundo instalado. `save hold/query` confirmó ready-to-copy; se hizo copia, se modificó el mundo con un marcador, se detuvo y restauró; SHA-256 coincidió en 8/8 archivos y el marcador desapareció. El mundo restaurado volvió a iniciar, respondió `list` y paró con código 0. No se tocó el mundo productivo. UI de restauración todavía no pulsada.
- 2026-12-03 — Paso 5b — `npm run tauri build -- --bundles msi,nsis` generó Release x64: EXE (24,381,440 bytes), MSI es-ES (10,948,608 bytes) y NSIS (5,886,950 bytes), rutas listadas arriba y verificadas en disco. Aún no instalado/abierto desde instalador; sigue la prueba E2E.
- 2026-12-03 — Correcciones posteriores — El parser de `save query` ahora revisa todas las líneas nuevas, incluidos los resúmenes de archivos; se corrigieron argumentos Tauri a camelCase en el store y Settings, y `scanWorlds` actualiza Zustand. `cargo check`, `cargo test --lib` (12/12) y `npm run build` pasan.
- 2026-12-03 — Pasos 3e/5d — Release probada vía UI/WebView2 con la copia aislada del servidor real: mundos visible; backup caliente, verificación, confirmación y restauración probados; backup previo creado; hashes de los 8 archivos restaurados coinciden y desaparece el marcador. La app inició el servidor, `list` devolvió 0/10, Playit conectó agente y túneles (2), Instalados mostró 159 packs y ambos procesos se detuvieron desde UI sin huérfanos. Configuración de producción restaurada y copia/pruebas temporales retiradas. El mundo productivo no se modificó.
- 2026-12-03 — Paso 5b — Release regenerada después de las correcciones: `server-bedrock-interface.exe` 24,393,728 bytes; MSI 10,952,704 bytes; NSIS 5,886,282 bytes. Se probó el EXE Release, no la instalación desde los instaladores.
- 2026-12-03 — Nota de automatización — Los clics se ejecutaron en el WebView2 de la Release mediante CDP; el harness capturó los textos de confirmación/resultado y aceptó la restauración. La espera del primer diálogo nativo de backup agotó tiempo, pero la operación sí quedó `completed` en la base de datos y visible en Backups; no se afirma interacción manual del diálogo.
- 2026-12-03 — Arranque silencioso — Se corrigió el rechazo no manejado al iniciar/detener/reiniciar: los errores quedan en `ServerStatus.last_error`, se muestran como notificación y detalle persistente; el Dashboard deshabilita iniciar durante transiciones y muestra el código de salida cuando existe. `cargo check`, `cargo test --lib` (12/12), `npm run build` y `npm run tauri build -- --no-bundle` pasan. En Release se inició Bedrock desde la UI (PID 41336) y se detuvo desde la UI con código 0, sin proceso huérfano. La ruta ejecutable observada fue la carpeta configurada de producción; el mundo visible era `SBI_Restore_Test`. No se hizo snapshot/hash del mundo en esta prueba, así que no se afirma que sus archivos quedaran sin cambios. El PID externo 42496 ya no estaba activo cuando se hizo clic; el rechazo duplicado posterior al cambio no se volvió a probar visualmente. Instaladores MSI/NSIS no se regeneraron para este cambio.
