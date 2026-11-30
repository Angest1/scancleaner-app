# P1-07 — Atajos a herramientas nativas

- Rama: `phase/p1-07-herramientas-nativas`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Agrega una sección "Herramientas de Windows" con estado y accesos directos a lo que ocupa espacio y solo se gestiona con herramientas nativas.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- La app NO elimina shadow copies ni puntos de restauración, ni modifica la configuración de protección del sistema por su cuenta.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Tarjetas (cada una con estado, explicación, riesgo y acción)
- **Puntos de restauración / shadow copies:**
  - Muestra el espacio usado y el máximo asignado por unidad (WMI `Win32_ShadowStorage` o el método documentado; requiere admin, y sin admin muestra "requiere permisos").
  - Acciones: abrir Protección del sistema (`SystemPropertiesProtection.exe`) y abrir el Liberador de espacio (`cleanmgr.exe`), con la instrucción de usar "Limpiar archivos del sistema" > "Más opciones".
- **Windows.old / instalaciones anteriores:** si existe, muestra su tamaño y un acceso directo a Configuración > Almacenamiento > Archivos temporales. Nunca lo borres a mano.
- **Compresión NTFS / CompactOS:**
  - Muestra el estado de CompactOS (`compact.exe /CompactOS:query`).
  - Agrega la acción "Comprimir carpeta" en el menú contextual del treemap para carpetas poco usadas (`compact.exe /C /S /EXE:LZX`).
  - Explica el trade-off (más CPU al leer, ahorro variable) y excluye las rutas protegidas.
  - Muestra el tamaño antes y después usando el tamaño asignado del índice.
- **Liberador de espacio clásico:** acceso directo a `cleanmgr.exe`.

## Tests
- Si falta admin, la tarjeta muestra "requiere permisos" y no un dato inventado.
- La compresión se rechaza en las rutas protegidas.
- Después de comprimir, se encola la reconciliación y el tamaño asignado se actualiza.

## Al terminar
Resumen con: los archivos modificados, los métodos de lectura verificados y los `TODO: verificar`.
