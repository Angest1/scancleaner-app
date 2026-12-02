---
name: desktop-shell
description: Shell Tauri, puente IPC, CSP, capacidades, datos locales, build portable y CI de ScanCleaner. Read before touching `src-tauri/tauri.conf.json`, `src-tauri/capabilities/default.json`, `src-tauri/src/desktop.rs`, `src-tauri/src/commands/mod.rs`, `src/lib/ipc.ts`, `index.html`, `package.json`, `.github/workflows/ci.yml` or the `release-portable` build.
metadata:
  kind: project
  extends: desktop-app-hardening, desktop-release
---

# Shell de escritorio y release (desktop-shell)

## Purpose and scope

Una sola ventana (`main`) con contenido empaquetado, un ícono de bandeja que sobrevive a ella, un puente IPC de comandos propios y un binario portable que el usuario ejecuta desde `release-portable\ScanCleaner.exe`. Sin red, sin autoactualización y sin plugins de Tauri.

## Files

```
src-tauri/tauri.conf.json            CSP, hooks de build, bundle NSIS
src-tauri/capabilities/default.json  permisos de la ventana main
src-tauri/src/desktop.rs             arranque, instancia única, ventana, lista de comandos
src-tauri/src/startup.rs             argumentos de arranque
src-tauri/src/commands/mod.rs        comandos expuestos a la UI
src-tauri/src/commands/scheduled.rs  comandos de limpieza programada e historial
src-tauri/src/commands/preinstalled.rs  comandos de apps preinstaladas
src-tauri/src/history/               historial de espacio: carpeta `history` junto al índice, archivos `.schist` (frames LZ4+CRC por snapshot), reloj inyectable (`Clock`), retención y diff; `hooks.rs` toma el snapshot (diario cada 10 min desde `desktop.rs`, pre-limpieza antes de `cmd_execute_cleanup`, `cmd_dev_execute` y las limpiezas programadas) y nunca falla ni modifica la limpieza
src-tauri/src/commands/history.rs    comandos de solo lectura de la vista Cambios
src-tauri/src/commands/gaming.rs     comandos del apartado Gaming
src-tauri/src/commands/search.rs     comandos de la búsqueda (`cmd_search_*`) y su sesión (`SearchState`)
src-tauri/src/search/                motor de búsqueda sobre el índice, exportación CSV y búsquedas guardadas
src-tauri/src/gaming/catalog.json    tarjetas, pasos, accesos y fuentes
src-tauri/src/gaming/hardware.rs     lecturas del sistema (DXGI, pantalla, energía, WMI)
src-tauri/src/scheduled/session.rs   ejecución dentro de la app y autorreparación de tareas
src-tauri/src/scheduled/retry.rs     reintento de una ejecución pospuesta (tarea de un solo uso)
src-tauri/src/background/game_watch.rs bandeja en silencio con un juego en curso
src-tauri/src/scheduled/delegate.rs  named pipe por usuario entre instancias de la app
src-tauri/src/background/lifecycle.rs  transiciones ventana, bandeja y salida (sin Windows ni Tauri)
src-tauri/src/background/shell.rs    las ejecuta en la app real
src-tauri/src/background/instance.rs instancia única
src-tauri/src/background/index.rs    índice en memoria sin ventana
src-tauri/src/background/exit.rs     secuencia de salida y cierre de sesión
src-tauri/src/background/tray.rs     ícono y menú; lo que dicen, en tray_model.rs
src-tauri/src/background/tray_owner.rs  borra el ícono al salir y los huérfanos al arrancar
src-tauri/src/background/autostart.rs  inicio con Windows
src-tauri/src/background/explorer_menu.rs  menú clásico del Explorador (docs/EXPLORER_MENU.md)
src-tauri/src/background/alerts.rs   alertas de espacio
src-tauri/src/commands/background.rs comandos de segundo plano
src/lib/restoreWindow.ts             contenido de una ventana recreada
src/hooks/useBackgroundRequests.ts   páginas y preguntas que pide la bandeja
scripts/gen-tray-icons.mjs           genera src-tauri/icons/tray/
docs/BACKGROUND_MODE.md              modos, salida y cómo desactivarlo
src-tauri/windows-hooks.nsh          pone el menú del Explorador al instalar; lo quita, con las tareas programadas y el inicio con Windows, al desinstalar
src-tauri/src/apps/mod.rs            apps instaladas y desinstalación nativa
src-tauri/src/state.rs               estado compartido
src-tauri/src/index/snapshot.rs      snapshots con magic, versión y CRC32
src-tauri/build.rs                   manifiesto, recursos y `locales/` incrustados
src-tauri/src/i18n/                  idioma de Windows, mensajes `[[clave|var=valor]]` y formatos
src-tauri/src/commands/language.rs   idioma activo y cambio sin reiniciar
locales/                             textos de la ventana, la bandeja y los avisos
scripts/check-translations.mjs       `pnpm check-translations`, también en CI
src/lib/ipc.ts                       cliente IPC tipado
src/lib/ipcTypes.ts                  tipos compartidos
index.html                           script inline de tema (hash en la CSP)
package.json                         scripts y packageManager
.github/workflows/ci.yml             CI en Windows, más el job de traducciones
.agents/rules/release-portable.md    procedimiento del portable
```

## Rules

- La CSP vive en `src-tauri/tauri.conf.json`. Tauri añade al compilar el hash del script inline de `index.html`. `style-src 'self'` no admite etiquetas `<style>` ni atributos `style` en HTML; la prop `style` de React usa CSSOM y sí funciona.
- La CSP solo se aplica al build empaquetado; `pnpm tauri dev` carga el servidor de Vite sin ella. Cualquier cambio de estilos, fuentes o imágenes se prueba en el build.
- Un comando nuevo valida sus argumentos en Rust, corre en `spawn_blocking` si toca disco y devuelve datos paginados o proyectados. El árbol completo nunca cruza el puente.
- `pnpm tauri build` compila primero el servicio (`pnpm build:service`) y lo incrusta; la feature `gui` agrupa todo lo que usa Tauri.
- El único gestor es pnpm (versión en `packageManager`). Los hooks de Tauri, la CI, el README y la regla del portable usan pnpm.
- El motor no devuelve textos traducidos: `crate::msg!("clave", var = …)` dentro del mismo `String`. `crate::t!` solo donde el texto sale de la app (bandeja, avisos, tareas, título). Los logs van en inglés.
- El idioma sale de `locales/index.json` (registro único, también para la detección). `main.tsx` espera `cmd_get_language` antes de pintar.
- Las pruebas de Rust corren en inglés; para comprobar otro idioma, `i18n::resolve_in`.
- Cambiar el idioma reescribe las tareas de usuario si la limpieza programada está activa; las elevadas lo hacen al recrearse.
- Las actions de CI van fijadas por commit con la versión en comentario.

- `cmd_gaming_open` recibe el id de un ítem y una posición; el destino sale del catálogo compilado. `cmd_gaming_open_source` solo abre enlaces del catálogo.
- `src-tauri/src/gaming/` solo lee: una prueba revisa su código y falla si usa APIs que escriben el registro, servicios o características. Un ítem nuevo lleva fuente oficial y build probado, o `enabled: false` con `TODO: verificar`.
- Una lectura que falla es «desconocido», nunca un valor por defecto.
- `cmd_search_run` solo busca: devuelve un resumen y deja las filas en `SearchState`; la UI las pide por páginas (`cmd_search_page`, máximo 2000). Una búsqueda nueva cancela la anterior (una consulta vacía también: así la UI para el motor al vaciar el texto o cerrar) y una página de una búsqueda vieja, o de un índice que la app ya soltó, se rechaza con `[[errors.search.expired]]`; cada fila lleva la identidad de su nodo y `cmd_search_export` fija las filas antes del diálogo. Las búsquedas guardadas viven en `AppSettings.saved_searches`, se cambian solo con `cmd_search_saved_*` y `cmd_save_app_settings` no se ha tocado.
- `src-tauri/src/cli/`: el mismo exe con `scan`, `duplicates`, `clean`, `--version` o `--help` como primer argumento sale en `desktop::run` antes de `parse_startup_args`, sin ventana, bandeja ni instancia única; el resto de argumentos no cambia. `clean` solo borra con `--yes` y sin `--dry-run`, y lo hace con `scheduled::cli::run_headless` y `run_or_delegate` (nada propio). Nunca escribe el índice. Códigos 0 ok, 1 error, 2 parcial, 3 argumentos. Documentado en `docs/CLI.md`. `cmd_export_entries` y `src/export.rs` comparten las 7 columnas de CSV y JSON.
- `cmd_scheduled_*` cambia la configuración solo con `change()` (bloqueo, guardado y tareas en un paso; si las tareas fallan, se restaura). `tareaElevada` y `promovidaEn` no se aceptan desde la ventana.
- Toda transición de ventana pasa por `background::transition`, que la saca del hilo principal: crear o destruir la ventana en él se bloquea.
- El estado que deba sobrevivir a la bandeja vive en Rust. El webview se destruye y lo que haya en React se pierde; una pregunta o página pendiente se entrega con `cmd_background_take_request`.
- Nada de `src-tauri/src/background/` programa limpiezas: el horario es solo del Programador de tareas (lo vigila una prueba).
- Al salir no se pregunta nada después de `Lifecycle::leave`, y cada paso de `exit.rs` tiene plazo: también corre al apagar Windows.
- `process::exit` se salta la limpieza de Tauri, incluido el ícono: todo camino de salida con ícono pasa antes por `tray_owner::release`. Ocultarlo (`set_visible(false)`) no lo borra.
- `StartupApproved` solo se lee. La app no reactiva lo que el usuario desactivó.
- Menú del Explorador: solo sus tres claves `ScanCleaner` de HKCU, sin borrado recursivo; toda prueba usa `UserRegistry` simulado. La carpeta (`--explore`, `open_folder`) pasa por `startup::check_folder` en ambos lados y solo navega o escanea.
- El pipe entre instancias solo admite al mismo usuario y mensajes acotados; una app elevada no lo sirve.

## Control coverage

| ID | Status | Evidence | Notes |
|---|---|---|---|
| DSK-01.1 | met | `src-tauri/tauri.conf.json` | Sin `unsafe-inline` ni `unsafe-eval`; comprobada en el build empaquetado el 2026-11-29 |
| DSK-01.2 | partial | `src-tauri/src/desktop.rs` | Solo carga `index.html` y la CSP bloquea frames; falta un manejador que deniegue la navegación superior |
| DSK-01.3 | met | `src-tauri/src/desktop.rs` | Una ventana, solo contenido local |
| DSK-01.4 | gap | | `cmd_uninstall_app` ejecuta el comando que le envía la UI; debe resolverlo en Rust a partir del id de la app |
| DSK-01.5 | partial | `src-tauri/capabilities/default.json` | Solo `core:default`; los comandos propios no están declarados ni concedidos en el manifiesto |
| DSK-01.6 | partial | `src-tauri/src/cleaner/guardrails.rs` | Limpieza y protección validan en Rust; `cmd_uninstall_app`, `cmd_open_in_explorer` y `cmd_reconcile_paths` confían en sus argumentos |
| DSK-01.7 | met | `src-tauri/src/commands/mod.rs` | `spawn_blocking`, cancelación, progreso limitado y consultas proyectadas |
| DSK-01.8 | partial | `src-tauri/src/diagnostics/mod.rs` | Errores como texto, sin tipo; los logs son locales |
| DSK-01.9 | partial | `src-tauri/src/dev_cleaner/process.rs` | Listas de argumentos y timeout; los ejecutables se resuelven por PATH |
| DSK-01.10 | partial | `src-tauri/src/index/snapshot.rs` | Snapshots atómicos y con CRC; el archivo de protección de usuario ilegible se ignora sin aviso |
| DSK-01.11 | n/a | | La app no maneja secretos |
| DSK-01.12 | met | `src-tauri/src/background/instance.rs` | Instancia única también en la bandeja; en `startup.rs`, verbos privilegiados exactos y unidad validada |
| DSK-01.13 | met | `src-tauri/Cargo.toml` | La feature `devtools` no está activada |
| DSK-01.14 | partial | `src-tauri/src/desktop.rs` | Perfiles WebView2 separados; la sesión elevada lee datos que el usuario normal puede escribir |
| DSK-01.15 | met | `src-tauri/tauri.conf.json` | `connect-src` solo admite `'self'` e IPC |
| DSK-01.16 | gap | | Los tipos de `ipcTypes.ts` se mantienen a mano y no hay prueba de contrato |
| DSK-03.1 | met | `package.json` | pnpm en hooks, CI (`--frozen-lockfile`) y documentación |
| DSK-03.2 | met | `src-tauri/tauri.conf.json` | `beforeBuildCommand` compila la UI en la misma ejecución |
| DSK-03.3 | met | `.agents/rules/release-portable.md` | Copia verificada por hash |
| DSK-03.4 | met | `.agents/rules/release-portable.md` | Si la app está abierta se avisa; no se cierra el proceso |
| DSK-03.5 | gap | | Versión fija `1.0.0`, sin commit visible |
| DSK-03.6 | partial | `.agents/rules/release-portable.md` | El portable lleva `WebView2Loader.dll` y el servicio va incrustado sin esa dependencia; falta una prueba en un equipo limpio |
| DSK-03.7 | partial | `README.md` | Build interno sin firma con aviso de SmartScreen documentado; la firma queda pendiente para distribución pública |
| DSK-03.8 | gap | | Sin checksums ni SBOM publicados |
| DSK-03.9 | n/a | | Sin autoactualización |
| DSK-03.10 | partial | `src-tauri/tauri.conf.json` | NSIS por usuario; la desinstalación no retira el servicio opcional |
| DSK-03.11 | partial | `.github/workflows/ci.yml` | Actions por commit y permisos de solo lectura; hace `cargo check --release`, no un build completo |
| DSK-03.12 | partial | `.agents/rules/release-portable.md` | Prueba de humo manual |
| DSK-03.13 | met | `.gitignore` | `release-portable/`, `dist/` y `target/` ignorados |

## Manual steps

1. Firma de código (Azure Trusted Signing) antes de distribuir en público.

## Tests

`pnpm lint`, `pnpm typecheck`, `pnpm test`, `cargo clippy` y `cargo test`; para la CSP, abrir el build empaquetado y recorrer todas las vistas sin violaciones en consola.

## Common errors / traps

- Editar el script inline de `index.html` es seguro (Tauri recalcula el hash); moverlo a un manejador `onclick` no lo es.
- Minimizar llega como `Resized(0,0)`; cerrar la última ventana pide salir (`ExitRequested` sin código) y hay que impedirlo.
- `pnpm build` no regenera el portable: hace falta `pnpm tauri build --no-bundle` y la copia.
- Para añadir un comando: función en `commands/mod.rs`, registro en `desktop.rs`, cliente en `ipc.ts` y tipos en `ipcTypes.ts`.

- WMI: `CoSetProxyBlanket` va en cada interfaz devuelta (servicios y enumerador), o la consulta da 0x80041003. Una matriz `uint32` llega como `VT_I4`.
- `cleanmgr.exe` y `OptionalFeatures.exe` no aparecen en la lista de `ms-settings:`: se abren por su ruta en `System32`, solo los de `NATIVE_TOOLS`.

## Upstream candidates

- [x] `desktop-app-hardening`: la CSP se prueba en el build empaquetado, no en el servidor de desarrollo (promovido en 2.2.0)
- [x] `desktop-release`: gestor único declarado y copia verificada por hash (promovido en 2.2.0)
