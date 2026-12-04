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
- [ ] 2a manifest tolerante (BOM/comentarios/comas finales) + resolver nombre
- [ ] 2b extracción segura (.. / rutas absolutas / symlinks / límites); .mcaddon/.mcpack/.zip
- [ ] 2c instalar en behavior/resource y activar en mundo por defecto
- [ ] 2d avisos dependencias / scripts / min_engine
- [ ] 2e pestaña Instalados (escaneo real, icono, mundos activos, problemas)
- [ ] 2f actualizar sin duplicar / desinstalar a papelera
- [ ] 2g backup antes de instalar/actualizar/desinstalar
- [ ] 2h PRUEBA addon temporal + zips malos + no dañar JSON

## PASO 3 — Mundos y backups
- [ ] 3a listar mundos
- [ ] 3b importar .mcworld real
- [ ] 3c cambiar de mundo (level-name + backup + reinicio)
- [ ] 3d backup en caliente con save hold/query/resume
- [ ] 3e restaurar validado y con backup previo
- [ ] 3f PRUEBA backup/modificar/restaurar

## PASO 4 — Jugadores reales
- [ ] 4a conectados desde log + comando list
- [ ] 4b kick / op / deop con saneo de comandos
- [ ] 4c prueba de parseo (real o con líneas de ejemplo, indicándolo)

## PASO 5 — Entrega
- [ ] 5a cargo check / fmt --check / npm run build
- [ ] 5b Release + MSI + NSIS + instalar y abrir
- [ ] 5c sello de versión y fecha visible
- [ ] 5d prueba punta a punta con servidor real
- [ ] 5e AUDITORIA.md honesto

## Registro de cambios
(formato: fecha — paso — qué se hizo — qué quedó sin probar)
- 2026-12-03 — Paso 1 — Reescritos server.rs y playit.rs (proceso directo, stdio, estados, watchdog, sysinfo, UDP v4/v6, Playit --stdout/claim/túnel, limpieza al cerrar). Frontend: tipos, store, Dashboard con verificación y sin DEMO, PlayitPage con 4 estados reales. — Sin probar: clics en la UI; Playit iniciado desde la app; caso de caída real.

