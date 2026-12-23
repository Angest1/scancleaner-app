## Pingelo MCP-first exploration

In repositories with more than 20 source files, consult the `pingelo` MCP server **before** global `grep`/`rg` or opening whole files (> 150 lines):

1. `pingelo_map`: unknown area, or to find `[HUB]` modules.
2. `pingelo_context`: exact code, callers, hub contracts, tests and notes. Batch all related symbols in ONE call.
3. `pingelo_impact`: mandatory before changing signatures, exported types or `[HUB]` files.
4. `pingelo_health`: compile/lint triage before opening files one by one.

Skip MCP when you already know the exact small file (< 150 lines) to edit, or when searching a literal string (UI copy, CSS, config) with `grep` bounded to one directory or file.

- `[BLOCKED: excluded by pingelo security policy]`: never read that file by other means (`cat`, `read_file`, `grep`) nor ask the user to paste secrets.
- Read before write: read the exact range before every edit.
- Do not repeat a caller list with `grep`: check only lines marked `~` (matched by name) or listed as `Unresolved`.
- Without the server: read `.pingelo-docs/OVERVIEW.md` and `.pingelo-docs/HUBS.md` first, if they exist.
