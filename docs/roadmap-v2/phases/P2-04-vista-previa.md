# P2-04 — Vista previa con barra espaciadora

- Rama: `phase/p2-04-vista-previa`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Agrega una vista previa rápida: al presionar Espacio sobre un archivo seleccionado se ve su contenido sin abrir otra app.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Si necesitas una dependencia nueva para algún formato, detente y pregúntame antes.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- Espacio abre o cierra el panel; las flechas cambian de archivo; Esc cierra.
- **Soporte:**
  - Imágenes.
  - Texto y código: los primeros 256 KB, con resaltado si el repo ya tiene una librería para eso.
  - PDF, si el stack lo renderiza de forma nativa.
  - Audio y video: metadatos (duración, resolución, códec) y una miniatura si Windows la provee.
  - Resto: propiedades (tamaño, tamaño asignado, fechas y ruta).
- **Seguridad y rendimiento:**
  - Solo lectura, nunca ejecuta nada.
  - No hidrata placeholders en la nube (muestra "Archivo en la nube").
  - No carga completos los archivos de más de 50 MB.
  - La lectura no bloquea la UI.
- Botones: "Abrir con la app predeterminada" y "Mostrar en el Explorador".

## Tests
- No se lee el contenido de los placeholders cloud.
- Los archivos grandes se truncan.
- La navegación con flechas y Esc.
- Un archivo bloqueado o sin permisos muestra un error claro.

## Al terminar
Resumen con: los archivos modificados, los formatos soportados y los `TODO: verificar`.
