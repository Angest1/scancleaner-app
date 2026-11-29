# Validation & Verification Report: [Task / Release Name]

> **Evidence-based verification report recording actual execution outputs and test results.**  
> **Date**: [YYYY-MM-DD HH:MM:SS]  
> **Evaluator / Agent**: [Agent Profile / Model Name]  
> **Target Branch / Commit**: `[commit-sha or branch-name]`

---

## 1. Executive Verification Summary

- **Overall Status**: [ PASSED / FAILED / BLOCKED ]
- **Summary**: [Brief 2-3 sentence summary of verified tasks and final verdict]

---

## 2. Pipeline Execution Results

| Stage | Command Executed | Exit Code | Output Summary | Status |
|---|---|---|---|---|
| **1. Format Check** | `[e.g., cargo fmt --check / pnpm format:check]` | `0` | All files match formatting standard | PASSED |
| **2. Lint / Static Analysis** | `[e.g., cargo clippy / pnpm lint / flake8]` | `0` | Zero warnings, zero errors | PASSED |
| **3. Type Check** | `[e.g., pnpm typecheck / mypy . / tsc]` | `0` | Zero type errors | PASSED |
| **4. Unit Tests** | `[e.g., cargo test --lib / pnpm test:unit]` | `0` | 42 passed, 0 failed, 0 skipped | PASSED |
| **5. Integration Tests** | `[e.g., cargo test --test integration]` | `0` | 18 passed, 0 failed, 0 skipped | PASSED |
| **6. Build / Compile** | `[e.g., cargo build --release / pnpm build]` | `0` | Distribution artifact built successfully | PASSED |
| **7. Security / Dependency Audit** | `[e.g., cargo audit / pnpm audit]` | `0` | Zero high/critical vulnerabilities | PASSED |

---

## 3. Test Coverage & Edge Cases Verified

- [x] **Happy Path**: Verified standard user workflow against specification.
- [x] **Boundary Conditions**: Tested minimum and maximum bounds (empty arrays, max string lengths).
- [x] **Error Handling**: Confirmed rejection of malformed inputs with expected 4xx status codes.
- [x] **Security & Auth**: Verified unauthorized requests receive 401/403 responses.
- [x] **Regression Prevention**: Confirmed newly authored regression test passes.

---

## 4. Raw Output Excerpts (Verifiable Evidence)

```text
[Paste relevant clean command output, test totals, and timestamps here]
Example:
Running 42 tests
test domain::models::tests::test_entity_creation ... ok
test domain::calculator::tests::test_happy_path ... ok
test infrastructure::repo::tests::test_tenant_isolation ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

---

## 5. Blast Radius & Regressions Checked

- **Modified Files**: `[list of modified files]`
- **Unintended Changes Checked**: Verified `git diff` contains zero leftover console logs, temporary debug flags, or unrelated modifications.
- **Backward Compatibility**: Confirmed all existing public contracts remain intact.

---

## 6. Sign-off & Final Verdict

- **Signed Off By**: `[Agent Profile / Engineer Name]`
- **Ready for Merge / Release**: [ YES / NO ]
