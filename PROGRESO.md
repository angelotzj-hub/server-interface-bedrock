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
- [ ] 1a playit.rs terminado/corregido + cargo check 0 errores
- [ ] 1b ninguna ventana parpadeante (sysinfo; todo Command con CREATE_NO_WINDOW)
- [ ] 1c bedrock_server.exe directo, current_dir raíz, sin \\?\, stdio conectado, consola en vivo + stdin
- [ ] 1d estados reales Detenido/Iniciando/En ejecución/Deteniéndose/Caído + código salida + últimas 30 líneas + causa
- [ ] 1e 3 chequeos en UI: proceso vivo + "Server started." + RakNet (o "no aplica" si transport != raknet)
- [ ] 1f stop con "stop" y espera 20 s, sin duplicados ni huérfanos
- [ ] 1g Playit: ruta elegida, current_dir, --stdout, estados separados, claim link, dirección copiable
- [ ] 1h frontend actualizado (Dashboard/Console/Playit), sin datos DEMO
- [ ] 1i PRUEBA REAL: iniciar, list, detener, Get-Process limpio, fallo por puerto ocupado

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
