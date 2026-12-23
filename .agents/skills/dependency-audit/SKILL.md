---
name: dependency-audit
description: Evaluate third-party dependencies, supply chain risks, license compliance, version pinning, and vulnerability advisories. Read before adding new packages or updating dependencies.
---

# Dependency Audit & Supply Chain Security Skill

## Purpose & Scope

Govern the introduction, evaluation, maintenance, and security auditing of external third-party dependencies. This skill prevents supply chain attacks, license incompatibilities, dependency bloat, and unmaintained package vulnerabilities.

## When to Use

- When considering adding a new library, package, or crate to the project.
- When performing periodic dependency updates and vulnerability scans.
- When reviewing pull requests that modify lockfiles (`Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `poetry.lock`, `go.sum`).
- When auditing license compliance for open-source distribution or enterprise release.

## Preconditions & Inputs

- Project manifests and lockfiles (identified via `.agents/skills/project-discovery`).
- Package manager security tools available in the environment.

## Discovery Phase

1. **Inspect Declared Manifests**: Review direct dependencies vs. transitive dependencies in project manifests.
2. **Detect Audit Tooling**: Identify native auditing commands:
   * *Rust*: `cargo audit`, `cargo deny`
   * *Python*: `pip-audit`, `safety`
   * *Node/TS*: `pnpm audit`, `npm audit`, `yarn audit`
   * *Go*: `govulncheck`
   * *Java/.NET*: `dependency-check`, `dotnet list package --vulnerable`

## Workflow & Method

```mermaid
flowchart TD
    A["Proposed Dependency Need"] --> B["Evaluate Native / Existing Alternatives"]
    B --> C["Assess Package Health & Maintenance Activity"]
    C --> D["Verify License Compatibility (MIT, Apache, BSD, etc.)"]
    D --> E["Scan for Known CVEs / Vulnerabilities"]
    E --> F["Pin Exact Version & Update Lockfile"]
    F --> G["Run Full Build & Test Suite to Validate"]
```

1. **Apply the Dependency Evaluation Gate**:
   * *Question 1*: Does the standard library or runtime platform already provide this capability?
   * *Question 2*: Does an existing dependency in the project already solve this problem?
   * *Question 3*: Is the package actively maintained (recent releases, responsive maintainers, strong community adoption)?
   * *Question 4*: What is the transitive dependency weight (number of indirect sub-dependencies introduced)?
2. **Verify License Compatibility**:
   * Ensure the license is compatible with the project's license:
     * Permissive (MIT, Apache 2.0, BSD-2/3-Clause, ISC): Generally safe for commercial and open-source projects.
     * Copyleft (GPL, AGPL, LGPL): Must be evaluated carefully to prevent unintended licensing obligations.
     * Proprietary / Unlicensed: Prohibited without explicit legal review.
3. **Execute Vulnerability Scanning**:
   * Run the project's native security audit tool in the foreground.
   * Review High and Critical severity advisories; evaluate fix paths or replacement packages.
4. **Enforce Lockfile Pinning**:
   * Never commit manifest changes without updating and committing the corresponding lockfile.
   * Ensure deterministic builds across development, CI, and production environments.

## Outputs & Artifacts

- **Updated Manifests and Lockfiles**: Cleanly pinned dependencies.
- **Dependency Audit Report**: Log of scanned packages, identified CVEs, and resolution notes.

## Safe Actions & Guardrails

- **Do Not Install Bloatware**: Avoid adding 50 MB libraries for trivial helper functions that can be implemented in 10 lines of clean code.
- **Do Not Ignore Audit Failures**: Never bypass CI audit checks with `--force` or unreviewed ignore flags without documented rationale.
- **Isolate Dependencies to Required Layers**: Do not import backend-only libraries into frontend bundles or vice versa.

## Validation & Verification

- Run the native dependency audit tool and confirm zero high/critical vulnerabilities.
- Run the full build and automated test suite to confirm no runtime or compilation incompatibilities.

## Failure Handling & Rollback

- If a dependency introduces breaking changes or vulnerabilities: roll back the manifest and lockfile changes (e.g., `git restore <manifest> <lockfile>`, after confirming their diff contains only this dependency change) and search for a secure patched version or alternative library.

## Success Criteria

- New dependency solves a real problem that cannot be trivially implemented in-house.
- Package has a compatible open-source license and active maintenance.
- Zero high/critical CVEs reported by vulnerability scanners.
- Lockfiles updated and builds remain 100% deterministic.

## Anti-Patterns & Traps

- **Dependency Sprawl**: Adding heavy dependencies for simple utility functions (e.g., `is-even`, `left-pad`).
- **Unpinned Transitive Dependencies**: Using wide wildcard ranges (`*`, `^99.0.0`) in production systems.
- **Mismatched Lockfiles**: Modifying the package manifest without updating the lockfile.
- **Ignoring Copyleft Obligations**: Unknowingly embedding AGPL dependencies into proprietary closed-source distributions.

## Lightweight Variant

For simple patch/minor dependency updates:
- Update single version string, update lockfile, run test suite and audit command, verify clean.
