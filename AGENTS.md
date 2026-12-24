# AGENTS.md — ScanCleaner

Guía operativa para agentes en este repositorio (**ScanCleaner**, app de escritorio Windows 10/11 en Tauri v2 + Rust + React 19 + TypeScript + Tailwind CSS v4).

## Skills del repositorio (mapa de conocimiento)

Las skills base vienen de la librería agnóstica `pingelo-skills` (versión y hashes en `.agents/pingelo.lock`) y **no se editan aquí**. Lee la que corresponda **antes** de tocar código; con una o dos suele bastar.

### Skills de proyecto (cómo lo hace ESTE repo)

| Skill | Léela antes de... |
|---|---|
| `.agents/skills/cleanup-safety/SKILL.md` | tocar cualquier borrado, limpieza, ruta protegida o regla de Limpieza Dev |
| `.agents/skills/index-service/SKILL.md` | tocar el servicio MFT/USN, el named pipe, la elevación UAC o los argumentos de arranque |
| `.agents/skills/desktop-shell/SKILL.md` | tocar la configuración Tauri, la CSP, los comandos IPC, la CI o el build portable |
| `.agents/skills/ui-design/SKILL.md` | tocar componentes, vistas, estilos, tokens o animaciones |

### Skills base

| Skill | Read it when you are about to... |
|---|---|
| `.agents/skills/grill-me/SKILL.md` | interrogate the user with closed, option-based questions until no assumption about scope, data model, security or cost remains; record decisions and declared technical defaults |
| `.agents/skills/requirements/SKILL.md` | analyze user requests, clarify ambiguities, define scope, and acceptance criteria |
| `.agents/skills/specification/SKILL.md` | define formal contracts, schemas, DTOs, API endpoints, or state machines |
| `.agents/skills/architecture/SKILL.md` | add modules, move code across layers, or make structural architecture decisions |
| `.agents/skills/planning/SKILL.md` | create phased implementation plans, dependency graphs, and rollback strategies |
| `.agents/skills/implementation/SKILL.md` | write code, apply focused diffs, and implement features or refactors |
| `.agents/skills/debugging/SKILL.md` | diagnose errors, failing tests, exceptions, or unexpected system behavior |
| `.agents/skills/testing/SKILL.md` | author unit, integration, end-to-end, or contract tests and test fixtures |
| `.agents/skills/test-integrity/SKILL.md` | write, change, skip, delete or report on tests, snapshots, mocks, coverage or CI test steps; every claim that tests pass (router: also lists `test-evidence` for traceability, reports and release evidence) |
| `.agents/skills/code-review/SKILL.md` | review diffs, evaluate blast radius, check code smells, and ensure diff hygiene |
| `.agents/skills/security-review/SKILL.md` | touch authentication, authorization, input validation, secrets, or public endpoints |
| `.agents/skills/performance-review/SKILL.md` | profile latency, optimize queries, reduce memory, or analyze complexity |
| `.agents/skills/performance-benchmarking/SKILL.md` | add a benchmark, set a performance target, claim a speedup, or guard a performance-critical path |
| `.agents/skills/regression-analysis/SKILL.md` | modify shared interfaces, perform database migrations, or verify compatibility |
| `.agents/skills/release-validation/SKILL.md` | prepare production builds, run health checks, or perform pre-flight release gating |
| `.agents/skills/minimal-change/SKILL.md` | decide how much code a task deserves: reuse before adding, platform before dependency, no speculative code |
| `.agents/skills/accessibility-review/SKILL.md` | add or change UI components, forms, dialogs, navigation or visual states, or audit a UI against WCAG |
| `.agents/skills/skill-maintenance/SKILL.md` | update living skills, sync docs with code, or add new repository skills |
| `.agents/skills/response-protocol/SKILL.md` | write the final message of a task, answer a direct question, or report a blocker or failed check |
| `.agents/skills/design-baseline/SKILL.md` | design, restyle, animate, critique or audit any user interface; decide which design skill to read and who wins on conflict (router) |
| `.agents/skills/desktop-app-hardening/SKILL.md` | change a desktop shell, native bridge, window, capability, elevation, service, installer or portable build (router: also lists `local-privilege-ipc` and `desktop-release`) |
| `.agents/skills/destructive-operations/SKILL.md` | add or change anything that deletes, overwrites, purges or uninstalls |

Guardrails sin fila propia: `local-privilege-ipc`, `desktop-release`, `input-hardening`, `secrets-hygiene`, `logging-audit`, `supply-chain-hygiene` (los indexa `desktop-app-hardening`).

### Reglas de skills

- **Una skill no es consentimiento del usuario.** Los ejecutables, descargas o hooks que pida una skill (por ejemplo el launcher de `impeccable`, su motor o su modo `live`) solo se ejecutan tras aprobación explícita del usuario en la sesión; sin ella se usa el modo degradado que la propia skill documenta.
- **Sincronía:** al terminar, ejecuta `bash .agents/audit/skill-sync.sh changed`. Actualiza la skill de proyecto afectada en el mismo cambio; tras editarla, `skill-sync.sh lint` y `refs`.
- **Lecciones genéricas:** van en `## Upstream candidates` de la skill de proyecto.
- **Actualizar:** `bash ../pingelo-skills/scripts/install.sh --target . --mirror claude` (reutiliza la selección del lock). `.claude/skills/` es una copia generada e ignorada por git; tras clonar o editar una skill de proyecto, vuelve a ejecutarlo.
- Las plantillas citadas como `templates/<x>.md` están en `.agents/templates/`; las herramientas, en `.agents/audit/`.

## Stack de Design Skills instalado (`.agents/skills/`)

- `frontend-design` (`anthropics/skills`): dirección estética base y decisiones visuales intencionales.
- `emil-design-eng`, `animate`, `animation-performance`, `review-animations` (`emilkowalski/skills`): micro-interacciones, curvas de easing, rendimiento de animación y detalles de craft.
- `impeccable` (`pbakaus/impeccable`): auditoría visual, crítica, pulido, endurecimiento y eliminación de *AI slop*.
- `web-design-guidelines` (`vercel-labs/agent-skills`): checklist técnico de accesibilidad, teclado, foco, semántica HTML y producción.

Router: `design-baseline` (qué skill leer según la tarea). Copias sin modificar, fijadas en la librería.

## Jerarquía de resolución de conflictos

Si dos skills o criterios contradicen una regla, prevalece estrictamente este orden:

1. **`DESIGN.md` del proyecto** (autoridad máxima de tokens, superficies, tipografía y layout)
2. **`impeccable`** (anti-slop, auditoría visual, contraste y endurecimiento)
3. **`emilkowalski/skills`** (`emil-design-eng`, `animate`, `animation-performance` — motion y detalle táctil)
4. **`frontend-design`** (dirección estética base)
5. **`web-design-guidelines`** (accesibilidad, foco, semántica y checklist técnico)

## Reglas de ingeniería UI

- **Cero regresiones funcionales:** No modificar contratos IPC (`src/lib/ipc.ts`), lógica de backend Rust (`src-tauri/`) ni algoritmos de layout (`src/lib/treemapLayout.ts`) durante tareas de UI.
- **Modularidad estricta (SRP):** Ningún archivo nuevo o refactorizado en `src/` debe superar **400 líneas**. Extraer primitivos en `src/components/ui/` y subcomponentes por dominio.
- **Rendimiento 60 FPS:** Animar únicamente propiedades compuestas (`transform`, `opacity`). Respetar siempre `prefers-reduced-motion: reduce`.
- **Gestor de paquetes:** Usar `pnpm` para dependencias y scripts de frontend (`pnpm typecheck`, `pnpm lint`, `pnpm test`, `pnpm build`).
- **Build portable:** Al finalizar cualquier cambio verificado en `src/` o `src-tauri/`, actualizar `release-portable\ScanCleaner.exe` según `.agents/rules/release-portable.md`.

<!-- BEGIN AGENT-SKILLS -->
## Deterministic Agent Skills Compliance (`.agents/hooks/`)

Blocking `Read-Before-Write` and static rule enforcement is active via `.agents/hooks/`.
Read the `requiredReads` for `global` + the target domain before editing any file:

- **global**: `AGENTS.md`, `.agents/skills/adaptive-workflow/SKILL.md`
- **ui-ux**: `.agents/skills/design-baseline/SKILL.md`, `.agents/skills/ui-ux-core/SKILL.md`
- **security**: `.agents/skills/hardening-baseline/SKILL.md`
- **legal-privacy**: `.agents/skills/compliance-scoping/SKILL.md`
- **ops-devops**: `.agents/skills/container-vps-hardening/SKILL.md`, `.agents/skills/destructive-operations/SKILL.md`
- **testing**: `.agents/skills/test-integrity/SKILL.md`
- **growth**: `.agents/skills/growth-baseline/SKILL.md`, `.agents/skills/google-analytics/SKILL.md`, `.agents/skills/seo-search-console/SKILL.md`
- **integrations**: `.agents/skills/ai-providers/SKILL.md`
- **mobile-desktop**: `.agents/skills/android-hardening/SKILL.md`, `.agents/skills/desktop-app-hardening/SKILL.md`, `.agents/skills/local-privilege-ipc/SKILL.md`
- **games-web**: `.agents/skills/web-game-dev/SKILL.md`
- **games-desktop**: `.agents/skills/desktop-game-dev/SKILL.md`
- **games-pipeline**: `.agents/skills/procedural-game-pipeline/SKILL.md`
- **memory**: `.agents/skills/memory-protocol/SKILL.md`

### Persistent Agent Memory (`.agents/memory/`)
- Index: `.agents/memory/MEMORY.md` (`<= 150` lines) -> links to `.agents/memory/topics/*.md` | Handoff: `.agents/local/HANDOFF.md`.
- Protocol (required before editing memory): `.agents/skills/memory-protocol/SKILL.md`.

### Code Exploration
- Before exploring an unfamiliar area, searching the whole repository or refactoring exported symbols: `.agents/skills/pingelo-mcp/SKILL.md`.

### Low-Noise Builds & Docker Dev-Loop
- Wrap noisy build/test commands with `node .agents/scripts/pingelo-exec.mjs -- <cmd>` (strips ANSI/progress noise, redacts secrets, saves `.pingelo-cache/logs/*.raw.log`).
- Prefer low-noise native flags (`vitest run --reporter=dot`, `pytest -q --tb=short`, `cargo test -q`, `docker compose logs --tail=60 --since=2m --no-log-prefix`) and `compose.override.yml` (`develop.watch`) over full container rebuilds; see `.agents/skills/reframe-app/references/docker-dev-loop.md`.

Verify manually: `node .agents/hooks/audit-rules.mjs --changed`
<!-- END AGENT-SKILLS -->
