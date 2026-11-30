# P2-01 — Carpetas vacías, archivos vacíos y enlaces rotos

- Rama: `phase/p2-01-vacios-enlaces`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Detecta carpetas vacías, archivos vacíos, enlaces simbólicos rotos y accesos directos (`.lnk`) rotos.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el índice, `isProtected()`, el pipeline de borrado y la cola de reconciliación.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- **Alcance por defecto:** las carpetas del usuario (Documentos, Escritorio, Descargas, Imágenes, Videos y Música, resueltas por Known Folder ID) y las raíces de proyectos configuradas.
- **Excluidos por defecto:** `AppData`, `Windows`, `Program Files*` y las rutas protegidas (muchas apps necesitan carpetas vacías ahí).
- **Carpetas vacías:** carpetas cuyo subárbol completo no contiene archivos. Se calcula desde el índice sin I/O extra.
- **Archivos vacíos:** archivos de 0 bytes, excepto los marcadores conocidos (`.gitkeep`, `.keep`, `__init__.py`, `.nomedia` y los archivos dentro de `.git`), con la lista configurable.
- **Symlinks y junctions rotos:** el destino no existe. Si el destino está en una unidad desconectada o de red, márcalo como "destino no disponible", no como roto.
- **Accesos directos `.lnk` rotos:** lee su destino con `IShellLink`. Se aplica la misma regla de unidades no disponibles.
- Todo entra en nivel `revisar`. Se elimina por el pipeline existente.

## Tests
- Una carpeta con solo subcarpetas vacías cuenta como vacía.
- Los marcadores excluidos no aparecen.
- Un enlace a una unidad desconectada no se marca como roto.
- Las rutas excluidas por defecto no aparecen.

## Al terminar
Resumen con: los archivos modificados y los `TODO: verificar`.
