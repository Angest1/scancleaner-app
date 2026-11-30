# P1-02 — Búsqueda y filtros

- Rama: `phase/p1-02-busqueda`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Implementa una búsqueda instantánea sobre el índice existente, con filtros combinables.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el índice, `isProtected()`, el pipeline de borrado y las listas virtualizadas.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- La búsqueda se ejecuta en el motor (no en la UI) sobre el índice en memoria.
- Filtros combinables:
  - Nombre: contiene, comodines `*`/`?`, o regex (opcional).
  - Extensión o categoría.
  - Rango de tamaño.
  - Fecha de modificación: absoluta o relativa ("últimas 24 h", "más de 1 año").
  - Ruta: incluir o excluir.
  - Atributos: oculto, sistema, en la nube, comprimido.
  - Tipo: archivo o carpeta.
- Debounce de 150 ms mientras se escribe; cancela la consulta anterior.
- Meta: menos de 100 ms con 1 millón de archivos. Mídelo y regístralo en `docs/PERFORMANCE.md`.

## UI
- Barra de búsqueda global (`Ctrl+F`) con un panel de filtros desplegable.
- Resultados en una lista virtualizada, ordenable por nombre, tamaño, fecha y ruta, con el total de coincidencias y su tamaño.
- Acciones sobre la selección: abrir ubicación, eliminar (pipeline existente), proteger ruta y exportar.
- Búsquedas guardadas, persistidas en la configuración.

## Tests
- Cada filtro por separado y en combinación.
- Las fechas relativas.
- Un regex inválido muestra un error claro.
- La cancelación funciona al escribir rápido.
- Las rutas protegidas aparecen en los resultados, pero no se pueden eliminar.

## Al terminar
Resumen con: los archivos modificados, las métricas de rendimiento y los `TODO: verificar`.
