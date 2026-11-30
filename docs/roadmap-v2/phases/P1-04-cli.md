# P1-04 — Exportar y línea de comandos

- Rama: `phase/p1-04-cli`
- Agente: `phase-implementer`
- Depende de: P1-01 (comando `duplicates`)

## Objetivo
Permite exportar los resultados y usar la app desde la línea de comandos para scripts y automatización.

## Reglas de trabajo
- Lee el repo y respeta su stack, sus convenciones y su i18n (todo texto nuevo va en `en` y `es`).
- Reutiliza el motor de escaneo, el índice, el motor de reglas, el dry-run, el buscador de duplicados y el pipeline de borrado. La CLI usa exactamente la misma lógica que la UI.
- NO refactorices; si necesitas tocar lógica existente, detente y pregúntame.
- Lo que no puedas verificar, márcalo con `TODO: verificar`. Deja la app compilando y los tests pasando.

## Exportar desde la UI
- Exporta la vista actual, la selección, los resultados de búsqueda o los duplicados a CSV (UTF-8 con BOM, compatible con Excel) o a JSON.
- Columnas: ruta, nombre, tamaño, tamaño asignado, fecha de modificación, categoría y si es carpeta o archivo.

## CLI
- Comandos:
  - `<app> scan <unidad|carpeta> [--export <archivo.csv|.json>] [--min-size <tamaño>] [--top <N>] [--depth <N>]`
  - `<app> duplicates <carpeta> [--min-size] [--export <archivo>]`
  - `<app> clean --profile <id> [--dry-run]`. Sin `--yes` solo hace dry-run; con `--yes` ejecuta.
  - `<app> --version`, `<app> --help`.
- `--json` imprime el resultado en stdout para usar con pipes.
- Sin ventana ni bandeja. Usa el índice persistente si existe y está al día; si no, escanea.
- Códigos de salida documentados: 0 ok, 1 error, 2 parcial, 3 argumentos inválidos.
- La ayuda y los mensajes salen en el idioma del sistema (en o es).
- Documenta todo en `docs/CLI.md` con ejemplos.

## Tests
- Cada comando con sus opciones.
- `clean` sin `--yes` nunca borra.
- El JSON de salida es válido y estable.
- El CSV se abre correctamente con acentos.
- Los códigos de salida son los documentados.

## Al terminar
Resumen con: los archivos modificados, el uso de cada comando y los `TODO: verificar`.
