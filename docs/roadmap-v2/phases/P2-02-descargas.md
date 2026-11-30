# P2-02 — Descargas e instaladores viejos

- Rama: `phase/p2-02-descargas`
- Agente: `phase-implementer`
- Depende de: —

## Objetivo
Ayuda a limpiar la carpeta Descargas: instaladores, imágenes de disco, comprimidos ya extraídos y descargas incompletas.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones, sus componentes y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el índice, la lista de apps instaladas, `isProtected()` y el pipeline de borrado.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Funcionamiento
- Resuelve la carpeta Descargas por Known Folder ID (`FOLDERID_Downloads`), nunca por nombre.
- **Grupos:**
  - **Instaladores** (`.exe`, `.msi`, `.msix`, `.appx`): si el nombre de producto de su información de versión coincide con una app ya instalada, márcalos "ya instalado".
  - **Imágenes de disco** (`.iso`, `.img`).
  - **Comprimidos** (`.zip`, `.7z`, `.rar`): si existe al lado una carpeta con el mismo nombre base, márcalos "ya extraído".
  - **Descargas incompletas** (`.crdownload`, `.part`, `.partial`) con más de 24 h: nivel `seguro` solo si el navegador correspondiente no está corriendo.
- **Antigüedad:** por fecha de modificación (no por último acceso, que Windows puede no actualizar); default 30 días, configurable.
- Todo lo que no sean descargas incompletas va en nivel `revisar` y se envía a la Papelera por defecto, porque son archivos personales.

## Tests
- La detección de "ya instalado" y de "ya extraído".
- Una descarga incompleta no se toca con el navegador abierto.
- Descargas se resuelve por Known Folder ID aunque el usuario la haya movido a otra unidad.

## Al terminar
Resumen con: los archivos modificados y los `TODO: verificar`.
