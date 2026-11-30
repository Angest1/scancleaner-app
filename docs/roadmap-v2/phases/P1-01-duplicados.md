# P1-01 — Duplicados

- Rama: `phase/p1-01-duplicados`
- Agente: `phase-implementer-opus`
- Depende de: —

## Objetivo
Implementa un buscador de archivos duplicados por contenido, rápido y seguro.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el índice, `isProtected()`, el pipeline de borrado, la cola de reconciliación y el log.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- **Alcance:** el usuario elige unidades o carpetas. Tamaño mínimo configurable (default 1 MB).
- **Exclusiones:** rutas protegidas, `C:\Windows`, `Program Files*`, placeholders en la nube (nunca los hidrates), reparse points y hardlinks del mismo archivo (mismo file ID = no es duplicado).
- **Detección en tres etapas:**
  1. Agrupa por tamaño desde el índice (sin I/O).
  2. Calcula un hash parcial (primeros, medios y últimos 64 KB) solo de los grupos con más de un archivo.
  3. Calcula el hash completo solo de los que coinciden.
  - Usa un hash rápido (xxHash3 o BLAKE3 según el stack).
- Cachea los hashes en el índice por file ID + tamaño + fecha de modificación; recalcula solo si cambian.
- Corre en segundo plano con progreso y cancelación, y con prioridad baja de I/O.

## UI
- Muestra los grupos ordenados por espacio desperdiciado (tamaño × (copias − 1)), con la ruta, la fecha y la unidad de cada copia.
- Selección asistida: conservar la más nueva, la más antigua, la de ruta más corta, o la que esté dentro de una carpeta elegida.
- **Regla dura:** nunca se pueden eliminar todas las copias de un grupo; siempre queda al menos una.
- Acciones:
  - Eliminar (por el pipeline existente, Papelera por defecto).
  - Reemplazar por hardlink (opción avanzada, solo si las copias están en el mismo volumen y fuera de rutas de sistema o de programas). Incluye la advertencia: "editar una copia modificará todas".
  - Exportar los grupos a CSV.

## Tests
- Archivos con el mismo tamaño pero distinto contenido no se agrupan.
- Los hardlinks no cuentan como duplicados.
- Los placeholders cloud no se leen.
- No se puede eliminar el último miembro de un grupo.
- La caché de hashes se invalida al cambiar la fecha de modificación.
- El reemplazo por hardlink se rechaza entre volúmenes distintos.

## Al terminar
Resumen con: los archivos modificados, el rendimiento medido en `docs/PERFORMANCE.md` y los `TODO: verificar`.
