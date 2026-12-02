---
name: cleanup-safety
description: Borrado y limpieza seguros de ScanCleaner - planes de un solo uso, lista negra, Papelera por defecto, staging de borrado rápido, comandos oficiales y log JSONL. Read before touching `src-tauri/src/cleaner/`, `src-tauri/src/dev_cleaner/`, `src-tauri/src/deletion/`, `src-tauri/src/protection/mod.rs`, `validate_target_path`, `is_protected_default`, `cmd_execute_cleanup`, `cmd_dev_execute` or `rules.json`.
metadata:
  kind: project
  extends: destructive-operations
---

# Limpieza y borrado (cleanup-safety)

## Purpose and scope

Todo lo que ScanCleaner elimina: temporales, cachés, Papelera, artefactos de desarrollo y archivos grandes. Un error aquí borra datos del usuario sin vuelta atrás.

| Flujo | Plan | Ejecución | Modo |
|---|---|---|---|
| Limpieza segura | `build_cleanup_plan` | `cmd_execute_cleanup` (id de plan + confirmación) | Papelera, permanente o vaciar Papelera |
| Limpieza Dev | `build_dev_cleanup_plan` | `cmd_dev_execute` (id de plan) | borrado de rutas o comando oficial |
| Borrado rápido | `stage_to_same_volume_trash` | `delete_tree_parallel_fast` en segundo plano | permanente con staging en el mismo volumen |

Queda fuera, a propósito: borrar `WinSxS` a mano, volúmenes de Docker, el SDK de Android por borrado manual y la desinstalación no nativa.

## Files

```
src-tauri/src/cleaner/guardrails.rs       validate_target_path, normalización, SandboxGuard
src-tauri/src/cleaner/executor.rs         plan, Papelera (IFileOperation), ejecución, medición real
src-tauri/src/cleaner/detectors.rs        candidatos y navegadores en ejecución
src-tauri/src/search/                     la búsqueda solo lee el índice; no borra (ver regla)
src-tauri/src/duplicates/                 duplicados: escaneo, regla de la última copia y hardlinks
src-tauri/src/empties/                    vacíos y enlaces rotos: escaneo del índice, política de exclusión, revalidación en disco, borrado solo del enlace (`unlink.rs`) y modo permanente uno a uno (`one_by_one.rs`)
src-tauri/src/commands/empties.rs         planes de elementos vacíos y paso al pipeline
src-tauri/src/downloads/                  Descargas antiguas: índice, revalidación en disco, versión de instaladores y navegadores abiertos
src-tauri/src/commands/downloads.rs       planes de Descargas y paso al pipeline
src-tauri/src/commands/duplicates.rs      planes de duplicados y paso al pipeline
src-tauri/src/dev_cleaner/executor.rs     plan y ejecución de Limpieza Dev
src-tauri/src/dev_cleaner/blacklist.rs    lista "nunca" y validación de reglas y comandos
src-tauri/src/dev_cleaner/process.rs      ejecución de CLIs con timeout y salida acotada
src-tauri/src/dev_cleaner/rules.json      catálogo de reglas
src-tauri/src/scheduled/rules.rs          qué reglas puede ejecutar una limpieza desatendida
src-tauri/src/scheduled/evaluate.rs       qué limpiaría un perfil (vista previa y ejecución)
src-tauri/src/scheduled/runner.rs         ejecución desatendida sobre el pipeline existente
src-tauri/src/scheduled/elevated.rs       tarea elevada: ubicación, plan y borrado por identificador
src-tauri/src/scheduled/profile.rs        perfiles, validación y promociones
src-tauri/src/gaming/cleaning.rs          reglas gaming, sus candidatos y su plan
src-tauri/src/community/                  catálogo comunitario por app (`cleaners/apps/*.json`), `paths.rs` (raíces permitidas) y winapp2
src-tauri/src/browsers/                   caché de navegadores por perfil (Chromium: `Cache`, `Code Cache`, `GPUCache`; Firefox: `cache2` en `%LOCALAPPDATA%`), lista cerrada
src-tauri/src/gaming/activity.rs          juego en curso como proceso bloqueante
src-tauri/src/apps/preinstalled.rs        apps preinstaladas: bloqueos y desinstalación por usuario
src-tauri/src/deletion/fast_delete.rs     staging y borrado paralelo
src-tauri/src/deletion/queue.rs           trabajos en segundo plano
src-tauri/src/deletion/stop_signal.rs     parada entre ítems al salir
src-tauri/src/background/quick_clean.rs   limpieza rápida de la bandeja
src-tauri/src/protection/mod.rs           rutas protegidas críticas y de usuario
src-tauri/src/storage/mod.rs              append_cleanup_log (JSONL)
src-tauri/src/commands/mod.rs             comandos que emiten y consumen planes
src-tauri/tests/sandbox_fixtures.rs       escaneo y limpieza en TempDir
src-tauri/tests/dev_cleaner_tests.rs      reglas, bloqueos y comandos simulados
src-tauri/tests/protection_and_system_tests.rs   rutas protegidas
src-tauri/tests/engine_and_sync_tests.rs  borrado rápido y protección
src-tauri/tests/duplicates_tests.rs       duplicados y hardlinks
src-tauri/tests/stop_signal_tests.rs      parada entre ítems (un proceso, una prueba)
```

## Rules

- La UI nunca manda rutas a ejecutar: manda el `plan_id`. El plan se retira del mapa al empezar, así que no se puede repetir.
- `validate_target_path` comprueba la forma léxica y la canónica, y termina en `is_protected_default`. Es la única puerta: ningún camino nuevo puede saltársela, tampoco los de segundo plano.
- La búsqueda global (`src-tauri/src/search/`) nunca borra ni protege por su cuenta: muestra también las rutas protegidas (`isProtected`) y entrega lo seleccionado a la vista previa de limpieza normal (`cmd_preview_cleanup`), donde `validate_target_path` las bloquea. Las marcas del árbol y el candado de cada fila (que sale del motor de protección en cada página) son solo para mostrar; la puerta sigue siendo `validate_target_path`.
- Duplicados: de cada grupo siempre queda una copia. `select::choose` lo exige al planear y `select::verify` lo repite al ejecutar, byte a byte, con la copia conservada abierta sin permitir escribirla ni borrarla hasta que acaba el pipeline. Un hash (o su caché) nunca autoriza un borrado. El plan vive en `DuplicatesState`; solo lo aprobado pasa por `pending_plans` a `cmd_execute_cleanup`.
- Vacíos y enlaces (`empties`): solo se listan carpetas más externas, archivos de 0 bytes y enlaces rotos; `disk::recheck` repite la comprobación en disco al planear y justo antes de borrar (carpeta sin ningún archivo, sin reparse ni placeholder; archivo de 0 bytes sin ADS ni hardlink). Destino no disponible (unidad ausente, extraíble, de red, `subst` o error distinto de «no existe») nunca es roto. Los symlinks y junctions rotos nunca pasan por el pipeline (`exists()` los sigue): `empties/unlink.rs` repite `disk::recheck` y `validate_target_path` sobre la ruta del enlace justo antes y borra solo el enlace (`symlink_metadata`; `RemoveDirectoryW` para junction o symlink de carpeta, `DeleteFileW` para symlink de archivo), siempre permanente, con confirmación explícita (`confirmed_permanent`, también en modo Papelera) y log JSONL. En modo permanente, `empties/one_by_one.rs` entrega al pipeline planes de un elemento, cada uno tras `disk::recheck`.
- Descargas (`downloads`): carpeta solo por `FOLDERID_Downloads` (`usable_root`: raíz de unidad, perfil, sistema o protegida = vista vacía con aviso); solo archivos directos, nunca carpetas ni lo extraído. `disk::recheck` repite al planear y al ejecutar: existe, archivo normal sin reparse ni placeholder, mismo tamaño y mtime que el índice, antigüedad por mtime, no protegido. Descarga incompleta: `.crdownload` es `seguro` solo con ningún navegador Chromium abierto; `.part`/`.partial` siempre `revisar`; con el navegador abierto o la lista de procesos vacía no se planea ni se ejecuta. «Ya instalado» (solo `.exe`, coincidencia estricta de `ProductName`) y «ya extraído» son etiquetas, nunca preseleccionan. El archivo nunca se ejecuta.
- Hardlink: `hardlink::replace` revalida todo y hace enlace temporal + renombrado; nunca borra antes. Solo NTFS, mismo volumen, fuera de sistema y programas, sin enlaces en la ruta ni flujos adicionales, y con el mismo propietario, DACL y `Zone.Identifier` que la copia conservada (`link_guard::same_guard`, al planear y en `replace`).
- Solo `duplicates::files::open` abre archivos del buscador: mira los atributos antes y nunca lee placeholders ni reparse points.
- La lista crítica está compilada. El archivo de usuario solo añade entradas; nunca anula una crítica.
- Si la Papelera falla, el elemento queda en disco y se informa como fallo. Jamás se pasa a borrado permanente.
- La Papelera se llena en 20 lotes como máximo, para que el avance sea real; cada lote conserva su respaldo elemento a elemento.
- No se siguen symlinks ni junctions en ningún nivel.
- Los comandos oficiales usan lista de argumentos y timeout; `--volumes`, `-v` y `volume` están prohibidos para Docker.

- Limpieza programada: toda regla pasa por `ScheduledCatalog::automatic_gate` (nivel, promoción, admin) y todo elemento por `recheck_path` o el pipeline antes de borrarse. `evaluate_profile` es la única fuente de la vista previa y de la ejecución. Detalle en `docs/SCHEDULED_CLEANUP.md`.
- `promovidaEn` solo lo escribe `promote_rule`; guardar un perfil conserva el valor almacenado. Nunca se promueve en lote.
- Una ejecución desatendida no mata procesos, no lanza `preCommands` y no sustituye una herramienta oficial ausente por un borrado.
- Los textos de `rules.json` y del catálogo son claves `[[rules.<id>.…]]` de `locales/`; ninguna decisión de borrado depende del texto traducido.
- Las reglas `scheduledRules` de `rules.json` no entran en el catálogo manual.
- Las `gamingRules` tampoco. Las `enabled` entran en `ScheduledCatalog`, `automatic_gate` exige además un build probado de esta familia de Windows (`tried_here`) y ningún perfil por defecto las incluye. En Gaming se cargan solo con `enabled`, fuente oficial legible y un build probado de la misma familia de Windows. Todas listan `[[gaming.running]]` (`GAME_RUNNING`) en `blockingProcesses` y nunca se preseleccionan.
- Gaming reutiliza `pending_dev_plans` y `cmd_dev_execute`; no tiene ejecutor propio. Un juego nunca es un candidato: solo se lista.
- `stop_signal::request()` es del proceso entero y no se deshace: se pide al salir. Los ejecutores lo miran entre ítems y dejan los restantes intactos.
- Toda ejecución dentro de la app se anuncia con `begin_cleaning`; si no, «Salir» no sabría que hay una en curso.
- Limpieza rápida: solo reglas seguras sin administrador ni promociones, y solo con una clave de un uso o la confirmación en la ventana.
- Navegadores (`src-tauri/src/browsers/`): una `DevRule` por perfil, nivel `seguro`, solo la lista cerrada de carpetas; los nombres de perfil de `Local State`/`profiles.ini` son datos no confiables (un segmento, canónica = escrita, sin enlaces). Navegador abierto = se omite al planear y de nuevo al ejecutar; nunca se cierra. Firefox sigue con `TODO: verificar`.
- Catálogo comunitario (`src-tauri/src/community/`, `docs/COMMUNITY_CLEANERS.md`): cada archivo se convierte en `DevRule` y usa el plan y `cmd_dev_execute` de Limpieza Dev. Rutas solo bajo `%LOCALAPPDATA%`/`%APPDATA%`/`%TEMP%` y estrictamente dentro de la carpeta de la app, sin enlaces (canónica = escrita). Se valida en CI (`scripts/validate-cleaners.mjs`), al cargar, al resolver y en `recheck_plan` antes de ejecutar. Nunca preseleccionado; winapp2 = solo carpetas enteras, nivel `revisar`.
- Apps preinstaladas: `remove_apps` repite los bloqueos en Rust. Solo usuario actual, nunca programado, sin paquetes aprovisionados.

## Control coverage

| ID | Status | Evidence | Notes |
|---|---|---|---|
| OPS-04.1 | met | `src-tauri/src/commands/mod.rs` | `pending_plans` y `pending_dev_plans` por UUID |
| OPS-04.2 | partial | `src-tauri/src/commands/mod.rs` | Un solo uso sí, pero los planes no caducan, y en Limpieza Dev `delete_dir_contents_only` vuelve a enumerar la carpeta al ejecutar |
| OPS-04.3 | partial | `src-tauri/src/cleaner/executor.rs` | `confirmed_permanent` se exige en modo permanente; vaciar Papelera y `cmd_dev_execute` no piden confirmación en Rust |
| OPS-04.4 | met | `src-tauri/src/cleaner/executor.rs` | `FOFX_RECYCLEONDELETE` y comprobación posterior de que el elemento ya no está |
| OPS-04.5 | met | `src-tauri/tests/protection_and_system_tests.rs` | `critical_entries_block_across_all_drives_and_cannot_be_removed_via_user_file` |
| OPS-04.6 | met | `src-tauri/tests/protection_and_system_tests.rs` | `matching_handles_83_short_names_junctions_globs_and_protected_descendants` |
| OPS-04.7 | met | `src-tauri/src/deletion/fast_delete.rs` | `is_reparse` se omite en cada nivel; apertura con `FILE_FLAG_OPEN_REPARSE_POINT` |
| OPS-04.8 | partial | `src-tauri/src/deletion/fast_delete.rs` | Se revalida justo antes, pero por ruta y no por handle: queda una ventana entre la comprobación y el rename |
| OPS-04.9 | partial | `src-tauri/src/protection/mod.rs` | Un archivo de protección de usuario ilegible se trata como vacío: las críticas siguen, las del usuario se pierden sin aviso |
| OPS-04.10 | met | `src-tauri/tests/protection_and_system_tests.rs` | `deletion_layers_block_protected_items_log_them_and_continue_rest` |
| OPS-04.11 | partial | `src-tauri/src/cleaner/detectors.rs` | Navegadores y procesos de desarrollo; no hay detección general de handles abiertos |
| OPS-04.12 | met | `src-tauri/tests/sandbox_fixtures.rs` | `cleaner_dry_run_sandbox_guard_and_jsonl_log` |
| OPS-04.13 | partial | `src-tauri/src/dev_cleaner/process.rs` | Argumentos en lista y timeout; los programas se resuelven por PATH y hay reintento con `cmd.exe /C` para shims |
| OPS-04.14 | met | `src-tauri/tests/sandbox_fixtures.rs` | `SandboxGuard` y `TempDir`; la prueba de Papelera real está marcada `ignore` |
| OPS-04.15 | met | `src-tauri/src/cleaner/executor.rs` | `measure_real_freed_space` y explicación de la diferencia |
| OPS-04.16 | gap | | Sin segunda confirmación ni límite para planes anormalmente grandes |

## Tests

`cargo test --manifest-path src-tauri/Cargo.toml` (nunca quitar `ignore` de `manual_real_recycle_bin_test` en CI).

## Common errors / traps

- `resume_pending_trash_drains` vacía al arrancar todo lo que haya en `.scancleaner-trash`, sin volver a validar. No uses esa carpeta para otra cosa ni dejes que nada ajeno acabe dentro.
- Añadir una regla a `rules.json` no basta: revisa `validate_dev_rule_and_command` y añade un caso a `src-tauri/tests/dev_cleaner_tests.rs`.
- El tamaño del plan no es el espacio liberado (hardlinks, sparse, compresión, VHDX de Docker).
- Para una fuente nueva de candidatos: plan, `validate_target_path`, log, medición y prueba en sandbox, en ese orden.

- Juego en curso: `StopGuard` pospone la limpieza desatendida (`RunOutcome::Pospuesta`, código 6) y `scheduled/retry.rs` registra `retry.<id>`. `GameAwareRunner` es otra cosa: bloquea las reglas gaming, también en «Ejecutar ahora». Un runner nuevo que evalúe reglas lo necesita.
- `Conditions` viaja en los argumentos de la tarea elevada: un campo nuevo no se escribe con su valor por defecto (`skip_serializing_if`), o todas las tareas elevadas existentes dejan de coincidir.

## Upstream candidates

- [x] `destructive-operations`: plan por identificador, Papelera sin degradación, staging en el mismo volumen y guardia de sandbox (promovido en 2.2.0)
- [ ] `destructive-operations`: un enlace roto se borra como enlace (`RemoveDirectoryW`/`DeleteFileW` tras `symlink_metadata`), nunca por la Papelera ni siguiéndolo (evidencia: `src-tauri/src/empties/unlink.rs`)
- [ ] `destructive-operations`: al reanudar un vaciado tras un fallo, comprobar que lo que hay en staging lo puso la propia app (evidencia: `src-tauri/src/deletion/fast_delete.rs`)

## Herramientas nativas de Windows (`native_tools`)

- Solo lee y abre herramientas (System32 por ruta absoluta); nunca borra shadow copies, puntos de restauración ni Windows.old.
- `compress.rs::validate` revalida en disco (protección completa, NTFS, sin reparse/cloud/EFS, no Windows/Program Files/ProgramData/raíz) en la vista previa y otra vez antes de `compact.exe`; después encola `OfficialCommand` para la carpeta.
- «Antes/después» de comprimir se miden con `GetCompressedFileSizeW` (`measure_real`, un error es `None`, nunca 0): el índice da 0 para archivos WOF (TODO: verificar), así que no se usa para eso.
