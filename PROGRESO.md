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
- No hay git. Backup del proyecto reportado por el usuario.

## PASO 1 — Servidor y Playit funcionando
- [x] 1a playit.rs corregido + cargo check 0 errores [Verificada: compila]
- [x] 1b sin ventanas parpadeantes: sysinfo + CREATE_NO_WINDOW en todo Command [Verificada: compila]
- [x] 1c bedrock_server.exe directo, current_dir raíz, sin \\?\, stdio conectado, consola en vivo + stdin [Verificada con ejecución real: arranca, responde a `list` y a `stop`]
- [x] 1d estados reales + código salida + últimas 30 líneas + causa probable [Compilada pero no probada en UI]
- [x] 1e 3 chequeos en UI; RakNet se muestra "No aplica" con transport=nethernet [Verificada la lógica; UI no pulsada]
- [x] 1f stop con "stop", espera 20 s, sin duplicados ni huérfanos [Verificada con ejecución real: exit 0, sin procesos]
- [x] 1g Playit: ruta elegida, current_dir, --stdout, 4 estados, claim, dirección copiable [Compilada pero no probada con Playit desde la app]
- [x] 1h frontend actualizado (Dashboard/Playit), sin datos DEMO [Verificada: npm run build 0 errores]
- [ ] 1i PRUEBA REAL: mecánica verificada (arranque/list/stop/limpieza). Falta pulsar la UI y el caso de puerto ocupado (con nethernet el servidor NO falla al ocupar 19132; se detecta y se avisa, y si muere se marca Caído).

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
- [x] 2e pestaña Instalados (escaneo real, icono, mundos activos, problemas) [Backend verificado con los 159 packs reales; UI compilada pero no pulsada]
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
- [x] 3d backup en caliente con save hold/query/resume [Conectado a backup_world_path: requiere servidor en ejecución y mundo activo; la copia solo se completa tras save hold/query, validación de level.dat y save resume]
- [x] 3e interfaz de restauración [Compilada: verifica estado, tamaño y estructura (incluido level.dat), exige confirmación, crea backup previo y avisa que el servidor quedará detenido; no es una verificación criptográfica]
- [x] 3f PRUEBA backup/modificar/restaurar [Verificada con bedrock_server.exe 1.26.66.1 y una copia aislada del mundo real: save hold/query/resume, marcador post-backup eliminado al restaurar, SHA-256 coincide en 8/8 archivos, el mundo restaurado arranca, responde a list y ambos cierres salen con código 0]

## PASO 4 — Jugadores reales
- [x] 4a conectados desde log (Player connected / Player disconnected) + comando list [Compilada pero no probada en UI]
- [x] 4b kick / op / deop con saneo de comandos (sin \n \r ; &) [Compilada pero no probada en UI]
- [x] 4c bloqueo administrado por app (blocklist.json en config/) [Compilada pero no probada en UI]
- [ ] 4d prueba de parseo (real o con líneas de ejemplo, indicándolo)

## PASO 5 — Entrega
- [x] 5a cargo check / npm run build [Ambos pasan; `cargo test --lib`: 11/11. `cargo fmt --check` falla por diferencias de formato previas en múltiples módulos Rust y no se reformateó el proyecto completo]
- [ ] 5b Release + MSI + NSIS + instalar y abrir [Release, MSI y NSIS generados; falta instalación/apertura. Rutas: `src-tauri/target/release/server-bedrock-interface.exe`; `src-tauri/target/release/bundle/msi/SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi`; `src-tauri/target/release/bundle/nsis/SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe`]
- [x] 5c sello de versión y fecha visible [Mostrado en Dashboard y en sobre de la app: versión 1.0.0, fecha de compilación]
- [ ] 5d prueba punta a punta con servidor real [Pendiente: probar flujo completo desde la app compilada con servidor real]
- [ ] 5e AUDITORIA.md honesto [C creada manualmente con clasificación de todas las funciones]

## Registro de cambios
(formato: fecha — paso — qué se hizo — qué quedó sin probar)
- 2026-12-03 — Paso 1 — Reescritos server.rs y playit.rs (proceso directo, stdio, estados, watchdog, sysinfo, UDP v4/v6, Playit --stdout/claim/túnel, limpieza al cerrar). Frontend: tipos, store, Dashboard con verificación y sin DEMO, PlayitPage con 4 estados reales. — Sin probar: clics en la UI; Playit iniciado desde la app; caso de caída real.
- 2026-12-03 — Paso 2 — Addons: manifest tolerante (BOM, comentarios, comas finales, versiones texto), extracción segura con límites, instalación real en behavior/resource_packs, activación por UUID+versión en el mundo, actualización sin duplicar, papelera con restaurar, backups previos, avisos de dependencias/scripts/min_engine y pestaña Instalados con datos reales del disco. Pruebas unitarias: 4 pasan (addon temporal, zips malos, traversal, 159 packs reales). — Sin probar: clics de la UI (arrastrar, actualizar, desinstalar), iconos en pantalla y avisos concretos de dependencia/scripts.
- 2026-12-03 — Paso 4 — Jugadores reales: comandos Rust kick_player, op_player, deop_player, allowlist_add/remove/list/reload, blocklist_add/remove/list, get_connected_players (parsea "Player connected:" / "Player disconnected:" del log); saneo de entrada (sin \n \r ; &); bloqueo administrado por app en config/blocklist.json (Bedrock no tiene ban nativo). Frontend PlayersPage reescrito sin datos DEMO: tabla real, expulsar, operador, bloquear/desbloquear, lista de bloqueados visible. Backend y frontend compilan (0 errores). — Sin probar: clics en UI (servidor no corriendo con jugadores reales), prueba de parseo con líneas de ejemplo.
- 2026-12-03 — Paso 3 — Mundos y backups: listar mundos (UI completa con tabla y filtros); importar .mcworld (backend inspect_mcworld + import_mcworld listos; UI muestra preview de level.dat, nombre y modo replace/rename); cambiar de mundo (backend set_world_active con backup automático y reinicio; UI simplificada). Backend compila y concede. Sin pulir: UI completa de backup en caliente, restauración con validación, rotación de copias.

- 2026-12-03 — Paso 3e — Se conectó la UI de backup en caliente al flujo validado (solo servidor activo y mundo activo), y se implementó restauración de backups de mundo tras verificación estructural/tamaño, confirmación y backup previo automático. `cargo check`, `npm run build` pasan y `cargo test --lib` da 11/11. Sin probar todavía: operaciones con Bedrock real. `cargo fmt --check` detecta formato previo en múltiples archivos Rust; no se aplicó formato global.
- 2026-12-03 — Paso 3f — Prueba real con el ejecutable Bedrock 1.26.66.1 y copia aislada del mundo instalado. `save hold/query` confirmó ready-to-copy; se hizo copia, se modificó el mundo con un marcador, se detuvo y restauró; SHA-256 coincidió en 8/8 archivos y el marcador desapareció. El mundo restaurado volvió a iniciar, respondió `list` y paró con código 0. No se tocó el mundo productivo. UI de restauración todavía no pulsada.
- 2026-12-03 — Paso 5b — `npm run tauri build -- --bundles msi,nsis` generó Release x64: EXE (24,381,440 bytes), MSI es-ES (10,948,608 bytes) y NSIS (5,886,950 bytes), rutas listadas arriba y verificadas en disco. Aún no instalado/abierto desde instalador; sigue la prueba E2E.
