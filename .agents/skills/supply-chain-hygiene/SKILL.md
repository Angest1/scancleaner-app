---
name: supply-chain-hygiene
description: Control dependency and build supply-chain risk - lockfiles, vulnerability audits, update automation, install script and release-age controls, CI action pinning, license checks, SBOM and image scanning. Read before adding dependencies, changing CI or package manager settings, or preparing a release.
metadata:
  kind: guardrail
  pack: security
---

# Supply Chain Hygiene Guardrail

## Purpose & Scope

Most code in a modern application is someone else's. This skill adds concrete, automatable controls on top of `dependency-audit`: reproducible installs, known-vulnerability checks, slower trust for brand-new package versions, pinned CI and scanned images.

## Applies When

New or upgraded dependencies, package manager configuration, CI workflows, Dockerfiles, release preparation, Android Gradle changes.

## Controls

| ID | Rule | Sev |
|---|---|---|
| SEC-12.1 | Lockfiles are committed; CI installs with frozen lockfile commands (`pnpm install --frozen-lockfile`, `composer install --no-dev`, `npm ci`) | H |
| SEC-12.2 | Vulnerability audits run in CI and block on high or critical (`pnpm audit`, `composer audit`, OSV-Scanner, `cargo audit`, Gradle dependency check) | H |
| SEC-12.3 | Automated update PRs (Dependabot or Renovate) are enabled with grouped minor and patch updates | M |
| SEC-12.4 | Newly published versions are not adopted immediately (for example a minimum release age of 7 to 14 days) and install scripts are reviewed or disabled for unknown packages | M |
| SEC-12.5 | CI actions and images are pinned by full commit SHA or digest; workflows use least-privilege `permissions` | H |
| SEC-12.6 | New dependencies are justified (`minimal-change`): maintenance status, popularity, license, name-typosquat check | M |
| SEC-12.7 | Licenses are checked against an allowlist in CI (`ip-dmca` owns the policy) | M |
| SEC-12.8 | Container images are scanned (Trivy or Grype), base images are minimal and pinned, and a SBOM (CycloneDX or SPDX) is produced on release | M |
| SEC-12.9 | No runtime loading of scripts from public CDNs without integrity hashes; vendored code has a recorded origin and version | M |
| SEC-12.10 | Build and release credentials are scoped, short-lived and not available to pull-request builds from forks | H |

## Detection

- Check for lockfiles and CI install commands; run the audit tools locally.
- `rg -n "uses: .+@(v?[0-9]|main|master)" .github/workflows` finds unpinned actions.
- `trivy image IMAGE` and `trivy fs .` where available.

## Fix Recipes

- pnpm: `pnpm audit --prod`, `minimumReleaseAge` setting in `pnpm-workspace.yaml` or `.npmrc` equivalent (check the installed pnpm version), `ignore-scripts=true` for CI installs that do not need scripts.
- Renovate: `"minimumReleaseAge": "7 days"` and grouping rules.
- Pin actions with a tool such as `pinact` or by hand; keep a comment with the version tag.
- Add `trivy` and `osv-scanner` jobs; fail on high.

## Verification

- CI is green with frozen installs; audit output attached to the release report.
- A deliberately unpinned action is flagged by a check.
- SBOM artifact is produced.

## Anti-Patterns & Traps

- `npm install` in CI that rewrites lockfiles silently.
- Ignoring audit output "because dev dependencies".
- Auto-merging major updates without tests.

## Remediation Prompt

`prompts/remediation/25-supply-chain.md`
