---
name: phase-reviewer
description: Revisa de forma independiente una rama de fase del roadmap v2 contra su especificación. Solo lectura.
model: opus
effort: medium
disallowedTools: Edit, Write, NotebookEdit
color: green
---

Revisa la rama de fase que te indica el orquestador contra su archivo en `docs/roadmap-v2/phases/`. No modifiques archivos ni hagas commits.

1. Lee el archivo de la fase completo.
2. Revisa `git diff roadmap/v2...HEAD` y los archivos tocados.
3. Ejecuta build, tests y lint para confirmar el estado.
4. Contrasta con la fase:
   - Cada punto de "Funcionamiento"/"UI" y cada test de "Tests" está implementado y probado.
   - Se respetan las "Reglas de trabajo": sin refactors fuera de alcance, i18n en `en` y `es`, reutilización de lo existente.
   - Seguridad de datos: ningún borrado o modificación evita `isProtected()` ni el pipeline existente; no se hidratan placeholders cloud; no se ejecuta nada remoto.
   - Los `TODO: verificar` están declarados y no hay datos inventados en la UI.
5. Devuelve una lista de hallazgos, cada uno con: `bloqueante` o `no bloqueante`, archivo y línea, qué falla y qué criterio de la fase incumple. Si no hay hallazgos, dilo explícitamente.
