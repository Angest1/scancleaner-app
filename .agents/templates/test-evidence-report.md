# Test Evidence Report

> One per release or audit request. Store with the release record (and in the CI run's artifacts). Every number comes from runner output or CI artifacts, never typed from memory.

- **Product / release**: `[name, version]` | **Date**: `[YYYY-MM-DD]` | **Prepared by**: `[name or agent session]`
- **Commit SHA**: `[sha]` | **CI run**: `[url]` | **Environment**: `[OS, runtime and dependency versions]`
- **Command (identical locally and in CI)**: `[exact command]` | **Seeds / time source**: `[values]`

## Results

| Suite | Passed | Failed | Skipped | Duration | Result artifact |
|---|---|---|---|---|---|
| Unit | | | | | `[junit xml]` |
| Integration | | | | | |
| Contract | | | | | |
| End to end | | | | | |
| Security and non-functional | | | | | |

## Fail-to-pass evidence (new or changed behavior tests)

| Test or file | Requirement ID | Red run (without change) | Green run (with change) | Method |
|---|---|---|---|---|
| `[path::test]` | `[FR-012]` | failed: `[assertion message]` | passed | `red-green.sh` / single-fault check |

## Coverage and mutation

| Measure | Suite | Changed lines | Threshold | Result |
|---|---|---|---|---|
| Line coverage | | | | pass / fail |
| Branch coverage | | | | |
| Mutation score (critical modules: `[list]`) | | | | |

Surviving mutants triaged: `[count]`; new tests added: `[count]`; documented equivalents: `[count]`.

## Traceability

Requirements: `[n]`; with at least one test: `[n]`; without tests (waived or open): `[list]`; tests referencing unknown IDs: `[list]`. Matrix: `[artifact]`.

## Skips, flakiness and waivers

- Skipped or disabled tests: `[count]` (change since last release: `[+/-n]`); each has reason, owner, expiry: `[yes/no]`.
- Flaky quarantine: `[count]` (registry: `docs/testing/flaky-registry.md`); retries used in CI: `[count]`.
- Waivers in force: `[list with expiry]`; expired waivers: none.

## Known failures and risk acceptance

| Item | Impact | Decision | Owner | Expiry |
|---|---|---|---|---|

## Sign-off

- Release criteria met: `[yes / no, with reason]`
- Approved by: `[name, role, date]`
