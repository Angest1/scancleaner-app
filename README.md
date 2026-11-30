# ScanCleaner

**English** · [Español](README.es.md)

Lightweight desktop app for Windows 10/11, built with **Tauri v2 (Rust + React/TypeScript)**, to analyze disk space, explore folders and categories, inspect installed apps and free up space safely.

## Main features

- **Fast and safe drive scanning**:
  - Fixed and removable drives right away; network drives on demand.
  - Parallel NTFS enumeration with `NtQueryDirectoryFile` (`FileIdBothDirectoryInformation`) and automatic fallback to `FindFirstFileExW` on FAT32/exFAT/network.
  - Hard link deduplication by `FileId`, no cycles through symlinks/junctions, report of paths without access (`AccessDenied`) and accounting by size allocated on disk (it understands *sparse* and compressed files and OneDrive placeholders).
- **Interactive views**:
  - **Squarified treemap** on Canvas 2D with drill-down, breadcrumb, tooltips and context menu.
  - Virtualized **ranking** of the largest folders and files.
  - **Categories** by file type and by origin, customizable in `%APPDATA%\ScanCleaner\rules.json`.
- **Installed apps**:
  - Single list of Win32 apps (registry `HKLM` / `WOW6432Node` / `HKCU`) and Microsoft Store / MSIX apps (`PackageManager`).
  - Conservative measurement of the real size against the estimated one.
  - **Native uninstallation only** (`UninstallString` or `ms-settings:appsfeatures`).
- **Cleanup with safeguards**:
  - User and system temporary files, Recycle Bin, browser caches (with detection of running processes), development artifacts (`node_modules`, `vendor`, `.venv`, `target`, `bin`/`obj`, caches) and large/old files.
  - Mandatory *dry run*, explicit confirmation, Recycle Bin by default (`IFileOperation`, never a silent downgrade to permanent deletion), immutable denylist of system paths and auditable JSONL log.
- **UAC elevation on demand and history**:
  - Runs as a normal user (`asInvoker`), with a button to restart as administrator.
  - Aggregated snapshots in SQLite to follow free and used space over time.

## Scheduled cleanup

Optional and off by default. It runs only safe rules from the Windows Task Scheduler, without a window and with a preview before you turn it on. How it works, what it cleans and how to remove it: [docs/SCHEDULED_CLEANUP.md](docs/SCHEDULED_CLEANUP.md) (in Spanish).

## Background mode and system tray

When you close the window, ScanCleaner asks whether to stay in the tray or exit. In the tray it keeps the index up to date, warns you when space is low and offers a quick cleanup. It can start with Windows; this is off by default. Modes, exit and how to turn each thing off: [docs/BACKGROUND_MODE.md](docs/BACKGROUND_MODE.md) (in Spanish).

## Gaming

It gathers game caches, recommended settings and a fresh installation guide, each one with its sources. ScanCleaner reads the state and opens the Windows page; it does not change settings. What it does, what it does not and what is still to be verified: [docs/GAMING.md](docs/GAMING.md) (in Spanish).

## Why is there no automatic debloat?

- **It is hard to undo:** *debloat* scripts change the registry, policies, services and provisioned packages. Undoing them usually means reinstalling Windows, and any update can break it.
- **It frees little space:** preinstalled apps take up much less than the caches, temporary files or project artifacts that ScanCleaner does clean.
- **It usually means running remote code:** the usual recipe (`irm … | iex`) runs, as administrator, a script that can change at any time. ScanCleaner does not download or run scripts.

Instead, the **Preinstalled apps** view lists the packages with their size and uninstalls them one by one, by hand, only for your user and with the Windows API. It never runs on a schedule.

## Translations

ScanCleaner is available in English and Spanish. It uses the Windows language, and you can change it in **Settings → Language**. To add a language or fix a text, follow [CONTRIBUTING.md](CONTRIBUTING.md#adding-a-translation).

## Development

### Prerequisites (Windows 10/11)
- Node.js 22+ and pnpm (version pinned in `packageManager` of `package.json`)
- Rust (`stable-x86_64-pc-windows-msvc`, with `rustfmt` and `clippy`)
- Visual Studio Build Tools 2022 (`VCTools` + Windows 10/11 SDK) for the MSVC toolchain, or the GNU toolchain (`stable-x86_64-pc-windows-gnu` + `BrechtSanders.WinLibs.POSIX.MSVCRT`) in user space without UAC elevation
- Microsoft Edge WebView2 Runtime (included in Windows 11 and in an up-to-date Windows 10)

### Commands
```powershell
pnpm install
pnpm dev                 # Vite frontend
pnpm tauri dev           # Full Tauri app
pnpm lint                # Biome check
pnpm typecheck           # TypeScript
pnpm test                # Vitest
pnpm check-translations  # Compares the languages with en.json
```

### Full verification and sandboxed tests
```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

The scanning and cleanup integration tests (`src-tauri/tests/sandbox_fixtures.rs`) create isolated temporary fixtures (`TempDir`) with hard links, *sparse* files and cyclic junctions protected by `SandboxGuard`, without touching real files or the system Recycle Bin.

## Distribution, SmartScreen and code signing

- **NSIS installer and portable build**: `pnpm tauri build` creates the NSIS installer in `src-tauri/target/release/bundle/nsis/` and the self-contained executable in `src-tauri/target/release/scancleaner.exe` (it can be packed as a portable `.zip`).
- **Windows Defender SmartScreen**: local or unsigned builds show the standard SmartScreen warning (*"Windows protected your PC"*). For public distribution, sign the binary and the installer with **Azure Trusted Signing** in the release workflow.
