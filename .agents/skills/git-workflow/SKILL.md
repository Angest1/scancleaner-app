---
name: git-workflow
description: Enforce atomic commits, conventional commit messages, clean branch strategies, merge conflict resolution, and safe rebase rules. Read when staging, committing, branching, or resolving git conflicts.
---

# Git Workflow & Commit Discipline Skill

## Purpose & Scope

Maintain a clean, navigable, bisectable, and professional version control history. This skill guides branch management, atomic commits, conventional commit formatting, pull request preparation, and safe conflict resolution.

## When to Use

- When staging and committing code modifications.
- When creating feature branches, bugfix branches, or release branches.
- When formatting commit messages following standard conventions.
- When resolving merge conflicts or rebasing branches against upstream.

## Preconditions & Inputs

- Git repository initialized with a working directory (`git status`).
- Modified, created, or deleted files ready for staging.
- Clear understanding of the specific feature or bug being addressed.

## Discovery Phase

1. **Check Git Status**: Inspect tracked vs untracked files (`git status -s`).
2. **Review Unstaged Diffs**: Run `git diff` to verify only intended changes are present.
3. **Inspect Recent Log & Conventions**: Check recent commits (`git log -n 5 --oneline`) to match repository commit conventions.

## Workflow & Method

```mermaid
flowchart TD
    A["Inspect Working Directory (git status / git diff)"] --> B["Stage Cohesive File Sets (git add)"]
    B --> C["Format Conventional Commit Message"]
    C --> D["Verify Commit Atomicity (One Logical Change)"]
    D --> E["Commit Changes (git commit)"]
    E --> F["Verify Git History & Branch Cleanliness (git log)"]
```

1. **Practice Atomic Commits**:
   * A commit must represent exactly **one logical change** (e.g., adding a specific domain entity, fixing a specific bug, updating a migration).
   * Never combine multiple unrelated features, bug fixes, or massive reformatting into a single commit.
   * Every commit should leave the codebase in a compilable, passing state (bisectable history).
2. **Apply Conventional Commits Formatting** (default when the repository history shows no other convention; an existing project convention always wins):
   * Format: `<type>(<optional scope>): <imperative description>`
   * **Types**:
     * `feat`: A new user-facing or system feature.
     * `fix`: A bug fix.
     * `docs`: Documentation only changes.
     * `style`: Changes that do not affect the meaning of the code (whitespace, formatting).
     * `refactor`: A code change that neither fixes a bug nor adds a feature.
     * `perf`: A code change that improves performance.
     * `test`: Adding missing tests or correcting existing tests.
     * `chore`: Maintenance tasks, dependency updates, build configuration changes.
   * **Examples**:
     * `feat(auth): implement token revocation on logout`
     * `fix(routing): prevent division by zero in cost matrix calculation`
     * `docs(readme): add docker quickstart guide`
     * `test(user): add unit tests for password hashing policy`
3. **Branch Strategy** (follow the repository's existing naming and flow when one is in use; otherwise):
   * `main` / `master`: Stable, production-ready branch.
   * `feature/<name>`: Feature branches created from main.
   * `fix/<name>`: Bugfix branches.
   * Keep branches short-lived and focused.
4. **Safe Conflict Resolution**:
   * When resolving conflicts during rebase or merge: inspect both sides carefully.
   * Never blindly choose "ours" or "theirs" without understanding the intent of both changes.
   * Re-run tests immediately after resolving conflicts to verify functionality.

## Outputs & Artifacts

- **Clean Git Commits**: Descriptive, atomic commits in repository history.
- **Bisectable History**: History where `git bisect` can reliably pinpoint regressions.

## Safe Actions & Guardrails

- **Never Commit Secrets or Local Env Files**: Ensure `.env`, credentials, and keys are in `.gitignore`.
- **Avoid Destructive Force Pushes on Shared Branches**: Never run `git push --force` on `main` or shared collaboration branches.
- **Never Rewrite Published History**: Rebase, amend, or squash only commits that exist solely on your local branch. Once pushed to a branch others use, correct with a new commit or `git revert`.
- **Never Bypass Hooks or Signing**: Do not skip commit hooks or signature checks to get a commit through; fix the cause.
- **Do Not Stage Unrelated Changes**: Use `git add <file>` specifically rather than indiscriminately staging everything with `git add .` if unrelated files are present.

## Validation & Verification

- Run `git log -n 1 -p` to verify the commit contains exactly the intended diff.
- Run the project test suite after committing/rebasing to ensure the repository remains healthy.

## Failure Handling & Rollback

- To unstage accidentally staged files: `git restore --staged <file>`.
- To discard uncommitted local changes: `git restore <file>`. This is irreversible: inspect `git diff <file>` first and never discard changes you did not author without the user's confirmation.
- To amend the last commit message or files: `git commit --amend`, only while the commit has not been pushed.
- To safely undo a pushed commit: `git revert <commit-hash>`.

## Success Criteria

- Commit history is linear, clean, and tells a clear story.
- Every commit passes tests and adheres to Conventional Commits.
- No temporary files, binaries, or secrets accidentally committed.

## Anti-Patterns & Traps

- **Mega-Commits**: Committing 50 files with the message "WIP" or "Update code".
- **Broken Intermediate Commits**: Making a commit that does not compile, breaking `git bisect`.
- **Committing Sensitive Artifacts**: Committing `.env` or IDE configuration files.
- **Destructive Force Pushing**: Overwriting colleagues' work on shared branches.

## Lightweight Variant

For single quick fixes:
- `git add <file>`, `git commit -m "fix(module): concise explanation"`.
