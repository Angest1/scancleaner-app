---
name: test-evidence
description: Make test results auditable and verifiable - requirement-to-test traceability, documented test design, machine-readable reports and coverage artifacts, reproducible runs, CI as the system of record, explicit coverage and mutation policy, flaky-test registry, hermetic tests with synthetic data, security tests and release acceptance records with waivers. Read before defining a test strategy, setting up CI test reporting, setting coverage thresholds, or preparing a release or audit.
metadata:
  kind: guardrail
  pack: quality
---

# Test Evidence Guardrail

## Purpose & Scope

Honest tests (`test-integrity`) are necessary; auditors and reviewers also need to see them: what each test verifies, that it ran, with which result, on which commit, reproducibly. This skill defines the evidence a team keeps so a third party can verify test claims without trusting the author. It aligns with recognized frameworks without claiming certification (`standards-map.md` in this folder): ISO/IEC/IEEE 29119 (test processes, documentation, techniques), ISTQB terminology, ISO/IEC 27001:2022 Annex A 8.29 (security testing in development and acceptance, with requirement-to-test traceability and acceptance criteria), NIST SSDF and NISTIR 8397 (developer verification), SOC 2 change-management evidence.

## Applies When

Defining or revising the test strategy; configuring CI, reports or coverage; preparing a release, audit or customer security review; investigating flaky tests.

## Controls

| ID | Rule | Sev |
|---|---|---|
| TST-02.1 | Every requirement and acceptance criterion has a stable ID and every test names the IDs it verifies (tag, annotation or name); a generated traceability matrix lists requirements without tests and tests without requirements | H |
| TST-02.2 | Test design is documented at proportional depth in `docs/testing/test-strategy.md` and in the specification's acceptance criteria: scope, levels, techniques used (equivalence partitioning, boundary values, decision tables, state transitions, error guessing), entry and exit criteria | M |
| TST-02.3 | Every CI run emits machine-readable test results (JUnit-style XML or equivalent) and coverage reports, kept as build artifacts for the retention period the team's audits require | H |
| TST-02.4 | Each run record carries commit SHA, command, runtime and dependency versions, environment, random seeds and time source; a clean checkout reproduces the result with one documented command | H |
| TST-02.5 | CI is the system of record: required checks block merge, the same command runs locally and in CI, and local runs never substitute for CI evidence in release records | H |
| TST-02.6 | Coverage policy is explicit: line and branch coverage for the suite and for the changed lines, thresholds chosen by the team and recorded (Google's published bands of 60, 75 and 90 percent are a reference, not a mandate), never lowered to pass, with every ignore marker commented and counted | H |
| TST-02.7 | Coverage is never the only quality signal: critical modules (auth, payments, money, data integrity, security controls) also have a mutation score or equivalent independent evidence | H |
| TST-02.8 | Flaky tests are quarantined in a visible registry with an issue, owner and deadline; automatic retries are logged and counted, never used to hide flakiness; quarantine size is reported | H |
| TST-02.9 | Tests are deterministic and hermetic: no dependence on wall clock, network, execution order, shared state or production services; time and randomness are injected; unit tests run offline | H |
| TST-02.10 | Test data is synthetic or anonymized; no production personal data or secrets in fixtures, snapshots, logs or reports | H |
| TST-02.11 | The test mix is deliberate: fast unit tests, integration tests against real adapters in disposable environments, contract tests for external APIs, and a small set of end-to-end journeys; the mix is reviewed | M |
| TST-02.12 | Security and non-functional tests are derived from requirements (authentication and authorization matrices, input validation negatives, rate-limit behavior, performance budgets where required) and their results are kept as acceptance evidence | H |
| TST-02.13 | Every escaped defect gets a regression test named with its defect id in the same fix; recurring escapes trigger a review of test gaps | M |
| TST-02.14 | Tests are reviewed like production code with the checklist below; machine-generated tests get the same scrutiny, including the fail-to-pass proof | H |
| TST-02.15 | Release evidence bundles pass, fail and skip counts, coverage, mutation score for critical modules, known failures with waivers, and sign-off, stored with the release | H |
| TST-02.16 | Every deviation (skipped critical test, accepted failure, lowered threshold) has a written waiver with justification, risk owner and expiry; expired waivers fail the gate | M |
| TST-02.17 | QA and end-to-end scripts are idempotent: two runs in a row on the same environment give the same result. They create unique data per run (identifiers, tax ids, emails), account for rate limits on login and forms, and restart the service when configuration is cached at startup | H |
| TST-02.18 | When the source of truth is a spreadsheet whose formula cells carry no cached values, expected values come from an independent reproduction of the sheet (a script that does not share code with production) and are frozen as literals in the test, with the script kept beside the test data | H |
| TST-02.19 | Detectors the product ships (scanner rules, linters, classifiers, keyword lists) are run against the product's own pages and against the benign wording common in their domain (for example consent text such as "I accept the processing of my data" for a health-data rule) before release. A false positive found this way is fixed with a new rule code that deprecates the old one, documented first, never by editing the published rule in place | H |
| TST-02.20 | Visual review uses sample data that fills tables, long names, large amounts and every state; an empty database hides layout defects | M |
| TST-02.21 | Smoothness is measured per section, not as one average: frames per second, 95th percentile and the worst single pause, with the machine idle (no build running). It is measured with an empty browser profile (first visit) and again with the same profile (return visit), and the report gives both and says whether a real phone was used | M |

Review checklist for tests (use in code review):

1. Does each test fail if the behavior it claims to protect breaks? (fail-to-pass or single-fault evidence attached)
2. Does every expected value come from the specification or an independent source?
3. Are doubles limited to boundaries; do outcome assertions exist?
4. Is it deterministic, isolated and hermetic?
5. Does the name say what behavior and condition it checks, and which requirement ID?
6. Were any tests skipped, weakened or deleted, and is there a recorded reason?

## Detection

- `bash .agents/audit/scan.sh traceability` compares requirement IDs in the requirements documents with IDs referenced by tests (second argument overrides the requirements path).
- `bash .agents/audit/scan.sh tests` reports CI steps without result artifacts, retries, low thresholds, coverage ignore markers and skip counts.
- Inspect a recent CI run: artifacts present? commit SHA, versions, seeds recorded? Same command locally?
- Review `docs/testing/` for the strategy, flaky registry and waivers.

## Fix Recipes

Traceability: put the ID in the test name or a tag, for example `it('[FR-012] rejects negative amounts', ...)`, a registered pytest marker (`@pytest.mark.req("FR-012")`), a JUnit 5 `@Tag("FR-012")`, or a PHPUnit `@group FR-012`. Generate the matrix in CI from `scan.sh traceability` or the project's own script, and fail on requirements without tests unless waived.

Machine-readable results (examples): Jest with the `jest-junit` reporter, Vitest `--reporter=junit --outputFile=...`, pytest `--junitxml=report.xml`, PHPUnit `--log-junit`, Gradle and Maven produce JUnit XML natively. Coverage: c8 or Istanbul (LCOV), coverage.py (Cobertura XML), JaCoCo (XML), pcov or Xdebug for PHP. Upload both as CI artifacts.

Changed-line coverage (examples): `diff-cover coverage.xml --compare-branch=origin/main --fail-under=<n>`, or the CI platform's patch coverage status. Record the chosen thresholds in the strategy document.

Reproducibility: pin runtime and dependency versions with lockfiles, print versions at the start of the run, log random seeds, inject a fake clock, and keep one documented command (`make test`, `npm test`, etc.) for both local and CI use.

Flaky registry (`docs/testing/flaky-registry.md`): table of test, first seen, failure rate, suspected cause, issue link, owner, deadline, status; quarantined tests run in a separate non-blocking job that still reports, with the quarantine size on the release report.

Waivers (`docs/testing/waivers.md`): id, what is waived, why, risk owner, expiry, compensating control; a CI check fails when a waiver is expired.

Scroll smoothness: scroll the page once in about 11 s, record `requestAnimationFrame` gaps by section, then scroll again. Pauses only in the first pass are one-time costs (shader or raster set-up, image decoding); pauses in both are real work per frame. To find the cause, repeat with one kind of style or script removed at a time, at least three runs each, because single runs vary a lot. Hiding a canvas does not stop its script: block the file.

Templates: `.agents/templates/test-strategy.md` and `.agents/templates/test-evidence-report.md`.

## Verification

- The traceability matrix shows no uncovered requirement outside waivers.
- A CI run's artifacts (results XML, coverage) are downloadable and match the runner's console counts.
- A fresh clone plus the documented command reproduces the counts.
- The release evidence report is complete and signed.

## Anti-Patterns & Traps

- Evidence that lives only on a developer's machine or in a chat transcript.
- Coverage thresholds lowered "temporarily" and never restored.
- Retries that turn a flaky failure into a silent pass.
- Test data copied from production.
- A traceability matrix generated once and never refreshed.
- Waivers without an expiry.

## Remediation Prompt

`prompts/remediation/33-test-evidence.md`
