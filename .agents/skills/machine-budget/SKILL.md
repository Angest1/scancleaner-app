---
name: machine-budget
description: Keep heavy local work (workspace builds, test suites, mutation runs, container builds) inside a resource budget so several agents and sessions never freeze or fill the developer's machine - one heavy job at a time, capped parallelism, free RAM and disk checked before launch, build-directory growth bounded, resource failures recognized and handled without retry loops. Read before launching or scheduling long builds, mutation testing, benchmarks or container builds, and when the machine is slow or a disk is filling.
metadata:
  kind: guardrail
  pack: ops
---

# Machine Budget Guardrail

## Purpose & Scope

On a single developer machine, several agents (one per phase, plus an orchestrator) can each start a workspace build, a test suite or a mutation run at the same time. Each one is reasonable alone. Together they exhaust RAM and disk, the compiler dies with no diagnostic, and the user's computer stops responding. Real case: two concurrent `cargo mutants` runs plus eleven `rustc` processes on a 16 GB machine with the disk at 95 %, and a build directory that grew to 147 GB because every agent compiled with different environment variables.

This skill sets the budget, the checks before a heavy job starts, and how to react when resources run out. It does not decide what to test (`test-integrity`, `test-evidence`) or how to run phases (`phase-orchestration`).

## Applies When

Launching or scheduling: workspace-wide builds, tests or lints; release builds; mutation testing; benchmarks; container image builds; image or video generation; any job expected to run for more than a few minutes. Also when the user reports the machine is slow, or free disk drops sharply.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-06.1 | Before a heavy job starts, free RAM and free disk on the build drive are measured against the budget (`.agents/machine-budget.json`; defaults: 4 GB RAM, 20 GB disk). Below either threshold the job does not start: resources are freed or the job waits | H |
| OPS-06.2 | At most `maxHeavyJobs` (default 1) heavy jobs run on the whole machine at once, across every session and agent. The orchestrator owns the schedule and runs heavy verification in series | C |
| OPS-06.3 | Build parallelism is capped at `maxJobs` (default: half the cores, at most 4) through the tool's own setting (`CARGO_BUILD_JOBS`, `-j`, `--jobs`, `--parallel`). Verification builds drop debug info they do not need (`CARGO_PROFILE_DEV_DEBUG=0`) | H |
| OPS-06.4 | Build output growth is bounded: disk is checked before each phase, and when a package's build directory passes `buildDirMaxGB` (default 20 GB) it is cleaned for that package only (`cargo clean -p <pkg>`), never by deleting the whole build directory or other projects' files | H |
| OPS-06.5 | Agents compile with the same environment (variables, features, profile) wherever possible, because each distinct environment keeps a separate copy of build-script output and binaries. Temporary binaries and copies an agent makes are deleted by that agent when it finishes | M |
| OPS-06.6 | Every long job has a per-step timeout and a total deadline, runs in the background with a guard that stops it if RAM or disk cross the budget, and is stopped only by the session that started it | H |
| OPS-06.7 | A resource failure is recognized as such: a compile that fails with no code diagnostic, a killed linker or compiler, `ENOSPC` / `os error 112`, or a compiler panic under load. The response is to stop concurrent heavy jobs, free resources and rerun once with lower parallelism, never to change code and never to retry in a loop | H |
| OPS-06.8 | Phase sessions do not launch long verification jobs (full mutation runs, benchmarks, full container rebuilds) on their own initiative. They list what to run in their validation report, and the orchestrator schedules it inside the budget | H |
| OPS-06.9 | When the user says the machine is struggling, heavy jobs are stopped first (by asking each owning session to stop its own), then the situation is reported with measured RAM, disk and process counts, and the new limits are recorded in project memory | C |
| OPS-06.10 | Scratch copies of the project (mutation workspaces, verification worktrees) live on a drive with room, are listed in the handoff with their size, and are removed when their job ends. A safety control that blocks a deletion is never worked around: the user decides | H |
| OPS-06.11 | The budget file is the single source of the limits. Changing a limit is a recorded user decision, and the `heavy-command-guard` hook stays installed | M |
| OPS-06.12 | A release build with full LTO and one codegen unit can exhaust RAM on a small machine (`LLVM ERROR: out of memory`, a killed `rustc`). When free RAM is under `minFreeRamForLtoGB` (default 8), measurement builds (benchmarks, release-only tests) turn LTO off and raise codegen units with environment overrides (`CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`), keep the production optimization level, and the report says so. The production image keeps its own profile | H |
| OPS-06.13 | Test runs and headless browsers write their temporary databases and profiles to the build drive (`TMP`, `TEMP`, `TMPDIR` pointed there), because they fill the system drive otherwise. Leftover browser profiles are removed only when no running process uses them and they are older than the jobs that made them; the cleanup reports what it deleted and the space freed | H |

## Budget File

`.agents/machine-budget.json` (optional; every key falls back to the default):

```json
{
  "mode": "ask",
  "maxHeavyJobs": 1,
  "maxJobs": 4,
  "minFreeRamGB": 4,
  "minFreeDiskGB": 20,
  "buildDirMaxGB": 20,
  "heavyCommandPatterns": []
}
```

`mode`: `ask` (Claude Code asks the user before a heavy command that breaks the budget), `warn` (shows a warning and lets it run) or `off`. `heavyCommandPatterns` adds regular expressions to the built-in list (unscoped `cargo mutants`, `mutate-switch.py`, workspace or release `cargo` builds, Docker image builds).

## Detection

- `.agents/hooks/heavy-command-guard.mjs` (PreToolUse on shell tools) checks every heavy command against the budget: unscoped `cargo mutants` or one without `--timeout`, `-j` above the budget, low RAM or disk, another mutation run already active.
- Windows: `tasklist /FI "IMAGENAME eq rustc.exe"`, free memory with `wmic OS get FreePhysicalMemory`. POSIX: `pgrep -c rustc`, `free -g`. Disk: `df -h <drive>`.
- Build directory size: `du -sh target/debug/build/<pkg>*` (Rust), or the equivalent cache directory of the toolchain.

## Fix Recipes

- Serial verification queue: write the heavy steps of a phase as a list in the validation report. The orchestrator runs them one at a time, each with `timeout` and the budget environment (`CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0`).
- Background job with a guard: start the job in the background, and start a small loop beside it that checks free disk every minute and stops that job's process id if free disk falls below the minimum.
- Overloaded machine: ask each session that owns a heavy job to stop it, wait for confirmation, remove its scratch copies, then re-measure before scheduling anything else.

## Verification

- `node .agents/test-hooks.mjs` passes, including the machine budget guard test.
- During a phase, the measured number of heavy jobs never exceeds `maxHeavyJobs`, and the handoff lists the scratch directories with their sizes.

## Anti-Patterns & Traps

- Every agent "just running the full suite" at the same time.
- A mutation run over a whole large crate during a phase (hundreds of mutants, minutes each).
- Treating a compile that died under memory pressure as a code bug and editing code to "fix" it.
- Deleting the whole build directory, or another project's files, to free space.
- Killing a process another session started.

## Remediation Prompt

`prompts/remediation/51-machine-budget.md`
