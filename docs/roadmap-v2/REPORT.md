# Informe final — Roadmap v2

Rama de integración: `roadmap/v2`, creada desde `master` (`3da398e`). No se ha hecho push ni merge a `master`: eso lo decide el usuario.

## Estado final de `roadmap/v2`

Ejecución completa sobre `011f79c`, con los mismos pasos que `.github/workflows/ci.yml`:

| Comprobación | Resultado |
|---|---|
| `pnpm lint` (Biome), `pnpm typecheck` | OK |
| `pnpm test` (Vitest) | 29 archivos, 167 tests, OK |
| `node scripts/check-translations.mjs`, `pnpm validate-cleaners` | OK |
| `cargo fmt --check` | OK |
| `cargo clippy --all-targets -D warnings` y clippy del servicio | OK |
| `cargo test` | 592 correctos, 0 fallos, 5 ignorados |
| `pnpm build`, `pnpm build:service`, `cargo check --release` | OK |

Antes de la primera fase se corrigieron, con permiso del usuario, un error de clippy (`23b4796`) y un test inestable del servicio (`11acfc3`).

## Fases

| Fase | Merge | Revisión (bloqueantes por ronda) | Decisiones del usuario |
|---|---|---|---|
| P1-02 Búsqueda y filtros | `87cf763` | 6 → 2 → 0 | Atributos oculto/sistema en el índice (`SNAPSHOT_VERSION` 2); `regex` directa; `PROTOCOL_VERSION` 4 con aviso de servicio antiguo; matcher de protección de la búsqueda aislado en `protection/ui.rs` |
| P1-01 Duplicados | `c5d331b` | 1 → 0 | — |
| P1-03 Historial | `edf2381` | 2 → 0 | `load_index` devuelve si cada árbol está al día |
| P1-04 Exportar y CLI | `8e6655e` | 1 → 0 | `clean --yes` rechaza perfiles apagados o en pausa; exportar la selección de duplicados |
| P1-07 Herramientas nativas | `0228b9c` | 3 → 1 → 0 | Antes/después de comprimir medido con `GetCompressedFileSizeW`, sin cambiar el escáner |
| P1-06 Catálogo comunitario | `cfff816` | 2 → 0 | — |
| P2-03 Navegadores | `252ce22` | 2 → 0 | La regla nueva cubre todos los perfiles; la limpieza antigua no se toca |
| P1-05 Integración Explorador | `4581aed` | 0 | Menú apagado por defecto en el portable |
| P2-01 Vacíos y enlaces rotos | `fbe3870` | 4 → 0 | Symlinks y junctions rotos solo se listaban; ya se borran (solo el enlace), ver «Correcciones posteriores» |
| P2-02 Descargas viejas | `42f281d` | 1 → 0 | Mantener el merge pese a un fallo puntual de un test de Gaming |
| P2-04 Vista previa | `de8bdf7` | 4 → 1 → 0 | — |

Las revisiones fueron independientes (`phase-reviewer`). Desde P1-01 fueron cortas y solo por lectura, a petición del usuario. Por eso pueden quedar fallos menores que ninguna revisión ejecutada habría pasado por alto.

## Incidencias del proceso

- **Historia local reescrita:** en P1-06 un implementador hizo `git commit --amend` de su propio commit local (`4ad2f2e` → `bef125f`) para retirar un script temporal. No había push y no se deshizo. En P2-02 otro usó `git stash` una vez, sin dejar nada pendiente.
- **Cambio no declarado:** en P1-06 un implementador quitó `cfg(gui)` del módulo `gaming` sin declararlo. Se restauró en la misma fase.
- **Cambio en lógica de protección:** en P1-02 se modificó lógica de protección existente; por decisión del usuario se devolvió a su texto original y se aisló.
- **Límites de uso:** cortaron tres veces el trabajo de un subagente; se retomó cada vez desde el estado guardado.

## `TODO: verificar` consolidados (55)

Comunes a casi todas las fases: probar en la app real y en Windows 11.

- **P1-02 (12):** Ctrl+F empaquetado; UI en claro/oscuro; CSP empaquetada; exportar con diálogo nativo; eliminar de extremo a extremo con ruta protegida; Windows 11; reescaneo real desde snapshot v1; reinstalación real sobre el servicio antiguo; atributos en MFT real; rendimiento con 1 M de archivos reales; coste real en el escaneo; tiempo real de la protección por página.
- **P1-01 (5):** app real (UI, Papelera, progreso); OneDrive real; dos volúmenes reales; ReFS/exFAT; prioridad baja en disco real.
- **P1-03 (4):** toma real del snapshot (apertura, bandeja, programada, pre-limpieza); vista Cambios, color por crecimiento y navegación; Windows 11; escritura simultánea app/headless.
- **P1-04 (4):** consola y redirección con el exe release; `clean --yes` con perfil real; exportación en la UI; Windows 10/11.
- **P1-07 (6):** WMI de shadow storage con admin; códigos de `CompactOS:query` o API WOF; `ms-settings:storagesense`; `SystemPropertiesProtection.exe`; rutas especiales y largas con `compact /S:`; tamaño asignado del índice con WOF.
- **P1-06 (7):** rutas de Spotify, Slack, Zoom y Teams (deshabilitados); limpieza real de Discord; licencia de winapp2.ini; vista en la app.
- **P2-03 (3):** Firefox (deshabilitado); vista y limpieza real con varios perfiles; programada real con el navegador abierto.
- **P1-05 (4):** menús en Windows 10/11; instalador y desinstalador reales; `%V` largo; `Drive` en el menú moderno.
- **P2-01 (5):** vista en la app real; carpetas redirigidas a OneDrive; `.lnk` UWP/PIDL; unidades `subst` y de red; Windows 11.
- **P2-02 (6):** Descargas reales; Descargas en otra unidad; incompletas con navegadores abiertos y cerrados; versión de instaladores variados; «ya instalado» en `.msi/.msix/.appx`; Descargas en OneDrive.
- **P2-04 (6):** miniatura y metadatos reales; placeholder cloud real; PDF real (primera página y miniatura de respaldo); imagen de 50 MB; flechas en el borde de listas virtualizadas; Windows 11.

## Hallazgos no bloqueantes pendientes

Están detallados por fase en el Registro de `PROGRESS.md`. Los más relevantes:

1. **Fuera del roadmap, código anterior:** `expand_env_vars` (`src-tauri/src/dev_cleaner/resolver.rs`) corrompe caracteres no ASCII. La protección lo usa con rutas que contienen `%`, así que una ruta protegida con `%` y acentos podría no reconocerse. Se detectó por lectura, sin reproducir, y se propuso como tarea aparte.
2. **Vacíos (P2-01):** en modo permanente se revalida el lote antes de entregarlo al pipeline; algo creado entre revalidar y borrar se perdería. Con la Papelera es recuperable.
3. **Duplicados (P1-01):** la copia enlazada por hardlink adopta los permisos, el propietario y el Zone.Identifier de la conservada.
4. **Compresión (P1-07):** en carpetas comprimidas con LZX el índice muestra menos tamaño del real.
5. **Ajustes (P1-02):** `cmd_save_app_settings` puede pisar `saved_searches`. El orden por ruta agrupa por carpeta y luego por nombre.
6. **Tests:** `src/lib/ipc.ts` tiene 401 líneas (límite 400). `GamingView.test.tsx` («saves the chosen days once») falló de forma intermitente y es ajeno a las fases. Dos tests de `service_pipe_tests.rs` son inestables solo con la CPU saturada.
7. **Navegadores (P2-03):** la limpieza programada descarta carpetas no ASCII sin avisar.

Estado tras la rama `fix/roadmap-v2-pendientes` (ver la sección siguiente): resueltos 1, 2, 3, 5 (`saved_searches`), 6 (`ipc.ts` y el test de Gaming) y 7. Siguen abiertos el 4, el orden por ruta del 5 y los dos tests de `service_pipe_tests.rs`.

## Correcciones posteriores (`fix/roadmap-v2-pendientes`)

| Punto | Commit | Qué cambió |
|---|---|---|
| `expand_env_vars` no ASCII | `2083b1c` | Copia fragmentos `&str`; test de `is_protected` con `C:\Users\José\Docs\50%.txt` (falla sin el arreglo). Navegadores y comunidad ya no omiten carpetas no ASCII (canónica = declarada se mantiene); el aviso queda solo para `%` en el nombre o raíz tras un enlace. |
| Borrar enlaces rotos (P2-01) | `30abf57` | Rama aditiva `empties/unlink.rs`: `disk::recheck`, `validate_target_path` sobre el enlace, `symlink_metadata`, `RemoveDirectoryW`/`DeleteFileW`, log JSONL. Desviación: los enlaces nunca van a la Papelera (el shell los leería a través del enlace); siempre permanentes, con confirmación explícita en la ventana y en Rust. |
| 3a Vacíos permanente | `71a22a3` | Planes de un elemento al pipeline (`empties/one_by_one.rs`), cada uno tras `disk::recheck`; el ejecutor no cambia. |
| 3b Hardlink | `3a5d4f8` | Rechazo si difieren propietario, DACL (SDDL) o `Zone.Identifier`; al planear (motivo en la vista previa) y en `replace`. |
| 3c Ajustes | `1dbe7dd` | `cmd_save_app_settings` conserva `saved_searches` del archivo, con el bloqueo de ajustes tomado. |
| 3d `ipc.ts` | `9162f0b`, `1820392` | 397 líneas; test que mantiene todo `src/` en 400 líneas o menos. |
| 3e Test de Gaming | `a92c983` | Causa: el `useEffect` de montaje que copiaba `days` al borrador quedaba pendiente y, con la CPU cargada, deshacía lo escrito. El borrador sigue a `days` durante el render. Con carga: antes 4 de 12 fallos; después 20 de 20 en verde. |
| PDF (P2-04) | `6756442` | Primera página a PNG con `Windows.Data.Pdf` desde los bytes del handle comprobado, límites de imagen, hilo COM con tiempo límite; si falla, miniatura y propiedades. Features `Data_Pdf` y `Storage_Streams` del `windows` 0.58 existente; `Cargo.lock` y CSP sin cambios. |

No hecho o sin verificar: navegación entre páginas del PDF; el test de symlinks de archivo y carpeta se salta en esta máquina (sin privilegio para crearlos; los de junction sí se ejecutan); nada probado aún en la app real ni en Windows 11.

## Métricas (`docs/PERFORMANCE.md`)

- **Búsqueda (P1-02):** índice sintético de 1,05 M nodos, i3-10100F, 8 hilos. Todas las consultas medidas quedan por debajo de 100 ms de mediana en las pasadas del implementador; la más justa es ordenar por ruta. La revisión midió 89–107 ms en esa consulta antes de la última optimización. Con 1 hilo, varias consultas superan los 100 ms.
- **Duplicados (P1-01):** 2 000 archivos de 4 MB (200 parejas). 21,6 s sin caché y 3,2 s con caché, con prioridad normal, en una sola medición.
- **Historial (P1-03):** 30 días de snapshots ocupan 216 KB (300 carpetas), 676 KB (1 000) o 1,9 MB (3 000). Capturar 2 M de nodos tarda 54 ms.

## Pasos manuales para el usuario

1. Revisar `roadmap/v2` y decidir si se integra en `master` y si se publica. No se ha hecho push.
2. **Reinstalar el servicio de indexación desde Ajustes.** El protocolo pasó a la versión 4; el servicio que está en marcha en este equipo es anterior. Hasta reinstalarlo, la app lo ignora y avisa.
3. Probar en Windows 10 y 11 reales los `TODO: verificar` anteriores, empezando por los borrados: duplicados con hardlink, vacíos, descargas, navegadores y catálogo comunitario.
4. Compilar y probar el instalador NSIS: el menú del Explorador se activa al instalar y se quita al desinstalar.
5. Verificar las rutas de los limpiadores deshabilitados (Spotify, Slack, Zoom, Teams, Firefox) en equipos que los tengan, y la licencia de winapp2.ini.
6. Activar la firma de código del ejecutable y del instalador antes de distribuir (no se hizo en este roadmap).
7. Decidir la corrección de `expand_env_vars` (hallazgo 1), recomendada antes de publicar.
