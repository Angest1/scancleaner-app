# Progreso — Roadmap v2

Rama de integración: `roadmap/v2`

| Orden | Fase | Rama | Agente | Estado | Commit de merge | Notas / TODO: verificar |
|---|---|---|---|---|---|---|
| 1 | P1-02 Búsqueda y filtros | `phase/p1-02-busqueda` | phase-implementer | en curso (corrección, ronda 2) | | Usuario: oculto/sistema en el índice, `regex` directa y PROTOCOL_VERSION 4. Pendiente: `cmd_save_app_settings` puede pisar `saved_searches`; orden por ruta agrupa por carpeta |
| 2 | P1-01 Duplicados | `phase/p1-01-duplicados` | phase-implementer-opus | pendiente | | |
| 3 | P1-03 Historial | `phase/p1-03-historial` | phase-implementer | pendiente | | |
| 4 | P1-04 Exportar y CLI | `phase/p1-04-cli` | phase-implementer | pendiente | | |
| 5 | P1-07 Herramientas nativas | `phase/p1-07-herramientas-nativas` | phase-implementer | pendiente | | |
| 6 | P1-06 Catálogo comunitario | `phase/p1-06-catalogo-comunitario` | phase-implementer | pendiente | | |
| 7 | P2-03 Navegadores | `phase/p2-03-navegadores` | phase-implementer | pendiente | | |
| 8 | P1-05 Integración Explorador | `phase/p1-05-explorador` | phase-implementer-opus | pendiente | | |
| 9 | P2-01 Vacíos y enlaces rotos | `phase/p2-01-vacios-enlaces` | phase-implementer | pendiente | | |
| 10 | P2-02 Descargas viejas | `phase/p2-02-descargas` | phase-implementer | pendiente | | |
| 11 | P2-04 Vista previa | `phase/p2-04-vista-previa` | phase-implementer | pendiente | | |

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
