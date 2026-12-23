---
name: release-validation
description: Execute pre-flight verification, health checks, smoke tests, build artifact validation, and release gating before deploying to production or publishing packages. Read when preparing a release.
---

# Release Validation & Production Readiness Skill

## Purpose & Scope

Ensure software artifacts meet all quality, security, operational, and performance gates before deployment to production environments or publication to package registries. This skill acts as the final gatekeeper in the SDD lifecycle.

## When to Use

- Before tagging a new release version in Git.
- Before publishing a library or package to public/private registries (npm, Crates.io, PyPI, Maven, etc.).
- Before deploying application containers or services to production/staging environments.
- When performing final pre-flight verification after a major release milestone.

## Preconditions & Inputs

- All planned feature tasks implemented and code-reviewed.
- Passing unit and integration test suites.
- Production environment configurations and deployment manifests.

## Discovery Phase

1. **Verify Target Environment & Release Channels**: Confirm release target (Production, Staging, Canary, Package Registry).
2. **Inspect Release Scripts & CI Workflows**: Identify the project's build and publish commands (e.g., `build`, `release`, `docker build`, `publish`).
3. **Check Versioning & Tagging Conventions**: Determine whether Semantic Versioning (SemVer) or CalVer is used.

## Workflow & Method

```mermaid
flowchart TD
    A["Release Candidate / Branch"] --> B["Execute Full Verification Pipeline (Lint/Type/Test/Build)"]
    B --> C["Run Security & Dependency Audit Checks"]
    C --> D["Verify Production Build Artifacts & Bundles"]
    D --> E["Execute Pre-Flight Smoke Tests & Health Checks"]
    E --> F["Verify Changelog, Version Bump & Documentation"]
    F --> G["Sign-off Production Release / Publish"]
```

1. **Execute Full Non-Bypassed Verification**:
   * Run the complete clean pipeline from scratch in a pristine environment:
     `Format Check → Lint → Typecheck → Full Test Suite → Production Build`
   * Ensure zero test skips, zero linter warnings, and zero build errors.
2. **Security & Supply Chain Gating**:
   * Run dependency vulnerability scan (confirm zero high/critical vulnerabilities).
   * Confirm no sensitive secrets, local debug URLs, or `.env` files are bundled into distribution artifacts or Docker images.
3. **Artifact & Asset Verification**:
   * Inspect generated build artifacts (binaries, bundles, wheels, tarballs, Docker images).
   * Confirm asset sizes adhere to performance budgets.
   * Verify license files and notices are bundled.
4. **Pre-Flight Smoke Testing & Health Checks**:
   * Test application startup in production mode.
   * Verify health endpoints (`/health`, `/healthz`, `--version`) respond with HTTP 200 / valid status.
   * Verify database connectivity and required migrations have run.
5. **Release Notes & Documentation Sign-off**:
   * Update `CHANGELOG.md` with version number, release date, added features, bug fixes, and breaking changes.
   * Update version strings across project manifests.

## Outputs & Artifacts

- **Production-Ready Build Artifacts**: Compiled, tested, and validated distribution binaries/packages.
- **Validation Report**: Completed pre-flight checklist and test evidence (using `templates/validation-report.md`).
- **Updated Changelog**: Tagged release notes in `CHANGELOG.md`.

## Safe Actions & Guardrails

- **Never Force Deploy on Broken Tests**: Do not bypass failing CI checks or broken tests to push a release.
- **Fail Closed on Missing Environment Configuration**: Ensure application refuses to boot in production if required secrets are unconfigured.
- **Maintain Rollback Capability**: Always have a verified rollback procedure (previous image tag, rollback migration) ready before deploying.

## Validation & Verification

- Verify the built artifact directly (e.g., run the compiled binary or container image locally in isolated production mode).
- Inspect HTTP health check responses and startup log outputs for errors.

## Failure Handling & Rollback

- If any pre-flight check fails: abort the release immediately, investigate root cause with `.agents/skills/debugging`, apply fix, and re-run the full validation pipeline from step 1.

## Success Criteria

- 100% of automated tests, linters, and typecheckers pass cleanly.
- Production build succeeds without warnings or bloat.
- Health checks return healthy status on container/service startup.
- Changelog and version manifests are accurate and synchronized.
- When the change ships in a container image, the running container was rebuilt from the current files, reports healthy and shows the change before the turn is handed over. An automatic check compares the image with the sources.

## Anti-Patterns & Traps

- **"Works on My Machine"**: Releasing artifacts built in dirty local directories with untracked files.
- **Skipping Build Verification**: Assuming code works in production because tests passed in development mode.
- **Leaking Secrets in Images**: Leaving private keys, credentials, or `.env` files inside production Docker images.
- **Missing Release Notes**: Releasing major versions without documenting breaking changes.

## Lightweight Variant

For small library patch releases:
- Run full test suite, bump patch version in manifest, update CHANGELOG.md, build package, verify artifact.
