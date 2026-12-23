---
name: destructive-operations
description: Make code that deletes, overwrites, moves or purges user data safe by construction - plan then execute, explicit confirmation, recoverable by default, immutable denylist, path canonicalization, link and race safety, partial failure, audit log and sandboxed tests. Read before adding or changing cleanup, bulk delete, purge, uninstall, migration or retention code.
metadata:
  kind: guardrail
  pack: ops
---

# Destructive Operations Guardrail

## Purpose & Scope

Deletion has no undo when the code is wrong, and most incidents are not exotic: a path that normalized differently in the check and in the delete, a link that led outside the tree, a "preview" recomputed at execution time, a test that ran against real data. This skill covers operations on files, records, objects, caches and system resources, in desktop tools, scripts, services and jobs.

## Applies When

Cleanup and uninstall features, bulk delete endpoints, retention jobs, destructive migrations, cache purges, scripts with `rm`, `DELETE`, `TRUNCATE` or `prune`, anything that invokes a third-party cleanup command, and every agent-run maintenance script.

## Controls

| ID | Rule | Sev |
|---|---|---|
| OPS-04.1 | Two phases: a read-only plan (dry run) lists the exact items, sizes and blocked items with reasons; execution accepts only a plan identifier issued by the trusted side, never a fresh list from the caller | C |
| OPS-04.2 | A plan is single-use, expires, and cannot be widened after it was shown; anything that appeared since then is not deleted | H |
| OPS-04.3 | Irreversible execution needs explicit confirmation enforced by the trusted side, separate from the confirmation for recoverable deletion | C |
| OPS-04.4 | Recoverable by default (recycle bin, soft delete, snapshot, versioning); a failed recoverable path reports failure and never degrades silently to permanent deletion | C |
| OPS-04.5 | A denylist of critical targets (system roots, user profile roots, volume roots, production databases) is compiled in, cannot be removed by configuration, and is evaluated on every execution path | C |
| OPS-04.6 | Targets are canonicalized once (case, separators, `..`, short names, extended prefixes, alternate roots) and both the lexical and the resolved form are checked | C |
| OPS-04.7 | Links are never followed: symlinks, junctions, mount points and reparse points are skipped or removed as links, at the root and at every level of recursion | C |
| OPS-04.8 | The check runs again immediately before each deletion, on the same object that will be deleted (handle, inode or row version where the platform allows it) | H |
| OPS-04.9 | Unknown or unreadable state fails closed: no protection data, no permission to read, or an ambiguous owner means the item is blocked and reported | H |
| OPS-04.10 | Partial failure is normal: each item has its own outcome, one failure does not stop or hide the rest, and an interrupted run resumes or rolls back to a known state | H |
| OPS-04.11 | In-use targets (running processes, open handles, active locks, unsaved work) are detected and skipped with a reason | M |
| OPS-04.12 | Every attempt, including blocked and failed ones, is written to an append-only log with time, plan, item, mode, rule, outcome, and estimated versus measured effect | H |
| OPS-04.13 | Delegated cleanup uses the owner's official command with fixed argument lists (no shell string building), an allowlist of commands and a timeout; commands that remove user data are excluded | H |
| OPS-04.14 | Tests run only inside a generated sandbox, with a guard that rejects any target outside it, and never touch the real recycle bin, registry, volumes or database | C |
| OPS-04.15 | The result shown to the user is measured after execution, not the estimate, and the difference is explained | M |
| OPS-04.16 | Size and count limits, or a second confirmation, apply when a plan is far larger than usual for that operation | M |
| OPS-04.17 | A script that rewrites a file writes the new content to a sibling temporary file and replaces the target atomically (`os.replace`, `rename`) only once the content is complete and validated: opening the target in write mode truncates it before any later error. State that cannot be regenerated (handoffs, local configuration) gets a dated backup before each rewrite; the `gate-reads` and `heavy-command-guard` hooks back up `.agents/local/HANDOFF.md` automatically | C |
| OPS-04.18 | A database migration that has been applied anywhere (a teammate's database, a local container, staging) is never edited: a fix is a new migration. A migration changed before its first commit is announced in the handoff, because every database that already applied it must be recreated (checksum mismatch) | H |
| OPS-04.19 | An agent that cleans up a workspace lists the whole content of each target, not a sample, and confirms that nothing there exists only there: uncommitted files are compared with the repository, and the source of any helper it wrote is saved or committed first. Deletions name literal absolute paths, never variables or computed lists; data backups and anything the user did not mention stay. A target that a safety check refuses is left to the user with the exact command, and the freed space is measured and reported | H |

## Detection

- List every call that destroys: `grep -rnE 'remove_dir_all|remove_file|DeleteFile|unlink|rmtree|rimraf|fs\.rm|shutil|SHEmptyRecycleBin|DROP |TRUNCATE|DELETE FROM|prune|rm -rf' <source>` and trace each back to its check.
- Look for a second path around the guard (background queue, "fast" variant, resume after crash, elevated helper, test-only flag reachable in release).
- Compare the string that is checked with the string that is deleted.
- Read the tests: do they create their own root, and would a wrong path escape it?

## Fix Recipes

- Plan store: keep plans on the trusted side keyed by a random identifier; remove the plan when execution starts; the interface sends the identifier plus the confirmation flag.
- Files, Windows: normalize extended prefixes, case, separators and 8.3 names; check lexical and canonical forms; open with `FILE_FLAG_OPEN_REPARSE_POINT` and delete by handle (`FileDispositionInfoEx`); recycle through `IFileOperation` with recycle-on-delete and verify the item is gone.
- Files, POSIX: `openat` with `O_NOFOLLOW` and `unlinkat` relative to a directory descriptor; compare device numbers to avoid crossing mounts; use the desktop trash specification.
- Fast permanent delete: rename to a hidden staging directory on the same volume, then drain in the background; validate before the rename, persist the staging location so a crash can resume, and never drain anything that was not staged.
- Databases: soft delete plus a purge job; transaction with an expected row count that aborts on mismatch; backup or snapshot first; statement reviewed as a `SELECT` with the same predicate.
- Scripts run by agents: print the plan, stop, and require an explicit flag to execute.

## Verification

- Table tests of denylisted targets in every spelling (case, trailing separators, `..`, short names, extended prefixes, links) all blocked, proven fail-to-pass (`test-integrity`).
- A tree with a link to an external canary: after deletion the canary is intact.
- Target replaced by a link between plan and execution: blocked.
- Recoverable mode made to fail: the item is still on disk and reported as failed.
- A plan identifier used twice, expired or unknown: rejected.
- Log contains blocked, failed and deleted entries for one mixed run.

## Anti-Patterns & Traps

- The check and the delete normalize paths differently.
- "Optimized" deletion that skips the guard because the plan was already validated.
- Prefix matching without a separator (`data/app` also matches `data/app-backup`).
- Protecting a folder but not its parent: deleting the ancestor deletes the protected child.
- Treating size on the plan as freed space (hard links, sparse files, compression, shared blocks, files still open).
- Confirmation enforced only by a checkbox in the interface.

## Remediation Prompt

`prompts/remediation/40-destructive-operations.md`
