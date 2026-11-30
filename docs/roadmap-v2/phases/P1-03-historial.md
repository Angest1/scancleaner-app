# P1-03 — Historial y "qué creció"

- Rama: `phase/p1-03-historial`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Implementa un historial del uso de disco que responda "¿qué creció desde la última vez?".

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el índice persistente, el seguimiento del USN journal y la configuración.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Snapshots
- **Snapshot liviano por volumen**, como máximo uno al día. Lo toma la primera de estas que ocurra: abrir la app, el modo bandeja o una limpieza programada.
- **Contenido:**
  - Totales de la unidad (usado y libre).
  - Totales por categoría.
  - Tamaño de las carpetas que superen un umbral (default 100 MB) hasta una profundidad configurable (default 6).
  - Nada de archivos individuales.
- **Almacenamiento:** junto al índice, en formato compacto. Retención configurable: diarios 30 días, semanales 6 meses.
- **Antes de cada limpieza** toma también un snapshot "pre-limpieza", para poder ver su efecto.

## UI
- Vista "Cambios":
  - Selector de comparación: ayer, hace 7 días, hace 30 días o una fecha elegida.
  - Lista de las carpetas que más crecieron y las que más se redujeron, con su delta absoluto y porcentual.
  - Gráfico del espacio usado en el tiempo por unidad, con las limpiezas marcadas.
- Opción en el treemap para colorear por crecimiento en vez de por categoría.
- Clic en una carpeta: navega a ella en el treemap.

## Tests
- El snapshot respeta el umbral y la profundidad.
- La retención borra los snapshots viejos.
- El delta es correcto ante carpetas nuevas, eliminadas y renombradas (si el índice no permite saber que fue un renombre, muéstralo como alta + baja).
- No se toma más de un snapshot por día salvo los "pre-limpieza".

## Al terminar
Resumen con: los archivos modificados, el espacio que ocupan 30 días de snapshots y los `TODO: verificar`.
