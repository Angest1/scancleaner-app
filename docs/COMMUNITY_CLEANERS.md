# Community cleaners

Declarative cleaners per app, contributed with a pull request. They reuse the rules engine of the Dev cleaner: a file becomes a `DevRule` (folder contents, Recycle Bin, blocking processes), so scanning, plans, blocks, the never list, protected paths and deletion are the existing ones.

## Files

- `cleaners/schema.json`: JSON Schema of one app file.
- `cleaners/apps/<app-id>.json`: one app per file, embedded in the build (`src-tauri/src/community/mod.rs`, list `EMBEDDED`; a test fails if the folder and the list differ).
- `scripts/validate-cleaners.mjs` (`pnpm validate-cleaners`): dependency-free validator run by the `cleaners` CI job. It also proves its own checks reject broken copies of a valid file.
- `src-tauri/src/community/paths.rs`: `Template` (a root and plain folder names), the same rules in Rust. `mod.rs`: `CleanerFile`, the catalog and the engine rules. `winapp2.rs`: import. `Template` and `CleanerFile` are the reusable types for the browsers phase (P2-03).
- `src-tauri/src/commands/community.rs`: scan, import, preview and execute. The window sends ids, never paths.

## Safety, checked three times

1. In CI (`validate-cleaners.mjs`) and when the catalog loads (`CleanerFile::validate`): allowed roots, strictly inside the folder of the app, no wildcards, no `..`, never list, ids, levels, texts.
2. When resolving: the folder must exist, its canonical path must be the one written (no junction or symlink on the way), inside the canonical root and the canonical app folder, and `validate_dev_target_path` (never list + protected paths) must accept it.
3. Right before executing (`recheck_plan`): every item must still be a folder of an active community rule found again at that moment. Then the existing execution runs, which checks blocking processes again and skips the item if the app is open.

Imported and catalog candidates are never preselected.

## winapp2.ini (optional import)

The user picks their own file with the native dialog (max 5 MiB). Nothing is downloaded and the file is not in the repository; the import lives in memory for the session. Only entries made of whole folders (`FileKey` with `*.*`) inside the allowed roots and the folder of an app survive. `RegKey`, `Detect` and similar lines are ignored (the registry is never read or deleted). `ExcludeKey`, other patterns, `REMOVESELF`, `SpecialDetect`, other variables and anything unknown drop the whole entry. All are level `revisar`, origin «winapp2 (comunidad)».

Licence of winapp2.ini: TODO: verificar. It was not researched in this phase; do not bundle the file until it is.

## Initial catalog

See `cleaners/apps/`. A cleaner is offered only when `enabled` and verified; the rest carry `TODO: verificar`.
