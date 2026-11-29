---
name: local-privilege-ipc
description: Design elevation and privileged local components safely - on-demand elevation, minimal helper or service, protected install location, peer-authenticated pipes and sockets, narrow versioned protocol with bounded frames, timeouts and clean uninstall. Read before adding or changing UAC or sudo prompts, services, daemons, scheduled tasks, named pipes, local sockets or anything running with more authority than its caller.
metadata:
  kind: guardrail
  pack: desktop
---

# Local Privilege and IPC Guardrail

## Purpose & Scope

A helper that runs as SYSTEM or root turns every local program into a potential administrator if it trusts the wrong caller, the wrong file or the wrong directory. This skill keeps the privileged part small, its location and channel protected, and its protocol unable to express dangerous actions.

## Applies When

Elevation prompts, relaunch as administrator, Windows services, launch daemons, systemd units, setuid binaries, privileged helpers, scheduled tasks, named pipes, Unix sockets, loopback listeners, XPC, D-Bus, and apps that behave differently when elevated.

## Controls

| ID | Rule | Sev |
|---|---|---|
| DSK-02.1 | The app runs with the user's normal rights; elevation is requested per action, explained, optional, and the app degrades gracefully when it is refused | H |
| DSK-02.2 | The privileged component does one job with the least account and rights that work (service account before SYSTEM or root); it has no interface, web view, plugin or updater code path reachable | H |
| DSK-02.3 | Privileged binaries, their libraries and their configuration live in a directory that only administrators can write; creation fails if the directory already exists with weaker permissions or another owner | C |
| DSK-02.4 | The privileged process cannot load code from a user-writable place: explicit library search rules, no planted dependency next to the binary, no plugin or environment-controlled path | C |
| DSK-02.5 | The binary that is elevated or installed is verified first (signature or hash) and copied through a path an unprivileged process cannot race | H |
| DSK-02.6 | The channel has an explicit access list granting only the intended principals the rights they need, and refuses remote clients | C |
| DSK-02.7 | The server claims its channel name exclusively at creation, and the client verifies the identity of the server before trusting its answers (squatting on either side fails) | H |
| DSK-02.8 | The server authenticates the peer from the operating system (token, credentials, code identity), never from request fields, process names or paths | H |
| DSK-02.9 | The protocol is a closed set of typed operations with no file write, delete, rename, process launch, arbitrary read or generic query unless the feature is exactly that, and each operation is authorized on its final resource | C |
| DSK-02.10 | Frames are length-prefixed with limits checked before allocation; unknown operations, unknown fields that change meaning, and out-of-range values are rejected | H |
| DSK-02.11 | Every connection has read, write and idle timeouts, a concurrency limit and cancellation; one slow or hostile client cannot block the others or exhaust memory, disk or CPU | H |
| DSK-02.12 | Impersonation, handles and temporary files are scoped: the client limits the impersonation level it grants, handles are not inherited, temporary output is created exclusively in a private directory | H |
| DSK-02.13 | The protocol is versioned; mismatched versions fail with a clear error and the app falls back to its unprivileged path | M |
| DSK-02.14 | Arguments passed across an elevation boundary are built from validated values with correct quoting, and are parsed strictly on the other side | H |
| DSK-02.15 | Install, upgrade and uninstall are complete and verified: the service is stopped and waited for, files, registrations and access entries are removed, and every failure is reported | M |
| DSK-02.16 | Privileged actions and rejected requests are logged where an unprivileged user cannot alter the record | M |

## Detection

- Inventory everything that runs with more rights than its caller, and who can write each file and directory it touches: Windows `icacls <dir>`, `sc qc <service>`; POSIX `ls -ld`, `systemctl cat`, `find / -perm -4000`.
- List the libraries the binary imports (`dumpbin /dependents`, `objdump -p`, `ldd`, `otool -L`) and where each one resolves from.
- Read channel creation: access list, exclusivity, remote access, instance limits, blocking mode, timeouts.
- Read the protocol as an attacker who is another program of the same user, and as another user of the same machine.

## Fix Recipes

- Windows service: install under `Program Files` (administrator-only write is inherited). Shared application data folders such as `ProgramData` let standard users create files by default, so never run a privileged binary from there without replacing the inherited access list (protected DACL: SYSTEM and Administrators full, Users read and execute) and checking the owner. Quote the image path. Prefer `LocalService` or a virtual service account; declare required privileges.
- Windows libraries: call `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` early, but statically imported libraries load before any code runs: keep them out of the privileged binary (build the helper as its own small binary) or link them statically.
- Windows pipe: `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`, explicit SDDL with read and write rather than full control, overlapped I/O with timeouts, `GetNamedPipeClientProcessId` or impersonation to identify the caller. Client: open with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` and check the owner of the pipe or the server process.
- Linux: Unix socket in a root-owned directory, `SO_PEERCRED`, polkit for user-approved actions, systemd sandboxing (`NoNewPrivileges`, `ProtectSystem=strict`, `CapabilityBoundingSet`). macOS: `SMAppService` helper with XPC code-signing requirements checked through the audit token.
- Elevation arguments: use an allowlisted verb plus validated values (a drive letter, an identifier), and a tested quoting function; never concatenate a path from the interface.

## Verification

- From a standard account, creating a file next to the privileged binary fails.
- A second process creating the channel name first makes the server refuse to start, and the client refuse to talk.
- Another user and a remote machine cannot connect.
- Oversized, truncated, unknown and malformed frames are rejected with bounded memory; a client that connects and stays silent does not block a second client.
- The access-list builder rejects injected strings (test), and a protocol test asserts that no write or launch operation deserializes.
- Uninstall leaves no service, file or registration; a reinstall works.

## Anti-Patterns & Traps

- "The protocol is read only, so location and loading do not matter": code planted beside the binary ignores the protocol.
- Reusing the full desktop binary as the service, with all its imports.
- Copying the executable to its privileged location without the libraries it imports: it fails to start, and whoever supplies the missing library owns the process.
- Full control granted to the user on the channel, which includes changing its access list.
- A single blocking loop that serves one client at a time.
- Ignoring the result of stopping the old service before replacing its binary.

## Remediation Prompt

`prompts/remediation/42-local-privilege-ipc.md`
