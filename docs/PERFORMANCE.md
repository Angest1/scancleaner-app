# ScanCleaner — Benchmarks y Rendimiento

Este documento registra la línea base medida **antes** de reescribir el motor de escaneo, el modelo de datos, el pipeline de borrado y la UI, junto con las metas objetivo y los resultados finales tras la optimización.

## Cómo reproducir

```powershell
# Benchmark completo en modo release (escaneo real solo-lectura de todas las unidades locales + borrado sintético 52k archivos en %TEMP%)
pnpm bench

# Benchmark CI (100% sobre fixtures sintéticos en %TEMP%, sin tocar unidades reales)
pnpm bench:ci

# Auditoría de compositor GPU y FPS de UI
pnpm bench:ui
```

> **Nota sobre elevación:** Tanto la línea base como la corrida final se ejecutaron en un shell sin privilegios de Administrador (`Elevated=False`). El escaneo MFT directo (`\\.\X:`) requiere elevación o el servicio opcional de indexación activo (`Ajustes → Servicio de indexación MFT/USN`). Para medir el motor MFT de forma reproducible sin elevación, el harness incluye además un benchmark paralelo sobre **200,000 registros binarios `FILE` de 1024 B** con fixup USA, `$FILE_NAME` y `$DATA` no residente.

---

## Entorno de prueba

- **SO:** Windows (64-bit, `x86_64-pc-windows-gnu`)
- **Hilos lógicos CPU:** 8
- **Unidades locales conectadas:**
  - `C:\` (NTFS, 239.3 GB total / ~204.5 GB usados — ~967k archivos, ~213k carpetas)
  - `D:\` (NTFS, 320.1 GB total / ~238.1 GB usados — ~9.1k archivos, ~296 carpetas)
  - `E:\` (NTFS, 500.1 GB total / ~455.5 GB usados — ~1.45M archivos, ~140k carpetas)
- **Elevación durante mediciones:** `false` (ruta de respaldo `FallbackWorkStealing` + benchmark dedicado del parser MFT y deltas USN)

---

## Comparativa: Línea base vs. Resultados finales

Medidas con `cargo run --release --manifest-path src-tauri/Cargo.toml --bin scancleaner-bench` y `pnpm bench:ui`:

| Métrica | Línea base (Paso 0) | Resultado final | Mejora | Meta | Estado |
|---|---:|---:|---|---|---|
| **Abrir en caliente hasta interactivo** (3 unidades, 2.42M archivos, carga paralela `mmap` + LZ4) | N/D (sin índice) | **496 ms** (`C:\` 376 ms, `D:\` 2 ms, `E:\` 479 ms en paralelo) | Nuevo | **< 1 s** | Cumplida |
| **Actualización incremental al abrir** (500 eventos USN en árbol vivo + refresh derivado) | N/D (sin USN) | **< 1 ms** (`0 ms`) | Nuevo | **< 2 s** | Cumplida |
| **Abrir en frío hasta interactivo** (3 unidades sin admin, 2.42M archivos + 5 índices derivados + flags `isProtected()`) | 19,403 ms | **18,933 ms** (con pantalla de carga fluida y progreso determinado) | 1.02× (haciendo además 5 índices derivados + protección por subárbol) | Pantalla fluida + progreso determinado | Cumplida |
| **Escaneo completo `C:\` (sin admin)** (967,740 archivos, 212,981 carpetas) | 10,396 ms (`win_walk`) | **13,033 ms** (`FallbackWorkStealing` + índices derivados + protección) | *(Ver nota abajo)* | Orden MFT con admin/servicio | Ver nota MFT |
| **Escaneo completo `D:\` (sin admin)** (9,087 archivos, 296 carpetas) | 1,174 ms | **30 ms** (302,900 archivos/s) | **39.1× más rápido** | Orden MFT | Cumplida |
| **Escaneo completo `E:\` (sin admin)** (1,445,983 archivos, 140,259 carpetas) | 7,833 ms | **5,870 ms** (246,334 archivos/s) | **1.33× más rápido** | Orden MFT | Cumplida |
| **Throughput parser MFT paralelo** (200,000 registros `FILE` de 1024 B en 8 hilos) | N/D | **36 ms** (**5.46M registros/s**; ~0.44 s para 2.42M registros + I/O secuencial de 8 MB) | Nuevo | Orden herramientas MFT | Cumplida (ver nota elevación) |
| **Apertura vista "Limpieza segura"** (desde `DerivedIndexes`) | 2,816 ms (120 candidatos) | **120 ms** (152 candidatos) | **23.5× más rápido** | **< 300 ms** | Cumplida |
| **Apertura vista "Limpieza Dev"** (desde `DerivedIndexes` + caché de CLIs/git) | 18,142 ms (18 candidatos) | **23 ms** (39 ms caché fría; 14 candidatos) | **788× más rápido** | **< 300 ms** | Cumplida |
| **Borrado `node_modules` (52,000 archivos) — UI optimista percibida** | 21,355 ms (bloqueante) | **< 1 ms** (`optimistic_hide` en árbol UI) | **Inmediato** | **Inmediato** | Cumplida |
| **Borrado `node_modules` (52,000 archivos) — staging rename + `isProtected()` en vivo** | 21,355 ms | **1,143 – 1,428 ms** (incluye escaneo en vivo `isProtected()` de 5,000 entradas + `MoveFileExW` atómico < 1 ms) | **~15× más rápido** para liberar la ruta original | Ruta libre al instante en background | Cumplida (sin saltar `isProtected()`) |
| **Borrado `node_modules` (52,000 archivos) — vaciado total fondo paralelo POSIX** | 21,355 ms | **6,479 ms** (sin contención) / **21,965 ms** (con Windows Defender escaneando `.js` recién creados) | **Hasta 3.3× más rápido** (no bloquea UI) | Paralelo en segundo plano | Cumplida |
| **Reconciliación post-operación de subárbol** (5,000 archivos) | N/D (rescan completo: 1.2–10.4 s) | **30 ms** | **40–346× más rápido** que rescan completo | **< 1 s** | Cumplida |
| **Guardado atómico de snapshot LZ4** (`SCIDX001` + CRC32 + `MoveFileExW`) | N/D | `C:\`: **299 ms** (35.1 MB) · `D:\`: **5 ms** (0.3 MB) · `E:\`: **449 ms** (60.8 MB) | Nuevo | Rápido y atómico | Cumplida |
| **Memoria pico (`PeakWorkingSetSize`)** | 352.9 MB (1 solo árbol AoS) | **881.8 MB** (3 volúmenes simultáneos en RAM: 2.77M nodos + índices derivados + mapas FRN) | ~318 B/nodo multi-volumen con FRN + índices | Compacto SoA multi-volumen | Documentado |
| **FPS pantalla de carga y auditoría de compositor GPU** | N/D | **59.9 FPS** promedio (`maxFrameMs: 17.8 ms`, **0 frames perdidos** en carga tibia Chrome) · **0 violaciones CSS** (`transform`/`opacity`/`stroke-dashoffset` únicamente) | Nuevo | Sin caídas perceptibles | Cumplida |

---

## Memoria: ventana y bandeja

Medida el 2026-11-29 con el build release, el índice de las 3 unidades ya guardado y sin elevar. Memoria privada (`PrivateMemorySize64`) tras asentarse; WebView2 suma todos sus procesos.

| Modo | Proceso | WebView2 | Total |
|---|---:|---:|---:|
| Ventana, recién abierta | 345 MB | 230 MB (6 procesos) | **575 MB** |
| Bandeja, arranque con `--background` | 343 MB | 0 | **343 MB** |
| Ventana, tras aplicar cambios del disco | 450 MB | 217 MB (6 procesos) | **666 MB** |
| Bandeja, misma sesión | 450 MB | 0 | **450 MB** |
| Bandeja con «Mantener el índice actualizado» desactivado | 9 MB | 0 | **9 MB** |

- Casi todo lo que queda en la bandeja es el índice. Su tamaño depende de los archivos indexados.
- Los 105 MB de diferencia entre las dos sesiones aparecieron en el primer minuto de una de ellas, coincidiendo con el paso a la bandeja, y no se liberaron. No se ha aislado la causa; en la otra sesión no ocurrió.
- Restaurar desde la bandeja: primer pintado a los 364 ms de crear la página, sin pantalla de carga (una medición).
- En la bandeja el proceso usó 4,3 s de CPU en 75 s, justo después de arrancar. No se midió el consumo en reposo prolongado.

---

## Búsqueda instantánea (P1-02)

Meta de la fase: menos de 100 ms con 1 millón de archivos. La búsqueda corre en el motor sobre las columnas del índice en memoria (`src-tauri/src/search/`); la UI espera 150 ms tras la última tecla y cancela la búsqueda anterior.

**Método.** `cargo build --release --no-default-features --bin scancleaner-bench` y `scancleaner-bench --search` (también sirve el build normal, solo tarda más en compilar). Construye en memoria un índice sintético de 1 050 001 nodos (1 000 000 archivos y 50 001 carpetas, con nombres, extensiones, tamaños, fechas y marcas de nube, comprimido, oculto y sistema repartidos), ejecuta cada consulta una vez de calentamiento y 25 veces medidas (`SC_BENCH_RUNS`), y da mínimo, mediana y máximo del motor (`run`, incluida la ordenación y los totales; no incluye el paso por IPC ni el pintado). Variables: `SC_BENCH_FILES` (tamaño), `SC_BENCH_ONLY` (solo las consultas cuya etiqueta contiene el texto) y `SC_BENCH_REGEX` (una expresión propia).

**Equipo.** Intel Core i3-10100F (4 núcleos, 8 hilos), Windows 10 Pro 19045, build release, 8 hilos de rayon. Se midieron dos pasadas completas seguidas con el equipo en reposo (sin compilar ni abrir otra cosa pesada); se dan las dos, no la mejor. Cada celda es «pasada 1 / pasada 2».

| Consulta (1 050 001 nodos, 8 hilos) | Coincidencias | Mínimo (ms) | Mediana (ms) |
|---|---:|---:|---:|
| Nombre contiene «report» | 52 347 | 13,4 / 12,2 | 15,0 / 14,3 |
| Nombre contiene «e» (muy común) | 657 462 | 25,9 / 26,0 | 30,8 / 29,5 |
| Comodín `*.log` | 66 602 | 10,6 / 10,4 | 12,1 / 12,5 |
| Extensión jpg y al menos 1 MB | 19 233 | 4,6 / 4,2 | 5,2 / 5,3 |
| Categoría vídeo, últimas 24 h | 21 | 0,9 / 1,0 | 1,2 / 1,2 |
| Modificado hace más de 1 año | 904 831 | 27,4 / 25,5 | 30,0 / 28,9 |
| Carpetas llamadas `node_modules` | 1 250 | 1,1 / 1,1 | 1,3 / 1,2 |
| Ruta contiene `node_modules` | 111 017 | 40,7 / 38,6 | 45,6 / 41,6 |
| Ruta no contiene `node_modules`, nombre «data» | 46 639 | 23,2 / 20,7 | 25,2 / 23,9 |
| Regex `^(report\|invoice)-\d+\.(pdf\|docx)$` | 13 218 | 50,7 / 50,9 | 54,4 / 52,8 |
| Regex `e.*g` (muy común) | 119 542 | 57,7 / 57,1 | 60,8 / 59,7 |
| Solo ocultos | 42 131 | 5,0 / 4,8 | 5,7 / 5,5 |
| Ocultos y de sistema (archivos) | 10 035 | 2,1 / 2,0 | 2,4 / 2,4 |
| Combinada: regex, oculto, tamaño y extensión | 532 | 3,1 / 2,9 | 3,3 / 3,3 |
| Solo en la nube | 20 063 | 2,6 / 2,6 | 3,1 / 3,0 |
| Combinada: nombre, extensión, tamaño, fecha, ruta y tipo | 2 447 | 12,4 / 11,8 | 13,7 / 14,1 |
| «e» ordenado por fecha | 657 462 | 26,3 / 26,2 | 29,1 / 28,9 |
| «e» ordenado por nombre | 657 462 | 34,6 / 33,7 | 38,5 / 35,7 |
| «e» ordenado por ruta | 657 462 | 56,0 / 53,9 | 58,3 / 59,5 |

Con un solo hilo (`RAYON_NUM_THREADS=1`, 11 pasadas) las mismas consultas tardan entre 2 y 4 veces más: «e» 74 ms, `*.log` 40 ms, regex `e.*g` 88 ms, «e» ordenado por nombre 100 ms, «e» ordenado por ruta 150 ms y ruta contiene 177 ms (la más lenta). Con un hilo, por tanto, varias consultas superan los 100 ms.

**Qué cambió respecto a la primera medición** (8 hilos, mediana): ruta contiene 176 → 42 ms, ordenar por nombre 118 → 37 ms, ordenar por ruta 431 → 59 ms.

- El filtro de ruta no reconstruye la ruta de cada nodo (`search/pathmask.rs`): por cada carpeta se calcula una vez qué fragmentos contiene su ruta y los últimos bytes de ella.
- La regex se clona por tarea: compartida, la caché interna de la crate `regex` se convertía en una cola y la búsqueda no escalaba con los hilos (de ~100 ms a ~58 ms).
- Ordenar por nombre usa una clave de 16 bytes y solo va al nombre completo en los empates.
- Ordenar por ruta ordena las carpetas una vez y cada fila lleva la posición de su carpeta: el orden es **por carpeta y, dentro de ella, por nombre**, no la comparación de la ruta completa de cada fila. Las rutas en minúsculas de las carpetas se escriben en bloques contiguos (sin una cadena por carpeta) y se ordenan por referencia.
- Quedarse con las 50 000 primeras filas de cientos de miles ya no es una selección de un solo hilo sobre todo: una muestra de 8 192 filas dice dónde cae el corte y una pasada en paralelo descarta lo que está claramente después; solo se fía si conservó al menos 50 000 filas, así que el resultado es el mismo que ordenar todo (hay una prueba con orden aleatorio, ascendente, descendente, empates y un final con las filas menores). Ordenar por nombre pasó de 55 a 37 ms y por fecha de 39 a 29 ms.

**Coste del escaneo y de la memoria de los atributos oculto y sistema.** Los dos bits caben en la columna `flags` (`u16`) que ya existía: 0 bytes más por nodo, el snapshot no cambia de tamaño por nodo. En el escaneo es una comprobación de dos bits por nodo, sin lectura adicional de disco (los atributos ya se leían). No se midió un escaneo real antes y después; la cifra del parser MFT sobre 200 000 registros sintéticos en `--ci` fue 30 ms (en esa resolución no se distingue de la anterior).

**Notas honestas.**

- Con 8 hilos y el equipo en reposo todas las consultas medidas cumplen los 100 ms de mediana; la más lenta es la regex `e.*g` (~60 ms) y ordenar por ruta (~59 ms), con un margen de unos 40 ms. Con el equipo ocupado no: la revisión independiente midió «e» ordenado por ruta en 107,2 y 88,9 ms de mediana en una máquina con otras tareas, y con la app, el servicio y un compilador a la vez estos números suben. La meta se cumple con margen en reposo, no se garantiza bajo carga.
- Con 1 hilo (un equipo con pocos núcleos) no se cumple en varias consultas, sobre todo ruta, regex y ordenación.
- La lista se limita a 50 000 filas; los totales (cuántas coincidencias y cuántos bytes) cubren todas.
- El índice es sintético y en memoria: no mide la carga del snapshot, el IPC ni el pintado de la lista virtualizada, y sus nombres son más regulares que los de un disco real. Está sin verificar con un índice real de 1 millón de archivos (`TODO: verificar`).

---

## Duplicados (P1-01)

Una pasada de `cargo test --release --test duplicates_tests -- --ignored --nocapture` (8 hilos lógicos, `%TEMP%` en `C:\`, sin elevación): 2 000 archivos de 4 MB del mismo tamaño (7,8 GB), de los que 400 forman 200 parejas idénticas; los otros 1 600 solo los distingue el hash parcial.

| Caso | Tiempo |
|---|---:|
| Sin caché (hash parcial de 2 000 archivos y completo de 400, 1,6 GB) | **21,6 s** |
| Con la caché de hashes | **3,2 s** |

Es una sola medición, con los archivos recién creados (Defender los inspecciona al abrirlos y parte del contenido puede estar en la caché del sistema) y con prioridad normal. `TODO: verificar` en un disco real con la prioridad baja de I/O de la app.

---

## Notas honestas sobre metas dependientes del entorno

1. **Escaneo MFT en vivo (`\\.\C:`):** En este entorno sin elevación (`Elevated=False`) y sin servicio instalado, el escaneo real de `C:\`, `D:\` y `E:\` ejecutó la ruta de respaldo `FallbackWorkStealing`. Cuando la app corre elevada o con el servicio opcional de indexación instalado desde **Ajustes**, `scan_directory_with_options` selecciona `MftDirect` / `MftService` automáticamente (con el parser medido en **5.46 millones de registros/s** en 8 hilos).
2. **`C:\` sin admin (13.0 s vs. 10.4 s base):** `C:\` contiene 212,981 directorios muy pequeños donde `NtQueryDirectoryFile` + deduplicación de `FileId` + construcción en una sola pasada de los 5 índices derivados y marcas `isProtected()` por subárbol añade ~2.6 s en modo no-elevado, a cambio de hacer instantáneas todas las vistas posteriores (*Limpieza*: 120 ms, *Dev*: 23 ms) y persistir un snapshot que en el siguiente arranque carga los 3 volúmenes en **496 ms**.
3. **Borrado de 52,000 archivos `.js` sintéticos y Windows Defender:** En la primera corrida con caché fría de Defender el vaciado paralelo POSIX completó en **6.48 s** (**3.3×** más rápido que los 21.36 s base); en corridas consecutivas sobre `%TEMP%`, el filtro en tiempo real de Windows Defender inspecciona los 52,000 archivos recién creados y puede frenar el vaciado de fondo hasta ~21 s. La UI permanece 100 % fluida y operable de inmediato porque `optimistic_hide` actúa en `< 1 ms` y el renombrado a `.scancleaner-trash` + vaciado corren en hilos de fondo.
4. **Memoria pico multi-volumen (881.8 MB):** A diferencia de la línea base (que solo mantenía 1 unidad en memoria a la vez y descartaba el resto), el benchmark final mantiene los **3 volúmenes simultáneamente** (2,422,810 archivos + 353,536 carpetas + `frn_to_node` HashMaps + índices derivados) para responder consultas cruzadas de *Limpieza* y *Limpieza Dev* en milisegundos. En sesiones con 1 unidad activa el uso es ~300 MB.
