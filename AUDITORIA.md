# Auditoría de verificación — Server Bedrock Interface

Fecha de revisión: 2026-12-04.

## Verificado en ejecución

### Servidor y diagnóstico de inicio

- El ejecutable configurado coincide con `C:\Users\Usuario\Downloads\bedrock-server-1.26.66.11231\bedrock_server.exe`; `current_dir` corresponde a la carpeta del servidor.
- En pruebas previas, Dev (PID 68168) y EXE Release (PID 74444) iniciaron el Bedrock real, esperaron `Server started.`, recibieron `list` (`There are 0/10 players online`) y pararon con código 0. No quedó Bedrock huérfano.
- En la prueba final del EXE Release, con hashes del mundo capturados antes, Bedrock inició como PID 100148, mostró PID y readiness en el Dashboard, `list` respondió `0/10` y la parada desde UI devolvió código 0. `tasklist` no encontró `bedrock_server.exe` restante. Los hashes cambiaron durante el guardado: 8 archivos antes, 9 después; 3 cambiaron, 3 se añadieron y 2 se retiraron. El snapshot no se restauró.
- Antes de corregir el frontend, se reprodujo un rechazo silencioso con un proceso externo (PID 42496): el backend protegió contra duplicados, pero la promesa rechazada quedó sin mensaje visible. Después, con un proceso externo controlado (PID 71080), la Release mostró el rechazo y su PID; no creó otra instancia y el proceso externo terminó limpiamente.
- El síntoma exacto reportado —la UI anuncia “iniciado” sin que sobreviva un proceso— no se reprodujo durante los inicios normales. El rechazo silencioso por duplicado sí se reprodujo y se corrigió, pero no se afirma que fuese necesariamente la misma causa. La Release final abrió con la ruta real y el mundo `Bedrock level` activo; después se probó el ciclo productivo descrito arriba.
- El log persistente está en `%APPDATA%\com.serverbedrockinterface.app\logs\server-start.log`. Registra la configuración de lanzamiento, PID, salida, readiness y código en los intentos ejecutados. El nuevo marcador explícito para fallos antes del spawn quedó compilado, pero no se provocó ese fallo después del cambio.

### Backup y restauración

- En una copia aislada de un mundo real se completó el backup en caliente, se añadió un marcador y se restauró desde la UI.
- El backup previo conservó el marcador; la copia restaurada no. Los hashes SHA-256 de los 8 archivos restaurados coincidieron con el backup de referencia.
- La validación funcional de la aplicación es estructural/tamaño; SHA-256 fue una comprobación independiente de esa restauración, no una garantía criptográfica implementada por la aplicación.

### Mundos y addons

- Se creó un `.mcworld` desde una copia del mundo Bedrock real. `inspect_mcworld` confirmó `level.dat` y la importación real lo agregó a la copia aislada. Worlds lo mostró y la acción “Cambiar mundo” se pulsó en UI local; la confirmación fue aceptada por automatización CDP y el mundo activo cambió en la tabla y en `scan_worlds`.
- El selector nativo de archivo `.mcworld` no se completó. Por tanto, está verificado el backend de inspección/importación y la UI de lista/cambio, no la selección manual del archivo.
- Se instaló una copia del pack real `Chemistry` mediante `import_addon_files`. La UI Instalados mostró el pack y el aviso de dependencia faltante. Se pulsó desinstalar en la UI, se aceptó la confirmación mediante CDP y el escaneo posterior devolvió cero packs instalados en la copia.
- La selección mediante el selector nativo de archivos para addons tampoco se probó.
- Las pruebas de Worlds/Addons se hicieron con una copia aislada. Los 8 hashes de los archivos del mundo productivo coincidieron antes y después de esa prueba. La configuración de producción se restauró y se eliminaron la copia y los artefactos temporales.

### Otras pruebas

- La prueba E2E anterior sobre copia aislada conectó Playit con 2 túneles, mostró 159 packs y detuvo los procesos Bedrock/Playit sin huérfanos.
- `cargo test --lib`: 14/14. Las pruebas del parser de jugadores usan líneas **de ejemplo**; no hubo jugador conectado para probar kick/op/deop, allowlist o blocklist.
- `cargo check`, `cargo fmt -- --check` y `npm run build` terminaron correctamente.

## Solo compilado o generado

- La Release final se compiló y se probó con el ciclo real descrito en “Servidor y diagnóstico de inicio”.
- Se generaron los instaladores MSI y NSIS. Rutas:
  - `C:\Users\Usuario\Documents\TONANZI-DEV\src-tauri\target\release\bundle\msi\SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi`
  - `C:\Users\Usuario\Documents\TONANZI-DEV\src-tauri\target\release\bundle\nsis\SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe`
- El intento de instalación silenciosa del MSI final terminó con código 1603 y error MSI 1925: se requieren privilegios de administrador. No se instaló el MSI, no se abrió una app instalada y no se probó el instalador NSIS.
- No se forzó un fallo de spawn para verificar en ejecución el nuevo detalle de log `CHILD_PID=none` / `EXIT_CODE=not-started`.

## Advertencias observadas

- Rust compila con advertencias existentes de imports/variables/dead code y dependencias sin uso.
- Vite avisa que un import dinámico de `@tauri-apps/api/core` no separará un chunk. Tauri también avisa que el identificador de bundle termina en `.app` (recomendación para macOS).
- Durante la automatización no se pudo habilitar Computer Use en la sesión desatendida; los botones de cambio/desinstalación se probaron en el WebView2 local y los diálogos `confirm` se aceptaron por CDP. No se afirma prueba manual de escritorio.

## Rendimiento — implementado, no validado en servidor real

- La pestaña usa `sysinfo` para obtener CPU, memoria y PID del proceso correspondiente al ejecutable configurado; refresca métricas cada 1,5 s y jugadores cada 5 s.
- La edición de `view-distance` (5–32), `tick-distance` (4–12) y `max-threads` (0–256) valida en frontend y backend. El guardado crea y registra un backup de `server.properties` antes de reemplazarlo, conserva comentarios/otras propiedades y muestra la ruta del backup. La UI avisa que hace falta reiniciar.
- Verificado por código: `cargo check`, `cargo test --lib` (18/18), `cargo fmt --check` y `npm run build`.
- No verificado en ejecución: visualización de CPU/RAM mientras Bedrock está activo, conteo/lista de jugadores desde una sesión real, creación de backup y guardado de propiedades. No se modificó el servidor productivo.
- El ping opcional a 8.8.8.8 y Playit no se implementó.

## Artefactos finales

- EXE: `C:\Users\Usuario\Documents\TONANZI-DEV\src-tauri\target\release\server-bedrock-interface.exe` — 24,453,632 bytes.
- MSI: ruta indicada arriba — 10,981,376 bytes.
- NSIS: ruta indicada arriba — 5,897,026 bytes.
- Log: `C:\Users\Usuario\AppData\Roaming\com.serverbedrockinterface.app\logs\server-start.log`.
