---
name: desktop-release
description: Release desktop software that is the code you think it is - one build command, fresh portable and installer artifacts, version and commit identity, signing and reputation warnings, dependencies shipped with the binary, checksums, update and rollback. Read before changing build or bundling configuration, shipping an executable, installer or portable copy, or telling the user a build is ready.
metadata:
  kind: guardrail
  pack: desktop
---

# Desktop Release Guardrail

## Purpose & Scope

The user runs a file, not a commit. Desktop incidents are often mundane: the portable copy was never replaced because it was running, the bundle contains yesterday's interface, a runtime library is missing on a clean machine, the version did not change. This skill makes the artifact provably match the source.

## Applies When

Any project that produces an executable, installer, portable folder, archive, app bundle or self-update, locally or in CI.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSK-03.1 | One documented command builds the release artifact with the project's declared package manager and lockfile in frozen mode; configuration, scripts, CI and documentation all use the same one | H |
| DSK-03.2 | The release build embeds the interface built in the same run; it never points at a development server or a stale output folder | C |
| DSK-03.3 | The delivered copy (portable folder, share, download) is replaced after every verified change and proven fresh by hash against the build output, not by the copy command succeeding | H |
| DSK-03.4 | A locked or running target is detected and reported; the process is not killed without the user's consent and the task is not reported done | H |
| DSK-03.5 | The artifact states its version and source revision in the interface or file properties, from a single source | M |
| DSK-03.6 | Every runtime dependency ships with or is checked by the artifact (runtime libraries, web view runtime, redistributables), verified on a clean machine or profile | H |
| DSK-03.7 | Public distribution is signed and timestamped with keys outside the repository; unsigned internal builds document the operating-system warning the user will see | H |
| DSK-03.8 | Published files have SHA-256 checksums (and an SBOM when distributed publicly) produced by the build, not by hand | M |
| DSK-03.9 | Updates are fetched over TLS, verified by signature against a pinned key before they run, refuse downgrade, and can roll back | C |
| DSK-03.10 | Installer scope is the least needed (per user before per machine); uninstall removes what was installed and leaves user data only by explicit choice | M |
| DSK-03.11 | CI runs format, lint, types, tests and a release build on every supported operating system, with third-party actions pinned by commit and least-privilege tokens (`supply-chain-hygiene`) | H |
| DSK-03.12 | The release is smoke-tested as the packaged artifact: it starts, loads its first view, calls the native side and closes cleanly, with and without elevation where relevant | H |
| DSK-03.13 | Build outputs, installers and signing material are not committed; the portable folder is either ignored or published as a release asset | M |

## Detection

- Compare hashes: build output versus delivered copy. Compare their timestamps with the newest source file.
- Search configuration, scripts, CI and docs for more than one package manager (`npm`, `pnpm`, `yarn`, `bun`) and for missing version pins of the package manager.
- `grep -nE 'uses: [^@]+@(v[0-9]|main|master|stable)' .github/workflows/*.yml`
- List imported libraries of the binary and confirm each is a system library or shipped.

## Fix Recipes

- Freshness (PowerShell): `(Get-FileHash $built).Hash -eq (Get-FileHash $delivered).Hash`; check `Get-Process <name>` before copying and stop with a message if it is running.
- Package manager: declare it (`packageManager` in `package.json` for Node projects), use it in the bundler's before-build hooks, remove other lockfiles, install with the frozen flag in CI.
- Tauri: `build.beforeBuildCommand` uses the declared manager; `--no-bundle` for a portable build; the GNU toolchain needs `WebView2Loader.dll` next to the executable, and any copy of that executable (service, helper) needs it too.
- Signing: a cloud signing service or hardware token from CI with protected environments; timestamp every signature.
- Actions: `uses: owner/action@<40-character commit> # vX.Y.Z`, updated by a dependency bot.

## Verification

- Hash equality recorded in the report, with time and version.
- Artifact started from a path outside the repository, on a profile without development tools.
- CI run linked, with the release build step green.
- Tampered update package is rejected.

## Anti-Patterns & Traps

- "Build succeeded" reported while the user still runs the old copy.
- Copying only the executable and forgetting the library beside it.
- A lockfile for one manager and a bundler hook for another.
- Disabling the security software warning in the instructions instead of signing.

## Remediation Prompt

`prompts/remediation/43-desktop-release.md`
