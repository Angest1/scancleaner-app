---
name: project-discovery
description: Discover the project stack, build tools, package managers, test runners, folder structure, and existing conventions before touching code. Read when exploring a new or unfamiliar repository.
---

# Project Discovery Skill

## Purpose & Scope

Establish complete situational awareness of any repository without making assumptions. This skill guides the agent to systematically identify the language(s), runtimes, frameworks, dependency managers, build commands, test suites, linters, code formatting tools, and architectural conventions present in the workspace.

## When to Use

- When opening or interacting with a repository for the first time.
- When an existing project has no documentation or incomplete setup instructions.
- When onboarding onto a subproject, package, or microservice within a larger mono-repo.
- Before executing builds, tests, or code modifications to ensure native project tooling is respected.

## Preconditions & Inputs

- Read access to the workspace root directory.
- Ability to list files and inspect configuration/manifest files.
- Command execution capability for standard non-destructive inspection commands (e.g., checking tool versions).

## Discovery Phase

Perform non-destructive inspection of the root directory and key subdirectories to classify the project:

### 1. Identify Project Manifests & Build Tools
Search for root and subpackage configuration files:
- **Rust**: `Cargo.toml`, `Cargo.lock`
- **Python**: `pyproject.toml`, `setup.py`, `setup.cfg`, `requirements.txt`, `Pipfile`, `poetry.lock`
- **TypeScript / JavaScript**: `package.json`, `pnpm-workspace.yaml`, `lerna.json`, `turbo.json`, `tsconfig.json`
- **Go**: `go.mod`, `go.sum`
- **Java / Kotlin**: `pom.xml`, `build.gradle`, `build.gradle.kts`, `settings.gradle`
- **C# / .NET**: `*.sln`, `*.csproj`, `global.json`, `Directory.Build.props`
- **C / C++**: `CMakeLists.txt`, `Makefile`, `meson.build`
- **Mobile**: `Podfile`, `build.gradle`, `pubspec.yaml` (Flutter), `project.pbxproj`

### 2. Identify Package Managers & Lockfiles
Verify which lockfile is present to prevent package manager collisions:
- Prefer the tool corresponding to the active lockfile (e.g., if `pnpm-lock.yaml` is present, use `pnpm`; if `poetry.lock` is present, use `poetry`; if `Cargo.lock` is present, use `cargo`).

### 3. Detect Verification Commands
Inspect the detected manifest or configuration to discover exact script targets:
- **Format**: discover formatting command (e.g., `fmt`, `format`, `prettier`, `black`, `rustfmt`).
- **Lint**: discover linting command (e.g., `lint`, `check`, `clippy`, `flake8`, `eslint`, `golangci-lint`).
- **Type Check**: discover static typing tool (e.g., `typecheck`, `tsc`, `mypy`, `pyright`).
- **Test**: discover test runners (e.g., `test`, `pytest`, `cargo test`, `go test`, `dotnet test`).
- **Build**: discover compiler or packager (e.g., `build`, `compile`, `cargo build`, `turbo build`).

### 4. Detect Directory & Layer Organization
Identify the structural topology:
- Monorepo vs. Monolith vs. Polyrepo
- Source directories (e.g., `src/`, `lib/`, `app/`, `packages/`, `internal/`, `cmd/`)
- Test directories (e.g., `tests/`, `spec/`, `__tests__/`, `test/`)
- Documentation directories (e.g., `docs/`, `doc/`, `specs/`, `decisions/`)
- Living skills or agent rules (e.g., `AGENTS.md`, `.agents/skills/`, `.cursorrules`, `.claude/`)

## Workflow & Method

```mermaid
flowchart TD
    A["List Root Directory"] --> B["Inspect Manifest Files"]
    B --> C["Detect Language, Runtime & Package Manager"]
    C --> D["Discover Native Scripts (Format, Lint, Test, Build)"]
    D --> E["Identify Architectural Boundaries & Entry Points"]
    E --> F["Generate/Update Project Context Artifact"]
```

1. **Scan Directory Structure**: Inspect root directory layout, top-level directories, and hidden config files.
2. **Examine Manifests & Scripts**: Open the detected package/project manifests. Note all declared scripts, dependency ranges, and engine requirements.
3. **Inspect Existing Guidelines**: Read `AGENTS.md`, `README.md`, `CONTRIBUTING.md`, or architecture documentation to identify project-specific invariants.
4. **Determine Entry Points**: Locate application entry points (e.g., `main.*`, `index.*`, `server.*`, `App.*`, `lib.*`).
5. **Formulate Verification Matrix**: Document the verified sequence of commands for `format → lint → typecheck → test → build`.

## Outputs & Artifacts

- **Project Context Document**: Populate or update `project-context.md` (using `templates/project-context.md`).
- **Verified Script Matrix**: A documented table of valid verification commands native to the project.

## Safe Actions & Guardrails

- **Do Not Modify Files During Discovery**: Discovery is strictly a read-only investigation.
- **Do Not Execute Destructive Commands**: Never run database resets, migration rollbacks, or clean scripts that delete uncommitted work during discovery.
- **Do Not Install Unverified Tools**: Avoid running global package installations (`npm install -g`, `pip install --user`) without explicit user intent.

## Validation & Verification

- Run read-only dry runs or non-mutating status checks (e.g., `--version`, `--help`, `git status`, check syntax) to confirm tooling is available in the shell path.
- Confirm all identified paths in `project-context.md` exist and are accessible.

## Failure Handling & Rollback

- If a manifest is missing or ambiguous: search for alternative build files (e.g., `Makefile`, Dockerfiles, CI scripts in `.github/workflows/`).
- If required toolchains are missing in the local environment: document the missing dependencies clearly and request installation or configuration details from the user.

## Success Criteria

- Complete understanding of the language, framework, package manager, and layout.
- Exact commands for formatting, linting, typechecking, testing, and building are identified.
- Architectural patterns and layer conventions are cataloged without guessing.

## Anti-Patterns & Traps

- **Assuming npm/JavaScript by Default**: Never run `npm` or `node` in a Python, Rust, Go, or .NET repository.
- **Guessing Test Runners**: Never invoke a test framework (e.g., `jest`, `pytest`) before confirming it is declared in the project configuration.
- **Ignoring Existing Lockfiles**: Overwriting `pnpm-lock.yaml` with `package-lock.json` or vice versa.
- **Skipping Inspection**: Attempting to edit source files immediately without discovering the build/test cycle.

## Lightweight Variant

For small single-file changes in an already familiar repository:
- Quick check of the nearest `package.json` / `Cargo.toml` / `pyproject.toml` to confirm current script targets.
- Proceed directly to task implementation.
