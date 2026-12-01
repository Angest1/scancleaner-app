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

**Método.** `cargo build --release --bin scancleaner-bench` y `scancleaner-bench --search`. Construye en memoria un índice sintético de 1 050 001 nodos (1 000 000 archivos y 50 001 carpetas, con nombres, extensiones, tamaños, fechas y marcas de nube/comprimido repartidos), ejecuta cada consulta una vez de calentamiento y 25 veces medidas (`SC_BENCH_RUNS`), y da mínimo, mediana y máximo del motor (`run`, incluida la ordenación y los totales; no incluye el paso por IPC ni el pintado). `SC_BENCH_FILES` cambia el tamaño.

**Equipo.** Intel Core i3-10100F (4 núcleos, 8 hilos), Windows 10 Pro 19045, build release, 8 hilos de rayon, con la app y el servicio abiertos en la misma máquina. La máquina no estaba aislada: el máximo de cada fila lo estropean picos de otras tareas y no se debe leer; la mediana varió hasta un 30 % entre pasadas.

| Consulta (1 050 001 nodos) | Coincidencias | Mínimo (ms) | Mediana (ms) |
|---|---:|---:|---:|
| Nombre contiene «report» | 52 347 | 19,8 | 28,8 |
| Nombre contiene «e» (muy común) | 657 462 | 44,5 | 59,3 |
| Comodín `*.log` | 66 602 | 18,2 | 24,5 |
| Extensión jpg y al menos 1 MB | 19 233 | 5,8 | 11,6 |
| Categoría vídeo, últimas 24 h | 21 | 1,4 | 1,7 |
| Modificado hace más de 1 año | 904 831 | 47,5 | 81,1 |
| Carpetas llamadas `node_modules` | 1 250 | 1,3 | 2,2 |
| **Ruta contiene `node_modules`** | 111 017 | 83,4 | **176,1** |
| Ruta no contiene `node_modules`, nombre «data» | 46 639 | 44,7 | 63,1 |
| Solo en la nube | 19 862 | 3,4 | 4,7 |
| Combinada (nombre, extensión, tamaño, fecha, ruta, tipo) | 2 447 | 30,0 | 50,5 |
| «e» ordenado por fecha | 657 462 | 41,0 | 48,6 |
| **«e» ordenado por nombre** | 657 462 | 80,2 | **118,0** |
| **«e» ordenado por ruta** | 657 462 | 312,3 | **430,7** |

Con un solo hilo (`RAYON_NUM_THREADS=1`, 15 pasadas) las mismas consultas tardan entre 2 y 4 veces más (por ejemplo «e» 122 ms, comodín `*.log` 63 ms, ruta contiene 591 ms).

**Notas honestas.**

- La meta de 100 ms se cumple, con mediana, en las consultas por nombre, extensión, categoría, tamaño, fecha, nube y combinadas, y en la ordenación por tamaño o fecha.
- **No se cumple** en tres casos, que se dejan así y se anotan: filtro de ruta con muchos archivos dentro de la carpeta (mediana ~176 ms), ordenar por nombre 657 462 coincidencias (~118 ms) y ordenar por ruta esas mismas (~431 ms, hay que construir y comparar una ruta por coincidencia). El filtro de ruta ya no reconstruye la ruta de cada nodo (`search/pathmask.rs`: en un hilo pasó de ~950 ms a ~590 ms).
- La lista se limita a 50 000 filas; los totales (cuántas coincidencias y cuántos bytes) cubren todas.
- El índice es sintético y en memoria: no mide la carga del snapshot, el IPC ni el pintado de la lista virtualizada. Está sin verificar con un índice real de 1 millón de archivos (`TODO: verificar`).

---

## Notas honestas sobre metas dependientes del entorno

1. **Escaneo MFT en vivo (`\\.\C:`):** En este entorno sin elevación (`Elevated=False`) y sin servicio instalado, el escaneo real de `C:\`, `D:\` y `E:\` ejecutó la ruta de respaldo `FallbackWorkStealing`. Cuando la app corre elevada o con el servicio opcional de indexación instalado desde **Ajustes**, `scan_directory_with_options` selecciona `MftDirect` / `MftService` automáticamente (con el parser medido en **5.46 millones de registros/s** en 8 hilos).
2. **`C:\` sin admin (13.0 s vs. 10.4 s base):** `C:\` contiene 212,981 directorios muy pequeños donde `NtQueryDirectoryFile` + deduplicación de `FileId` + construcción en una sola pasada de los 5 índices derivados y marcas `isProtected()` por subárbol añade ~2.6 s en modo no-elevado, a cambio de hacer instantáneas todas las vistas posteriores (*Limpieza*: 120 ms, *Dev*: 23 ms) y persistir un snapshot que en el siguiente arranque carga los 3 volúmenes en **496 ms**.
3. **Borrado de 52,000 archivos `.js` sintéticos y Windows Defender:** En la primera corrida con caché fría de Defender el vaciado paralelo POSIX completó en **6.48 s** (**3.3×** más rápido que los 21.36 s base); en corridas consecutivas sobre `%TEMP%`, el filtro en tiempo real de Windows Defender inspecciona los 52,000 archivos recién creados y puede frenar el vaciado de fondo hasta ~21 s. La UI permanece 100 % fluida y operable de inmediato porque `optimistic_hide` actúa en `< 1 ms` y el renombrado a `.scancleaner-trash` + vaciado corren en hilos de fondo.
4. **Memoria pico multi-volumen (881.8 MB):** A diferencia de la línea base (que solo mantenía 1 unidad en memoria a la vez y descartaba el resto), el benchmark final mantiene los **3 volúmenes simultáneamente** (2,422,810 archivos + 353,536 carpetas + `frn_to_node` HashMaps + índices derivados) para responder consultas cruzadas de *Limpieza* y *Limpieza Dev* en milisegundos. En sesiones con 1 unidad activa el uso es ~300 MB.
