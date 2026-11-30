# Roadmap v2 — Ejecución orquestada

Paquete de fases para ejecutar con Claude Code: **Opus 5.5 como orquestador** y subagentes por fase, cada fase en su propia rama creada desde la rama de integración del orquestador.

## Contenido

| Ruta | Para qué |
|---|---|
| `ORCHESTRATOR.md` | Instrucciones para la sesión principal (Opus 5.5). Es lo que se pega al iniciar. |
| `PROGRESS.md` | Estado de cada fase. El orquestador lo mantiene y commitea. |
| `phases/*.md` | Una especificación por fase (11 fases). |
| `agents/*.md` | Definiciones de subagentes para copiar a `.claude/agents/`. |

## Cómo usarlo

1. Descomprime en `docs/` (queda `docs/roadmap-v2/`).
2. Copia los subagentes: `cp docs/roadmap-v2/agents/*.md .claude/agents/` (crea la carpeta si no existe). El orquestador también lo hace si faltan.
3. Abre Claude Code en la raíz del repo con el modelo **Opus 5.5** (effort medium).
4. Escribe: `Lee docs/roadmap-v2/ORCHESTRATOR.md y ejecútalo.`

## Decisión de modelos

Precios oficiales por millón de tokens (platform.claude.com/docs/en/about-claude/pricing): Opus 5.5 $4 entrada / $20 salida; Sonnet 5.5 $2 / $10.

Por tarea, las mediciones publicadas indican que **Sonnet 5.5 en high NO es más caro que Opus 5.5 en medium**; es algo más barato, pero Opus medium rinde más:

- Artificial Analysis (vía beri.net): Sonnet high 47 pts a $1,08/tarea vs Opus medium 51 pts a $1,34/tarea.
- Subconjunto SWE-bench Pro (guía de costos de Anthropic, vía devtoollab.com): Sonnet high 87,6 % a ~$0,11 vs Opus medium 92,8 % a $0,21.
- Digital Applied: en los defaults de la API (Sonnet high, Opus medium) Opus puntúa más en todos los benchmarks y cuesta entre 11 % y 90 % más por tarea.
- Donde Sonnet sí sale más caro es en effort max (Artificial Analysis: $7,60 vs $5,98 de Opus en max).

Por eso la configuración es híbrida:

| Rol | Modelo | Effort | Motivo |
|---|---|---|---|
| Orquestador (sesión principal) | Opus 5.5 | medium | Coordinación, decisiones y merges. |
| `phase-implementer` | Sonnet 5.5 | high | Fases acotadas y verificables: mejor costo por tarea. |
| `phase-implementer-opus` | Opus 5.5 | medium | Fases de mayor riesgo (borrado/hardlinks, COM del Explorador). |
| `phase-reviewer` | Opus 5.5 | medium | Revisión independiente, solo lectura. |

Para usar solo Opus en todo, cambia `model: sonnet` / `effort: high` por `model: opus` / `effort: medium` en `agents/phase-implementer.md`.
