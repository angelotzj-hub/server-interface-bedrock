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

## Rendimiento — implementado y validado en servidor real

- La pestaña usa `sysinfo` para obtener CPU, memoria y PID del proceso correspondiente al ejecutable configurado; refresca métricas cada 1,5 s y jugadores cada 5 s.
- La edición de `view-distance` (5–32), `tick-distance` (4–12) y `max-threads` (0–256) valida en frontend y backend. El guardado crea y registra un backup de `server.properties` antes de reemplazarlo, conserva comentarios/otras propiedades y muestra la ruta del backup. La UI avisa que hace falta reiniciar.
- Verificado por código: `cargo check`, `cargo test --lib` (18/18), `cargo fmt --check` y `npm run build`.
- Verificado en producción: PID 116452/124884, CPU observada 0.0%, RAM aproximada 303–308 MB y 0 jugadores. Se guardó `view-distance=10`, `tick-distance=4`, `max-threads=8`; el backup mostrado por la app conservó 32/4/8 y las demás líneas coincidieron. Después del reinicio, la UI volvió a leer 10/4/8. No hubo jugador real.
- El ping opcional a 8.8.8.8 y Playit no se implementó.

## Fase final de pruebas — 2026-12-04

### Evidencia observada

- EXE Release con ruta de producción. Cinco ciclos de inicio/readiness/`list`/parada: PIDs 115676, 115200, 113316, 116424 y 114884; cada uno registró readiness, respuesta de 0/10 jugadores, código de salida 0 y ninguna instancia restante.
- Dos reinicios de UI consecutivos finalizaron correctamente: PID 117304 se detuvo con código 0 y fue reemplazado por 119436; luego 119436 se detuvo con código 0 y fue reemplazado por 116452. Los nuevos procesos llegaron a `Server started.`.
- Caída inesperada: `Stop-Process` aplicado únicamente al PID 123288. El log persistente registró `PROCESS_EXIT_CODE=-1`; el Dashboard mostró “Caído” y el código -1. El arranque de recuperación PID 124884 llegó a readiness.
- Ajustes de rendimiento guardados con backup previo; la configuración actual quedó en 10/4/8. Se reinició y se comprobó que la UI volvió a cargar dichos valores.
- Se observó una diferencia real entre el mensaje del servidor y el socket: con `transport=nethernet`, el log decía `Accepting clients on [::]:19132`, pero Windows solo mostraba UDP 7551 para Bedrock. El ensayo reversible con `transport=raknet` abrió UDP 19132 y respondió al ping, pero el propio Bedrock registró `TRANSPORT TYPE ERROR`: “NetherNet is the only supported transport type” y “Players will not be able to connect”. Se restauró `transport=nethernet` después de guardar y verificar backups; el transporte final es el soportado y UDP 19132 no está escuchando.
- La prueba RakNet contestó `list` (0/10) y se detuvo con código 0, pero no se considera funcional para jugadores debido al error explícito del ejecutable. Con NetherNet restaurado, el servidor volvió a iniciar, llegó a `Server started.` y también contestó `list` (0/10). El Dashboard indica “No aplica (NETHERNET)”.
- El manifiesto de hashes pre/post de esa prueba está en el estado de sesión local; la copia previa fue verificada contra los 8 archivos originales. Los archivos de mundo/LevelDB cambiaron durante arranque y parada; no se restauró el snapshot y el servidor volvió a arrancar.
- Playit se inició desde la app: PID 125040, cuenta `verified`, agente vinculado y conectado, 2 túneles cargados. El proceso de Playit y la UI siguieron vivos más de 60 s. El agente indica que el servicio de fondo no está instalado y que los túneles permanecen en línea mientras la ventana siga abierta.
- Estado final dejado abierto: EXE Release PID 113880, Bedrock PID 127848 y Playit PID 125040. UI: “En ejecución”, readiness confirmada y Playit conectado con 2 túneles; el Dashboard muestra “No aplica (NETHERNET)”. El proceso Bedrock usa UDP 7551, no UDP 19132.

### Límites pendientes

- La aplicación y los logs visibles de Playit no muestran la dirección pública (`No disponible`); no se inventa ni se ofrece una dirección para un amigo. No se conectó un jugador externo.
- El requisito de dejar UDP 19132 escuchando no se puede satisfacer con un transporte válido en esta versión: RakNet abre el puerto pero el servidor advierte que ningún jugador podrá conectar. Se dejó NetherNet, el único transporte que el servidor declara soportado; la conectividad remota aún requiere una dirección de Playit y una prueba con jugador.
- El botón de inicio está deshabilitado cuando Bedrock ya está ejecutándose. No se intentó arrancar una segunda instancia sobre el mismo mundo productivo; el rechazo visible de proceso externo está documentado en las verificaciones anteriores.
- La instalación final del MSI devolvió 1603 / MSI 1925 por requerir elevación administrativa. No se solicitó ni se eludió UAC; no se abrió una app instalada desde MSI y no se instaló NSIS.
- Sin jugador conectado, kick/op/deop y allowlist/blocklist continúan sin prueba real.

## Artefactos finales

- MSI: `C:\Users\Usuario\Documents\TONANZI-DEV\entrega\SERVER BEDROCK INTERFACE_1.0.0_x64_es-ES.msi` — 8,605,696 bytes.
- NSIS: `C:\Users\Usuario\Documents\TONANZI-DEV\entrega\SERVER BEDROCK INTERFACE_1.0.0_x64-setup.exe` — 4,406,961 bytes.
- El EXE Release se usó para la prueba, pero se eliminó de `src-tauri\target` mediante `cargo clean`.
- Log: `C:\Users\Usuario\AppData\Roaming\com.serverbedrockinterface.app\logs\server-start.log`.

## Cierre rápido — continuación del 2026-12-04

### Verificado

- Se completaron dos ciclos desde el EXE Release contra el servidor de producción. Bedrock PIDs 196108 y 198372; Playit PIDs 196404 y 198200. Cada ciclo mostró `Server started.`, respondió `list` con `There are 0/10 players online`, tuvo Playit conectado con 2 túneles y terminó desde UI con código 0. No quedaron Bedrock ni Playit huérfanos.
- Las 16 páginas disponibles abrieron sin excepciones JavaScript ni rechazos no controlados; Addons mostró 156 packs y Mundos 1/1 mundos. No hay una pestaña “Internos/Externos” en la navegación, por lo que esos conteos no están verificados.
- Se verificó backup comprimido y restauración exclusivamente sobre una copia aislada: 10 archivos y 384,081 bytes, ZIP de 380,698 bytes, SHA-256 `4d2dc0369fb72261ed11938db26a703848156554f6d13c875a2a895e8f6c8b45`; los 10 hashes restaurados coincidieron y el marcador temporal ya no estaba. El mundo productivo no fue restaurado.
- Los dos instaladores se generaron, copiaron a `entrega` y las copias dieron el mismo SHA-256 que los bundles originales. La app instalada no se probó.
- Se eliminaron la copia temporal, manifiestos y archivos/registros de backup que se crearon solo para la prueba aislada.
- `cargo clean` terminó tras liberar dos helpers Rust Analyzer que retenían DLLs generados. Resultado: 25,136 archivos y 20.3 GiB eliminados; `src-tauri\target` ya no existe.

### No probado / pendiente

- Los instaladores MSI y NSIS no se instalaron. El MSI permanece como paquete generado; no se probó inicio/parada desde una instalación.
- No existe la vista “Internos/Externos” en las páginas disponibles.
- No hubo jugador conectado; la respuesta `0/10` de `list` no demuestra conectividad pública.
- Estado final confirmado como cerrado: sin app, Bedrock ni Playit activos.
