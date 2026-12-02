# Progreso — Roadmap v2

Rama de integración: `roadmap/v2`

| Orden | Fase | Rama | Agente | Estado | Commit de merge | Notas / TODO: verificar |
|---|---|---|---|---|---|---|
| 1 | P1-02 Búsqueda y filtros | `phase/p1-02-busqueda` | phase-implementer | completada | `87cf763` | 12 TODO: verificar (ver Registro) |
| 2 | P1-01 Duplicados | `phase/p1-01-duplicados` | phase-implementer-opus | completada | `c5d331b` | 5 TODO: verificar (ver Registro) |
| 3 | P1-03 Historial | `phase/p1-03-historial` | phase-implementer | completada | `edf2381` | 4 TODO: verificar (ver Registro) |
| 4 | P1-04 Exportar y CLI | `phase/p1-04-cli` | phase-implementer | completada | `8e6655e` | 4 TODO: verificar (ver Registro) |
| 5 | P1-07 Herramientas nativas | `phase/p1-07-herramientas-nativas` | phase-implementer | completada | `0228b9c` | 6 TODO: verificar (ver Registro) |
| 6 | P1-06 Catálogo comunitario | `phase/p1-06-catalogo-comunitario` | phase-implementer | completada | `cfff816` | 7 TODO: verificar (ver Registro) |
| 7 | P2-03 Navegadores | `phase/p2-03-navegadores` | phase-implementer | completada | `252ce22` | 3 TODO: verificar (ver Registro) |
| 8 | P1-05 Integración Explorador | `phase/p1-05-explorador` | phase-implementer-opus | completada | `4581aed` | 4 TODO: verificar (ver Registro) |
| 9 | P2-01 Vacíos y enlaces rotos | `phase/p2-01-vacios-enlaces` | phase-implementer | completada | `fbe3870` | 5 TODO: verificar (ver Registro); enlaces rotos solo listados por decisión del usuario |
| 10 | P2-02 Descargas viejas | `phase/p2-02-descargas` | phase-implementer | completada | `42f281d` | 6 TODO: verificar (ver Registro) |
| 11 | P2-04 Vista previa | `phase/p2-04-vista-previa` | phase-implementer | completada | `de8bdf7` | 6 TODO: verificar (ver Registro) |

Estados: `pendiente` · `en curso` · `en revisión` · `bloqueada (pregunta al usuario)` · `completada`

## Registro
<!-- El orquestador agrega aquí una entrada por fase: fecha, resultado de build/tests, hallazgos del revisor y resueltos, métricas. -->

### 2026-11-30 — Línea base (`3da398e`)
- Pasan: lint (Biome), typecheck, Vitest (79/79), `check-translations`, `cargo fmt`, clippy del servicio, build del frontend, build del servicio y `cargo check --release`.
- **Falla** `cargo clippy --all-targets -- -D warnings`: `type_complexity` en `src-tauri/src/commands/mod.rs:415`.
- **Inestable** `cargo test`: `silent_clients_neither_block_others_nor_hold_their_slot` (`src-tauri/tests/service_pipe_tests.rs:150`, límite de 400 ms) falló en la ejecución completa inicial; después pasó 3 veces con su archivo, 3 veces aislado y en una repetición completa con `--no-fail-fast` (todas las suites en verde).

### 2026-11-30 — Línea base corregida (`11acfc3`)
- Autorizado por el usuario: alias de tipo para clippy (`23b4796`) y test de clientes mudos robusto ante carga (`11acfc3`; causa probable: arranque lento de hilos con la CPU saturada, deducida por reproducción).
- Las 11 comprobaciones pasan: Vitest 79/79; `cargo test` 263 correctos, 0 fallos, 4 ignorados.
- Decisión del usuario: `soon()` se queda en 4 s en `service_pipe_tests.rs`. Ampliarlo a 10 s dejaba de detectar fallos inyectados. Inestable conocido solo con CPU saturada (1 de 9 con 8 procesos de carga): `authorized_client_is_served_repeatedly` y `oversized_truncated_and_unknown_frames_are_rejected`; si falla, repetir y anotar.

### 2026-12-01 — P1-02 Búsqueda y filtros: completada (merge `87cf763`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 137; `cargo test` 333 correctos, 0 fallos, 4 ignorados). Tras el merge: build, Vitest y `cargo test` en verde.
- Decisiones del usuario: atributos oculto/sistema en el índice (`SNAPSHOT_VERSION` 2), `regex` directa, `PROTOCOL_VERSION` 4 con aviso de servicio antiguo, matcher de protección de la búsqueda aislado en `protection/ui.rs`.
- Revisión: 6 bloqueantes en la primera, 2 en la segunda, 0 en la última.
- Métricas (índice sintético de 1,05 M nodos, i3-10100F, 8 hilos): `docs/PERFORMANCE.md`. La revisión midió 89–107 ms para «e» ordenado por ruta antes de la última optimización; con 1 hilo varias consultas superan 100 ms.
- TODO: verificar (12): Ctrl+F empaquetado; UI en claro/oscuro; CSP empaquetada; exportar con diálogo nativo; eliminar de extremo a extremo con ruta protegida; Windows 11; reescaneo real desde snapshot v1; reinstalación real sobre el servicio antiguo; atributos en MFT real; rendimiento con 1 M real; coste real en el escaneo; tiempo real de la protección por página (10 000 filas solo < 5 s por test).
- No bloqueantes pendientes: `cmd_save_app_settings` puede pisar `saved_searches`; el orden por ruta agrupa por carpeta y luego nombre; aviso de servicio antiguo oculto en el banner general si hay otra observación; pipes v1/v2 no avisan; comentarios mal situados en `service/pipe.rs` y `ipc.ts:243`; `positions_of_paths` reconstruye rutas con locks de lectura; identidad de abuelo reciclado sin test; acciones deshabilitadas si expira sin refresco (falla seguro); test de cancelación dependiente de tiempos; sin USN no se ven cambios posteriores de atributos.

### 2026-12-01 — Cambio de ritmo pedido por el usuario
- Tope de 1 hora por fase; si no cabe, parar y preguntar. Revisión corta (solo bloqueantes, por lectura) en todas las fases, confirmado por el usuario. Sin optimizaciones, benchmarks ni inyección de fallos que la fase no exija.

### 2026-12-01 — P1-01 Duplicados: completada (merge `c5d331b`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 141; `cargo test` 359 correctos, 0 fallos, 5 ignorados). Tras el merge: build, Vitest y `cargo test` en verde.
- Revisión corta: 1 bloqueante (TOCTOU al reemplazar por hardlink), corregido en `13935c4` y confirmado.
- Decisión técnica: caché de hashes en archivo propio (`duplicate-hashes.bin`), no dentro del snapshot.
- Métrica: 2 000 archivos de 4 MB (200 parejas), 21,6 s sin caché y 3,2 s con caché, con prioridad normal.
- TODO: verificar (5): app real (UI, Papelera, progreso); OneDrive real; dos volúmenes reales; ReFS/exFAT; prioridad baja en disco real.
- No bloqueantes pendientes: antes del hash parcial solo hay chequeo léxico de protección; ventana entre verificar y el pipeline; la copia enlazada adopta ACL, propietario y Zone.Identifier de la conservada; un cierre abrupto puede dejar `.scancleaner-link-*.tmp`; caché sin purga a 1 M de entradas; test entre volúmenes simulado y solo sobre `plan`; microventanas residuales en el rename y al retirar el temporal.

### 2026-12-01 — P1-03 Historial: completada (merge `edf2381`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 141; `cargo test` 392 correctos, 0 fallos, 5 ignorados). Tras el merge: build, Vitest y `cargo test` en verde.
- Revisión corta: 2 bloqueantes (diario sobre índice viejo; pérdida del historial ante fallo de lectura), corregidos en `dfec3fc` y confirmados.
- Decisión del usuario: `load_index` devuelve también si cada árbol está al día (`48bc906`).
- Espacio de 30 días (sintético, 30 diarios + 5 pre-limpieza): 216 KB con 300 carpetas, 676 KB con 1 000, 1,9 MB con 3 000.
- TODO: verificar (4): toma real (apertura, bandeja, programada, pre-limpieza); vista Cambios, color por crecimiento y navegación; Windows 11; escritura simultánea app/headless.
- No bloqueantes pendientes: la programada elevada no toma pre-limpieza; con índice descargado en bandeja puede faltar el diario; `used()` mezcla real e indexado si solo un snapshot tiene totales; carpeta eliminada abre el ancestro sin avisar; cambiar umbral/profundidad da altas/bajas falsas; copia `.damaged` repetida cada 10 min; pre-limpieza sobre índice viejo se fecha hoy; unidad reconectada sin USN queda sin diario; sin tests de frontend.
- Resultado parcial de los tests nuevos: no se comprobó que fallen sin el arreglo.

### 2026-12-01 — P1-04 Exportar y CLI: completada (merge `8e6655e`)
- CI en la rama: las 11 comprobaciones pasan. Tras el merge: build, Vitest y `cargo test` en verde (418 correctos, 0 fallos, 5 ignorados).
- Decisiones del usuario: `clean --yes` rechaza perfiles apagados, en pausa o con la limpieza programada desactivada; se añade exportar la selección de duplicados.
- Revisión corta: 1 bloqueante (duplicados exportados sin grupo), corregido en `610e12c` y confirmado.
- TODO: verificar (4): consola y redirección con el exe release; `clean --yes` con perfil real; exportación en la UI; Windows 10/11.
- No bloqueantes pendientes: `accessDenied` con índice puede devolver 2 de forma engañosa y hacer fallar `exit_codes_0_1_and_3` si se ejecuta elevado o con servicio; salida 2 sin test de extremo a extremo; el test de `clean` sin `--yes` comprueba que no se invoca la ejecución, pero el perfil de prueba apunta a una unidad inexistente; tamaño asignado de duplicados sale del índice y puede estar desfasado; selección de duplicados sin test; la exportación de búsqueda pierde la columna `protected`.

### 2026-12-01 — P1-07 Herramientas nativas: completada (merge `0228b9c`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 148). Tras el merge: build, Vitest y `cargo test` en verde (438 correctos, 0 fallos, 5 ignorados).
- Revisión corta: 3 bloqueantes en la primera, 1 en la segunda, 0 en la última.
- Decisión del usuario: «antes/después» de comprimir se mide con `GetCompressedFileSizeW`; el escáner no cambia, así que el resto de la app puede mostrar menos tamaño del real (0 en la prueba) en carpetas comprimidas con LZX.
- TODO: verificar (6): WMI de shadow storage con admin; códigos de `CompactOS:query` o API WOF; `ms-settings:storagesense` en 10/11; `SystemPropertiesProtection.exe` con `open`; rutas especiales y largas con `compact /S:`; tamaño asignado del índice con WOF.
- No bloqueantes pendientes: resultado invisible si el trabajo termina dentro de 155 ms tras Escape; archivos omitidos por `/I` no se detectan; hardlinks contados por nombre; cancelar no actúa durante validación/medición; si falla la asignación al Job Object no hay kill-on-close; sin filtro «poco usadas» (el índice no guarda último acceso); cambios tras validar no se vigilan.

### 2026-12-01 — P1-06 Catálogo comunitario: completada (merge `cfff816`)
- CI en la rama: las 11 comprobaciones y `validate-cleaners` pasan (Vitest 148). Tras el merge: build, Vitest y `cargo test` en verde (462 correctos, 0 fallos, 5 ignorados).
- Activo: `discord-cache`. Deshabilitados: Spotify, Slack, Zoom, Teams (apps no instaladas aquí; rutas de Slack y Zoom no vistas).
- Revisión corta: 2 bloqueantes (alias 8.3/carpeta enlazada; winapp2 sin `RECURSE`), corregidos y confirmados. Además se restauró `cfg(gui)` de `gaming` en `lib.rs`, quitado por el implementador sin declararlo.
- Incidencia: el implementador hizo `git commit --amend` de su propio commit local (`4ad2f2e` → `bef125f`) para retirar un script temporal. Sin push; no se deshace para no reescribir otra vez.
- TODO: verificar (7): rutas de Spotify, Slack, Zoom y Teams (4); limpieza real de Discord; licencia de winapp2.ini; vista probada en la app.
- No bloqueantes pendientes: `carpetasApp` sin vínculo con id o detección; ids `regla:índice` pueden desplazarse; ventana mínima entre `recheck_plan` y ejecución (preexistente); interruptor de Papelera visible sin efecto; `PROMOTABLE` duplicado en Rust y script, sin CODEOWNERS; el test de junction de carpeta de app pasa también sin el arreglo; `src/lib/ipc.ts` en 401 líneas (desde P1-02).

### 2026-12-01 — P2-03 Navegadores: completada (merge `252ce22`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 148). Tras el merge: build, Vitest y `cargo test` en verde (479 correctos, 0 fallos, 5 ignorados).
- Decisión del usuario: la regla nueva cubre todos los perfiles en su vista; la limpieza antigua de navegadores no se toca (Default aparece en ambas).
- Rutas verificadas por existencia: Chrome, Edge y Brave (Default). Firefox deshabilitado (no instalado aquí).
- Revisión corta: 2 bloqueantes (reglas programadas que desaparecen; rutas con usuario no ASCII), corregidos en `339015a` y confirmados. El mismo arreglo se aplicó al catálogo comunitario (P1-06).
- TODO: verificar (3): Firefox; vista y limpieza real con varios perfiles; limpieza programada real con el navegador abierto.
- No bloqueantes pendientes: la programada descarta carpetas no ASCII sin avisar; si falla la lista de procesos, el motor existente la toma como «cerrado» (previo); procesos leídos una vez por plan en la ejecución manual (previo); no se comprobó que cada test nuevo falle sin su arreglo.
- Hallazgo fuera de alcance (código anterior, por lectura, sin reproducir): `expand_env_vars` corrompe caracteres no ASCII y la protección lo usa con rutas que contienen `%`; propuesto al usuario como tarea aparte.

### 2026-12-01 — P1-05 Integración con el Explorador: completada (merge `4581aed`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 151). Tras el merge: build, Vitest y `cargo test` en verde (494 correctos, 0 fallos, 5 ignorados).
- Decisión del usuario: menú apagado por defecto en el portable; el instalador NSIS lo activa.
- Menú moderno de Windows 11: solo documentado (`docs/EXPLORER_MENU.md`, de memoria, sin consultar Microsoft Learn); inviable con el empaquetado actual (sin identidad de paquete).
- Revisión corta: 0 bloqueantes.
- TODO: verificar (4): menús en Windows 10/11; instalador y desinstalador reales; `%V` largo; `Drive` en el menú moderno.
- No bloqueantes pendientes: petición a una unidad sin índice puede repetir el escaneo o resolverse sobre un árbol parcial; segundo clic durante el arranque pierde la carpeta; unidad de red mapeada pasa la validación; con la app elevada solo se enfoca; `install_verb` con `settings.json` ilegible escribe valores por defecto; arrancar otra copia se apropia de las entradas; `std::env::args()` entra en pánico con UTF-16 inválido (previo).

### 2026-12-01 — P2-01 Vacíos y enlaces rotos: completada (merge `fbe3870`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 154). Tras el merge: build, Vitest y `cargo test` en verde (523 correctos, 0 fallos, 5 ignorados).
- Decisión del usuario: symlinks y junctions rotos solo se listan; el pipeline actual no puede borrarlos (desviación aceptada frente a «se elimina por el pipeline existente»).
- Actualización (rama `fix/roadmap-v2-pendientes`): los symlinks y junctions rotos ya se borran. Rama aditiva del pipeline de Vacíos (`empties/unlink.rs`): tras `disk::recheck`, `validate_target_path` sobre la ruta del enlace, `symlink_metadata` y `RemoveDirectoryW` (junction o symlink de carpeta) o `DeleteFileW` (symlink de archivo), sin seguirlo nunca, con log JSONL. Siempre permanente (no pasan por la Papelera) y con confirmación explícita en la ventana y en Rust.
- Revisión corta: 4 bloqueantes, corregidos en `d25e5b9` y confirmados por lectura.
- TODO: verificar (5): vista en la app real; carpetas redirigidas a OneDrive; `.lnk` con UWP o PIDL; unidades `subst` y de red; Windows 11.
- No bloqueantes pendientes: en modo permanente se revalida el lote antes de entregarlo al pipeline, así que algo creado entre revalidar y borrar se perdería (con la Papelera es recuperable; cerrarlo exige tocar el ejecutor); marcadores en localStorage y no en la configuración; destinos tras carpetas reparse quedan «no disponible»; no se comprobó que los tests fallen sin el arreglo.

### 2026-12-01 — P2-02 Descargas: completada (merge `42f281d`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 158). Tras el merge: build y `cargo test` en verde (565 correctos, 0 fallos, 5 ignorados). Vitest falló 1 vez en `GamingView.test.tsx` («saves the chosen days once, when the field is left»), ajeno a todas las fases, y pasó 4 de 4 al repetir; causa no confirmada. Decisión del usuario: mantener el merge y anotarlo como test inestable anterior.
- Revisión corta: 1 bloqueante (navegadores no listados), corregido en `29d9604` y confirmado. El orquestador cambió un NUL literal por `\0` en un test (`8be6e84`).
- Incidencia: el implementador usó `git stash` una vez; no quedó nada pendiente.
- TODO: verificar (6): vista con Descargas reales en 10/11; Descargas en otra unidad física; incompletas reales con navegadores abiertos y cerrados; información de versión de instaladores variados; «ya instalado» en `.msi/.msix/.appx`; Descargas en OneDrive.
- No bloqueantes pendientes: `free_to_open` en el escaneo sin `OPEN_NO_RECALL` con índice atrasado; navegador no listado con descarga interrumpida; «ya instalado» exige la misma versión principal (7-Zip 24 frente a 23 no se marca); antigüedad en localStorage.

### 2026-12-01 — P2-04 Vista previa: completada (merge `de8bdf7`)
- CI en la rama: las 11 comprobaciones pasan (Vitest 167). Tras el merge: build, Vitest y `cargo test` en verde (592 correctos, 0 fallos, 5 ignorados).
- Sin cambios de CSP, capacidades ni dependencias. PDF: miniatura de Windows y propiedades, sin render. Funciona en búsqueda, tabla del Explorador, duplicados, descargas y vacíos.
- Revisión corta: 4 bloqueantes en la primera (sesión de cancelación, buscador, lista de «abrir», test de cloud vacío), 1 en la segunda (mayúsculas), 0 en la última.
- TODO: verificar (6): miniatura y metadatos reales; placeholder cloud real; PDF con miniatura; imagen de 50 MB en base64; flechas en el borde de listas virtualizadas; Windows 11.
- No bloqueantes pendientes: `ShellExecuteW` sin `SEE_MASK_NOASYNC`; miniatura por ruta tras soltar el handle; el manejador lo elige la extensión; mantener Espacio puede enfocar «Cerrar»; dos ventanas no previstas (solo existe `main`).
