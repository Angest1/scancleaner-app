---
name: desktop-app-hardening
description: Router and controls for desktop applications built on a web view or native shell - content security policy, navigation, native bridge and IPC authorization, capability scoping, local data, single instance, deep links, external processes and updates. Read before changing the shell configuration, the native bridge, window creation, permissions, or anything the interface can ask the native side to do.
metadata:
  kind: guardrail
  role: router
  pack: desktop
---

# Desktop App Hardening Guardrail

## Purpose & Scope

A desktop app gives its interface the user's full authority through a bridge. Script injection that would be a nuisance on a website becomes file access, process execution or deletion. The native side is the trust boundary: it must assume the interface is hostile and authorize every operation on the final, parsed resource. This skill covers the shell, the bridge and local data, and indexes the other skills a desktop project needs.

## Applies When

Tauri, Electron, Wails, .NET WebView, Qt WebEngine, Neutralino or similar shells, and native desktop apps with an embedded browser, a local API, plugins, file associations or self-update.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSK-01.1 | A restrictive content security policy is set for packaged content (no remote scripts, no `unsafe-eval`, no inline script without nonce or hash); it is never null or disabled in release | H |
| DSK-01.2 | The window loads only packaged content; navigation, redirects, new windows and frames to other origins are denied, and external links open in the system browser after scheme validation | H |
| DSK-01.3 | Remote or untrusted content never shares a window, partition or process with the native bridge | C |
| DSK-01.4 | The bridge exposes named, narrow commands; there is no generic file, shell, SQL, registry or HTTP primitive callable from the interface | C |
| DSK-01.5 | Capabilities and permissions are granted per window and are the minimum used; unused plugins and commands are removed, and the exposed list is inventoried | H |
| DSK-01.6 | Every command validates and bounds its arguments on the native side and authorizes the final resource, whatever the interface already checked | C |
| DSK-01.7 | Long or heavy work runs off the UI thread with cancellation, progress throttling and bounded payloads; large data is paged or projected, never sent whole | M |
| DSK-01.8 | Errors crossing the bridge are typed and contain no secrets, tokens or stack traces; logs redact personal paths where they leave the machine | M |
| DSK-01.9 | External processes start from absolute, verified paths with argument arrays, a timeout and a fixed environment; interface input never reaches a shell string | C |
| DSK-01.10 | Local data lives in the per-user application directory with default-deny permissions, is versioned, written atomically and validated on load; corrupt data is discarded safely | H |
| DSK-01.11 | Secrets use the operating system's credential store, never plain files, the web storage of the interface or the binary | H |
| DSK-01.12 | Single instance, deep links, file associations and command-line arguments are untrusted input: parsed strictly, with no state change without user confirmation | H |
| DSK-01.13 | Developer tools, remote debugging ports, verbose logging and test commands are absent from release builds | H |
| DSK-01.14 | Elevated and normal sessions do not share web view profiles or writable state that the elevated one trusts | H |
| DSK-01.15 | The app works offline by default; every network destination is listed, justified and allowed by the policy | M |
| DSK-01.16 | Bridge types are defined once or generated, and a contract test fails when the two sides diverge | M |

Skill index:

| Skill | Owns |
|---|---|
| `local-privilege-ipc` | elevation, privileged helpers and services, pipes, sockets, local protocols |
| `desktop-release` | installers, portable builds, signing, updates, artifact freshness |
| `destructive-operations` | anything that deletes, overwrites or purges |
| `performance-benchmarking` | reproducible measurements and budgets |
| `input-hardening`, `secrets-hygiene`, `logging-audit`, `supply-chain-hygiene` | the matching general controls, when installed |
| `design-baseline`, `accessibility-review` | the interface |
| `security-audit` (`DESKTOP-MOBILE-AND-LOCAL-IPC.md`, `MEMORY-SAFETY-AND-BINARY.md`) | deep audit, when installed |

## Detection

- Read the shell configuration: policy, capabilities, window creation, plugins, asset or custom protocol scopes.
- List the commands exposed to the interface and, for each, the resource it can reach and where it is authorized.
- `grep -rnE 'dangerouslySetInnerHTML|innerHTML|eval\(|new Function|nodeIntegration|webSecurity|contextIsolation|withGlobalTauri|dangerousDisable' <source>`
- `grep -rnE 'Command::new|child_process|exec\(|spawn\(|ShellExecute|Process\.Start' <source>` and check paths, arguments and timeouts.
- Run the packaged build (not the development server) and read the console for policy violations.

## Fix Recipes

- Tauri 2: set `app.security.csp` (and `devCsp` for the development server). Baseline: `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; frame-src 'none'; form-action 'none'`. Tauri adds nonces or hashes to bundled scripts and styles at build time, and a nonce makes the browser ignore `'unsafe-inline'` in the same directive: check that styles still apply, use `style-src-attr 'unsafe-inline'` when markup carries style attributes, and check inline scripts of the HTML shell in the packaged build. Use one capability file per window. Application commands are callable from every local window unless declared in the build manifest and granted.
- Electron: `contextIsolation: true`, `sandbox: true`, `nodeIntegration: false`; expose a minimal preload API; verify `event.senderFrame` in each handler; deny in `will-navigate` and `setWindowOpenHandler`; set fuses for release.
- Local files: write to a temporary file in the same directory, flush, rename over the target; store a version and checksum; on mismatch rebuild.
- Process launch: resolve the absolute path first, pass an argument array, drain both output streams, kill on timeout.

## Verification

- Packaged build: no policy violation in normal use across every view; an injected inline script and a remote fetch are both blocked.
- Calling each command from the console of a debug build with hostile arguments (other paths, wrong types, huge values, unknown identifiers) is rejected natively.
- Second launch, malformed deep link and malformed arguments do not change state.
- Corrupted local data file: the app starts and rebuilds it.
- Contract test between both sides of the bridge passes and was proven fail-to-pass.

## Anti-Patterns & Traps

- "It only loads local content, so it needs no policy": injected data (file names, log lines, registry values) is rendered as content.
- Validation in the interface layer only.
- Testing the policy in the development server, whose rules differ from the packaged build.
- A convenience command that takes a path and a verb.
- Trusting a window label or a file name as identity.

## Remediation Prompt

`prompts/remediation/41-desktop-app-hardening.md`
