#!/usr/bin/env bash
# Fail-to-pass proof for a change set. A test that passes with and without the production change verifies nothing about it.
# Dependency-free (bash, git, cp, cmp). Run from the repository root with the change set in the working tree (staged, unstaged or untracked).
#
# Usage:
#   red-green.sh --cmd "<test command>" [--base REF] [--tests "glob ..."] [--keep "glob ..."] [--dry-run]
#
# What it does:
#   1. Classifies changed files into tests (names like *.test.*, *.spec.*, test_*, *_test.*, *Test.*, *.bats, files under tests/ or spec/; add more with --tests "glob ...") and production files.
#      Docs and lockfiles are left alone (extend with --keep "pattern ...").
#   2. Backs up the production changes, reverts them to REF (default HEAD) while KEEPING the tests, and runs the command: it must FAIL (red).
#   3. Restores the production changes (verified byte for byte) and runs the command again: it must PASS (green).
# Verdicts: PASS (fail-to-pass proven) | FAIL (tests pass without the change, or fail with it) | 3 nothing to prove.
# Caches keyed by mtime (bytecode, build caches) are protected: restored files get a fresh mtime and Python bytecode is not written.
# Read the red output: the failure should be an assertion about the new behavior, not only an import or compile error.
# Exit codes: 0 proven, 1 not proven, 2 usage or safety error, 3 nothing to prove.
set -u

CMD=""; BASE="HEAD"; KEEP_EXTRA=""; TESTS_EXTRA=""; DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --cmd) CMD="$2"; shift 2 ;;
    --base) BASE="$2"; shift 2 ;;
    --keep) KEEP_EXTRA="$2"; shift 2 ;;
    --tests) TESTS_EXTRA="$2"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "unknown option: $1"; exit 2 ;;
  esac
done
[ -n "$CMD" ] || { echo "--cmd is required"; exit 2; }
git rev-parse --git-dir >/dev/null 2>&1 || { echo "not a git repository"; exit 2; }
cd "$(git rev-parse --show-toplevel)" || exit 2

is_test() {
  local f="$1" b="${1##*/}"
  for p in $TESTS_EXTRA; do case "$f" in $p) return 0 ;; esac; done
  case "$f" in
    */__tests__/*|*/tests/*|*/test/*|*/spec/*|*/specs/*|tests/*|test/*|spec/*|specs/*) return 0 ;;
  esac
  case "$b" in
    *.test.*|*.spec.*|*.tests.*|test_*|test-*|*_test.*|*-test.*|*_spec.*|*Test.*|*Tests.*|*Spec.*|*.bats|*.t) return 0 ;;
  esac
  return 1
}
is_neutral() {
  case "$1" in
    *.md|docs/*|*.lock|package-lock.json|pnpm-lock.yaml|yarn.lock|composer.lock|Cargo.lock|go.sum|.agents/*|.github/*|CHANGELOG*|LICENSE*) return 0 ;;
  esac
  for p in $KEEP_EXTRA; do case "$1" in $p) return 0 ;; esac; done
  return 1
}

CHANGED=$({ git diff --name-only "$BASE" 2>/dev/null; git ls-files --others --exclude-standard; } | sort -u | sed '/^$/d')
[ -z "$CHANGED" ] && { echo "no changes found relative to $BASE: nothing to prove"; exit 3; }

TESTS=(); PROD=()
while IFS= read -r f; do
  if is_test "$f"; then TESTS+=("$f"); elif is_neutral "$f"; then :; else PROD+=("$f"); fi
done <<< "$CHANGED"

echo "== red-green: base=$BASE"
echo "test files (kept):        ${#TESTS[@]}"; for f in "${TESTS[@]}"; do echo "  T $f"; done
echo "production files (reverted for the red run): ${#PROD[@]}"; for f in "${PROD[@]}"; do echo "  P $f"; done
[ "${#TESTS[@]}" -eq 0 ] && { echo "[NOTHING] no test files changed: add or change tests that verify the new behavior"; exit 3; }
[ "${#PROD[@]}" -eq 0 ] && { echo "[NOTHING] no production change found: tests added for existing behavior cannot be proven this way; use a manual single-fault check (see the test-integrity skill)"; exit 3; }
[ "$DRY" -eq 1 ] && { echo "dry run: no files touched"; exit 0; }

BK=$(mktemp -d "${TMPDIR:-/tmp}/redgreen.XXXXXX")
DELETED=(); NEWFILES=()
for f in "${PROD[@]}"; do
  if [ -e "$f" ]; then mkdir -p "$BK/$(dirname "$f")"; cp -p "$f" "$BK/$f"; else DELETED+=("$f"); fi
  git cat-file -e "$BASE:$f" 2>/dev/null || NEWFILES+=("$f")
done

restore() {
  local bad=0
  for f in "${PROD[@]}"; do
    if [ -e "$BK/$f" ]; then mkdir -p "$(dirname "$f")"; cp -p "$BK/$f" "$f"; touch "$f"; cmp -s "$BK/$f" "$f" || bad=1
    else rm -f "$f"; fi
  done
  if [ "$bad" -eq 1 ]; then echo "[SAFETY] restore verification FAILED; your changes are backed up in $BK"; else rm -rf "$BK"; fi
}
trap 'restore' EXIT INT TERM

# red state: production files at BASE (or removed when they do not exist at BASE), tests untouched
for f in "${PROD[@]}"; do
  if git cat-file -e "$BASE:$f" 2>/dev/null; then git show "$BASE:$f" > "$f"; else rm -f "$f"; fi
done

echo; echo "== RED run (production change removed, tests kept): $CMD"
RED_OUT=$(PYTHONDONTWRITEBYTECODE=1 bash -c "$CMD" 2>&1); RED_RC=$?
echo "$RED_OUT" | tail -n 15
echo "red exit code: $RED_RC"

sleep 1.1   # restored files must get a different mtime than the red-state files (tool caches are keyed by mtime)
restore; trap - EXIT INT TERM
echo; echo "== GREEN run (production change restored): $CMD"
GREEN_OUT=$(PYTHONDONTWRITEBYTECODE=1 bash -c "$CMD" 2>&1); GREEN_RC=$?
echo "$GREEN_OUT" | tail -n 8
echo "green exit code: $GREEN_RC"

echo
if [ "$RED_RC" -ne 0 ] && [ "$GREEN_RC" -eq 0 ]; then
  echo "$RED_OUT" | grep -qiE 'ImportError|ModuleNotFound|Cannot find module|cannot find symbol|SyntaxError|undefined (function|method)|Class .* not found|compilation (error|failed)|could not compile|no such file' && echo "[NOTE] the red failure looks like an import or compile error: prove the behavior too (an assertion should fail once the symbol exists)"
  echo "[PASS] fail-to-pass proven: the tests fail without the production change and pass with it"; exit 0
elif [ "$RED_RC" -eq 0 ]; then
  echo "[FAIL] the tests PASS without the production change: they do not verify it (vacuous, tautological or testing something else)"; exit 1
else
  echo "[FAIL] the tests fail even with the production change in place (red=$RED_RC green=$GREEN_RC)"; exit 1
fi
