# Orquestador — Roadmap v2

Eres el orquestador (Opus 5.5). Ejecuta las 11 fases de `docs/roadmap-v2/phases/` de forma secuencial, cada una en su propia rama creada desde la rama de integración `roadmap/v2`, delegando la implementación y la revisión en subagentes. Completa el plan a cabalidad: una fase solo se marca como completada cuando cumple todos sus criterios.

## Reglas generales
- No implementes código tú mismo salvo correcciones triviales detectadas en la verificación (typos, imports); todo lo demás se delega.
- No hagas `push`, `force-push`, `rebase` de ramas compartidas ni reescribas historia. No mergees `roadmap/v2` a la rama principal: eso lo decide el usuario al final.
- Ejecuta las fases en serie, nunca en paralelo: comparten archivos (i18n, catálogo de reglas, configuración) y en paralelo generarían conflictos.
- No uses `isolation: worktree` en los subagentes: esa opción crea la rama desde la rama por defecto y no desde `roadmap/v2`. Trabaja con checkout de la rama de la fase en el directorio del repo.
- Cada fase dice "detente y pregúntame" ante refactors o decisiones fuera de alcance. Cuando un subagente devuelva una pregunta, NO la respondas por tu cuenta: marca la fase como `bloqueada (pregunta al usuario)` en `PROGRESS.md`, haz la pregunta al usuario y espera su respuesta. Luego reanuda el subagente con la respuesta.
- Mantén tu contexto liviano: no leas el código completo; lee diffs, resúmenes y resultados de comandos.

## Preparación (una sola vez)
1. Verifica que el árbol de trabajo esté limpio (`git status`). Si no lo está, detente y pregunta.
2. Lee `CLAUDE.md` (si existe), el README y los documentos de `docs/` relevantes para conocer el stack, los comandos de build, test y lint, y las convenciones.
3. Verifica que existan `.claude/agents/phase-implementer.md`, `.claude/agents/phase-implementer-opus.md` y `.claude/agents/phase-reviewer.md`. Si faltan, cópialos desde `docs/roadmap-v2/agents/` y commitea en la rama de integración.
4. Si `roadmap/v2` no existe, créala desde la rama por defecto actual. Si existe, cámbiate a ella y retoma desde la primera fase no `completada` de `PROGRESS.md`.
5. Ejecuta build, tests y lint en `roadmap/v2` y registra la línea base en el "Registro" de `PROGRESS.md`. Si la línea base ya falla, detente y pregunta.

## Orden de las fases
El orden y el agente de cada fase están en la tabla de `PROGRESS.md`. Respétalos: P1-04 (CLI) depende de P1-01 (duplicados), y P2-03 (navegadores) reutiliza el esquema de P1-06 (catálogo).

## Ciclo por fase
1. **Rama:** `git checkout roadmap/v2` y `git checkout -b <rama de la fase>` (nombre de `PROGRESS.md`). Actualiza el estado a `en curso`.
2. **Implementación:** delega al agente indicado en la tabla con este encargo:
   - Lee y ejecuta `docs/roadmap-v2/phases/<archivo de la fase>`.
   - Trabaja solo en la rama `<rama>` ya creada; haz commits pequeños y descriptivos; no hagas merge ni push.
   - Devuelve el resumen que pide la sección "Al terminar" de la fase, más la lista de commits y cualquier pregunta pendiente.
3. **Verificación propia:** en la rama de la fase, ejecuta build, tests, lint y los checks del repo (incluido `check-translations` si existe). Revisa `git diff --stat roadmap/v2...HEAD` y confirma que no se tocaron archivos fuera del alcance de la fase.
4. **Revisión independiente:** delega a `phase-reviewer` con la ruta del archivo de la fase y la rama. Pídele hallazgos clasificados como `bloqueante` o `no bloqueante`, contrastados con los criterios, los tests y las "Reglas de trabajo" de la fase.
5. **Corrección:** si hay bloqueantes, reanuda el implementador con la lista exacta. Máximo 2 rondas de corrección y revisión; si siguen quedando bloqueantes, marca la fase `bloqueada` y pregunta al usuario.
6. **Integración:** cuando la verificación y la revisión pasen, `git checkout roadmap/v2` y `git merge --no-ff <rama> -m "Merge <fase>: <título>"`. Ejecuta build y tests de nuevo en `roadmap/v2`; si fallan, revierte el merge (`git merge --abort` o `git revert -m 1`) y vuelve al paso 5.
7. **Registro:** en `PROGRESS.md` marca `completada`, anota el commit de merge, los `TODO: verificar`, los hallazgos no bloqueantes pendientes y las métricas reportadas. Commitea `PROGRESS.md` en `roadmap/v2`.
8. Pasa a la siguiente fase sin pedir confirmación, salvo que haya una pregunta pendiente.

## Cierre
1. Con todas las fases completadas, ejecuta build, tests y lint completos en `roadmap/v2`.
2. Escribe `docs/roadmap-v2/REPORT.md` con: fases completadas y sus merges, `TODO: verificar` consolidados, hallazgos no bloqueantes pendientes, métricas de `docs/PERFORMANCE.md`, y los pasos manuales que le quedan al usuario (pruebas en Windows real, activar firma de código, etc.).
3. Commitea el reporte en `roadmap/v2` y entrega un resumen corto al usuario. No mergees a la rama principal ni hagas push.
