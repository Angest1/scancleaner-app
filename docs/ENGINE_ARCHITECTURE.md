# ScanCleaner — Arquitectura del Motor de Escaneo y Modelo de Datos

Este documento describe la arquitectura nativa en Rust (`src-tauri/src/scanner/`) que permite a ScanCleaner indexar millones de archivos en pocos segundos con bajo consumo de memoria y consultas instantáneas hacia la UI.

---

## 1. Motor de escaneo dual (`src-tauri/src/scanner/`)

ScanCleaner selecciona automáticamente la ruta más rápida disponible para cada volumen (`scan_directory_with_options` en `scanner/mod.rs`):

```mermaid
flowchart LR
  Root["Raíz de volumen (ej. C:\)"] --> IsNtfs{"¿NTFS y raíz?"}
  IsNtfs -- Sí --> Elev{"¿Elevado o Servicio MFT activo?"}
  Elev -- Admin --> MftDirect["MftDirect: lectura raw \\.\C:"]
  Elev -- Servicio --> MftSvc["MftService: Named Pipe read-only"]
  Elev -- No --> Fallback["FallbackWorkStealing"]
  IsNtfs -- No --> Fallback
  MftDirect --> SoA["ScanTree (SoA) + DerivedIndexes"]
  MftSvc --> SoA
  Fallback --> SoA
```

### Ruta rápida: NTFS MFT directa (`scanner/mft.rs`)
Cuando el proceso corre elevado o a través del servicio opcional de indexación:
1. Abre el volumen con `CreateFileW("\\\\.\\X:", FILE_READ_DATA | FILE_READ_ATTRIBUTES, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, ...)` y consulta `FSCTL_GET_NTFS_VOLUME_DATA` (tamaño de sector, cluster, tamaño de registro `FILE`, `MftStartLcn`, `MftValidDataLength`).
2. Lee la `$MFT` secuencialmente en bloques grandes de **8 MB** (`MFT_READ_CHUNK_BYTES`) y parsea los registros `FILE` en paralelo con **Rayon**.
3. En cada registro `FILE`:
   - Aplica y valida el fixup de la **Update Sequence Array (USA)** (descarta sectores corruptos/rasgados de forma segura).
   - Extrae timestamps y atributos de `$STANDARD_INFORMATION`.
   - Extrae nombre y `parent_frn` desde `$FILE_NAME`, prefiriendo siempre nombres **Win32 / Win32+DOS / POSIX** sobre nombres cortos **DOS 8.3** y preservando múltiples hardlinks por padre distinto.
   - Lee tamaño lógico y tamaño asignado exclusivamente desde **`$DATA`** (nunca desde `$FILE_NAME`, cuyos campos pueden quedar obsoletos).
   - Decodifica data runs (`mapping pairs`) para archivos no residentes, **comprimidos** y **sparse**, sumando únicamente clusters reales asignados (ignorando huecos sparse `lcn: None`).
   - Fusiona registros de extensión referenciados mediante **`$ATTRIBUTE_LIST`** en su FRN base antes de construir el árbol.
   - **Hardlinks:** se contabilizan una sola vez (los enlaces adicionales quedan marcados con `NodeFlags::HARDLINK_DUP` y `allocated = 0`).
   - **Alternate Data Streams (ADS):** excluidos por defecto del total; configurables vía `AppSettings.include_ads`.
   - **Placeholders de la nube:** detecta `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`, `FILE_ATTRIBUTE_RECALL_ON_OPEN` y `FILE_ATTRIBUTE_OFFLINE` sin abrir jamás el archivo ni disparar descargas; se marcan con `NodeKind::CloudPlaceholder` y `NodeFlags::CLOUD_ONLY` mostrando su tamaño local real.
   - **Reparse points:** detecta `IO_REPARSE_TAG_MOUNT_POINT` (junctions) e `IO_REPARSE_TAG_SYMLINK` desde `$REPARSE_POINT` y evita descender por ellos.

### Ruta de respaldo: enumeración paralela work-stealing (`scanner/fallback_walk.rs`)
Para volúmenes sin privilegios de administrador, o sistemas de archivos FAT32, exFAT, ReFS y recursos de red:
- Emplea un pool dedicado de Rayon con **work-stealing por directorio** (`rayon::scope`).
- Usa `NtQueryDirectoryFile` (`FileIdBothDirectoryInformation`, clase 37) con buffers grandes de **128 KB** y fallback automático a `FindFirstFileExW` con `FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`.
- **Cero llamadas `stat` / `GetFileAttributesEx` por archivo:** todos los tamaños, timestamps, atributos y `FileId` salen directamente del buffer de enumeración.
- Nunca sigue junctions ni symlinks; nunca abre contenido de archivos ni hidrata placeholders cloud.
- Emite progreso agregado con throttle a **~10 Hz** (`>= 100 ms`), nunca un evento por archivo.

---

## 2. Modelo de datos Structure-of-Arrays (`scanner/model.rs`)

En lugar de un objeto Rust/heap por archivo, `ScanTree` almacena vectores paralelos contiguos indexados por `NodeId = u32`:

| Columna | Tipo | Propósito |
|---|---|---|
| `parent`, `first_child`, `next_sibling` | `Vec<u32>` | Topología de árbol en lista enlazada compacta |
| `name_offset`, `name_len` | `Vec<u32>`, `Vec<u16>` | Slice UTF-8 dentro de `name_pool: Vec<u8>` (con interning FNV-1a para nombres `<= 32` bytes) |
| `logical_size`, `allocated_size` | `Vec<u64>` | Tamaño lógico y asignado en disco (propagado bottom-up para directorios) |
| `file_count` | `Vec<u32>` | Cantidad de archivos del subárbol |
| `last_write_ts` | `Vec<u32>` | Timestamp Unix compacto |
| `kind`, `type_cat`, `origin_cat` | `Vec<u8>` | Tipo de nodo y categorías |
| `flags` | `Vec<u16>` | Bitflags (`NodeFlags`: hardlink, sparse, compressed, cloud, protected, optimistic_hidden, tombstone, hidden, system) |
| `file_ref` + `frn_to_node` | `Vec<u64>` + `HashMap<u64, u32>` | Mapeo instantáneo FRN NTFS ↔ `NodeId` para deltas USN |

---

## 3. Índices derivados en una sola pasada y actualización incremental (`scanner/derived.rs`)

Durante la misma pasada bottom-up de finalización (`finalize_tree_and_derived`), sin pasadas extra sobre el disco, se construyen y mantienen:
- **Totales por categoría** (`type_totals`, `origin_totals`).
- **Top 400 archivos y carpetas más grandes** (`top_files`, `top_dirs`).
- **Índice de artefactos de desarrollo** (`dev_artifacts`): carpetas que hacen match con el catálogo de *Limpieza Dev* junto con el manifest detectado (`package.json`, `Cargo.toml`, `composer.json`, etc.).
- **Índice de cachés globales** (`global_caches`) y carpetas de staging pendientes (`pending_trash_nodes`).
- **Protección precalculada** (`NodeFlags::PROTECTED` y `PROTECTED_DESCENDANT`) propagada hacia arriba usando `ProtectionEngine::is_protected()`.

Al recibir deltas del USN o reconciliaciones de subárbol, `refresh_derived_for_subtree` actualiza solo la rama tocada y mantiene coherentes todos los índices derivados.

---

## 4. Comunicación escaneo ↔ UI y Treemap nativo

- El árbol completo **nunca** cruza IPC. La UI consulta bajo demanda:
  - `cmd_get_treemap_layout`: calcula el layout squarified en Rust (`scanner/treemap_layout.rs`), descarta rectángulos menores a `min_px` (3 px por defecto) y devuelve únicamente los rectángulos visibles para dibujar en `<canvas>` 2D.
  - `cmd_get_top_entries`: devuelve los Top N hijos/archivos del ámbito actual.
  - `cmd_search_volume`: búsqueda incremental sobre el `name_pool`.
  - `cmd_discover_cleanup_candidates` y `cmd_dev_scan`: leen directamente de `DerivedIndexes` (con caché persistida de CLIs dev y `git check-ignore --stdin` por repo), logrando aperturas instantáneas.

## 5. Búsqueda instantánea (`search/`, `commands/search.rs`)

La búsqueda global (`Ctrl+F`) se ejecuta en el motor, sobre las columnas de cada `ScanTree` en memoria; por IPC solo viaja una página de filas.

- **Consulta:** `SearchQuery` (nombre contiene o comodines `*`/`?`, extensiones o categorías, rango de tamaño en disco, fecha absoluta o relativa, rutas que deben o no contener un fragmento, nube, comprimido, archivo/carpeta, unidad y orden). Se compila una vez (`SearchQuery::compile`) y una consulta no válida devuelve un error traducible (`[[errors.search.*]]`).
- **Pasada:** trozos de 16 384 nodos en paralelo (rayon), con la bandera de cancelación revisada por trozo. Orden de los filtros: tipo, tamaño, fecha, categoría, nube/comprimido, nombre, extensión y, al final, ruta. Los nodos con `TOMBSTONE`, `OPTIMISTIC_HIDDEN` o `PENDING_TRASH` no aparecen.
- **Ruta sin reconstruirla (`pathmask.rs`):** la ruta de un nodo es la de su padre más un nombre. Por cada carpeta se calcula una vez qué fragmentos contiene su ruta y los últimos bytes de ella (un fragmento puede empezar en la ruta del padre y acabar en el nombre); cada archivo necesita una comparación corta. Solo con fragmentos ASCII; con otros, o si el árbol no es coherente, se reconstruye la ruta como antes.
- **Totales:** número de coincidencias, archivos, carpetas y bytes sobre todas ellas, sin contar dos veces lo que está dentro de una carpeta que también coincide. Las filas se limitan a 50 000 (`MAX_ROWS`) con selección parcial (`select_nth_unstable_by`) antes de ordenar.
- **Sesión (`SearchState`):** cada búsqueda lleva un identificador creciente; una nueva activa la bandera de cancelación de la anterior y solo la última guarda sus filas. `cmd_search_page` pide filas por rango y rechaza una búsqueda ya sustituida. La sesión guarda solo `Weak` de los volúmenes (si la app suelta un índice, p. ej. al suspenderlo en segundo plano, la búsqueda caduca con `[[errors.search.expired]]` y no mantiene dos árboles vivos tras un reescaneo) y, por cada fila, una identidad (`node_identity`: número del padre y nombre): el árbol reutiliza los números de lo que borra, así que una fila cuyo nodo ya no es el mismo sale como `gone` en vez de mostrar otro archivo. La exportación a CSV fija las filas **antes** de abrir el diálogo de carpeta y solo exporta filas de la propia búsqueda. Una búsqueda sustituida se detiene en cada paso del motor (escaneo, máscaras de ruta, totales y ordenación); vaciar el texto o cerrar la búsqueda lo hace lanzando una consulta vacía.
- **Lo que no hace:** no borra ni protege. Las rutas protegidas salen en los resultados (con su motivo, que sale del motor de protección al pedir cada página, así que proteger o liberar una ruta se ve en la página siguiente sin reescanear; una carpeta con elementos protegidos dentro sigue marcándose con `PROTECTED_DESCENDANT`) y lo seleccionado pasa a la vista previa de limpieza normal, donde `validate_target_path` las bloquea.
- **Datos que usa:** nombre, tamaño en disco (`allocated_size`), fecha de escritura (`last_write_ts`, 0 = desconocida), tipo, categoría, origen y las marcas de nube, comprimido, protegido, oculto y sistema. Oculto y sistema (`NodeFlags::HIDDEN` y `SYSTEM`, los atributos `0x2` y `0x4` de Windows) se leen en la MFT, en los dos recorridos de directorios, en el refresco de una ruta y en los registros USN (`BASIC_INFO_CHANGE` incluido); caben en la columna `flags` de 16 bits, así que no añaden memoria por nodo. Los snapshots son versión 2: uno anterior se descarta y el volumen se escanea de nuevo. El servicio de indexación envía el mismo formato; un servicio antiguo (protocolo 3, snapshot 1) escucha en otro pipe, la app no le habla, escanea por la ruta de respaldo y avisa en Ajustes y en las notas del escaneo de que hay que reinstalar el servicio (`docs/SERVICE_PROTOCOL.md`).
- **Orden por ruta:** agrupa por carpeta (las carpetas se ordenan una vez por su ruta, sin distinguir mayúsculas) y dentro de cada una por nombre; no compara la ruta completa de cada fila.
- **Expresiones regulares:** modo `regex` con la crate `regex` (sin retroceso, tiempo lineal; ignora mayúsculas; límite de tamaño compilado de 1 MiB; una expresión inválida o demasiado grande devuelve `[[errors.search.badRegex]]` o `[[errors.search.regexTooBig]]`). Cada tarea de la búsqueda clona su `Regex` para no esperar a las demás en su caché.
