#!/usr/bin/env bash
# Independent verification of a phase delivery in an isolated worktree (TST-01.19, TST-01.20, OPS-04.18).
# Dependency-free (bash, git, cp, cmp). Run from the main checkout, where the phase's files are.
#
# Usage:
#   verify-phase.sh --base REF --worktree DIR --files LIST --test "<cmd>" [--fmt "<cmd>"] [--lint "<cmd>"]
#                   [--migrations DIR] [--log FILE]
#
#   --files LIST   text file with one repository-relative path per line (the phase's write set as delivered;
#                  for example `git status --short --untracked-files=all` filtered to the phase).
#   --migrations   folder of database migrations (default: migrations). A listed migration that already
#                  exists at REF with other content is reported: applied migrations are never edited.
#
# What it does:
#   1. Resets DIR (a worktree of this repository, created with `git worktree add --detach DIR REF` if missing)
#      to REF: tracked files restored, untracked files removed except build output (target/, node_modules/).
#   2. Copies every listed file on top and checks each copy byte for byte.
#   3. Runs --fmt, --lint and --test, then `.agents/audit/red-green.sh --base REF --cmd "<test>"` inside DIR.
#   4. Prints one line per step and a final verdict. Exit 0 only if every step passed.
set -u
BASE="" WT="" LIST="" TEST="" FMT="" LINT="" MIG="migrations" LOG=""
while [ $# -gt 0 ]; do
  case "$1" in
    --base) BASE="$2"; shift 2 ;;
    --worktree) WT="$2"; shift 2 ;;
    --files) LIST="$2"; shift 2 ;;
    --test) TEST="$2"; shift 2 ;;
    --fmt) FMT="$2"; shift 2 ;;
    --lint) LINT="$2"; shift 2 ;;
    --migrations) MIG="$2"; shift 2 ;;
    --log) LOG="$2"; shift 2 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1"; exit 2 ;;
  esac
done
[ -n "$BASE" ] && [ -n "$WT" ] && [ -n "$LIST" ] && [ -n "$TEST" ] || { echo "--base, --worktree, --files and --test are required"; exit 2; }
[ -f "$LIST" ] || { echo "file list not found: $LIST"; exit 2; }
ROOT="$(git rev-parse --show-toplevel)" || exit 2
cd "$ROOT" || exit 2
git rev-parse --verify -q "$BASE^{commit}" >/dev/null || { echo "unknown base: $BASE"; exit 2; }
[ -n "$LOG" ] || LOG="$WT.verify.log"

if [ ! -d "$WT" ]; then
  git worktree add --detach "$WT" "$BASE" >/dev/null || { echo "could not create worktree $WT"; exit 2; }
fi
# Safety: only reset a directory that git lists as one of this repository's worktrees, never the main checkout.
WT_ABS="$(cd "$WT" && pwd -P)"
git worktree list --porcelain | sed -n 's/^worktree //p' | while read -r w; do [ "$(cd "$w" 2>/dev/null && pwd -P)" = "$WT_ABS" ] && echo yes; done | grep -q yes \
  || { echo "refusing: $WT is not a worktree of this repository"; exit 2; }
[ "$WT_ABS" != "$(pwd -P)" ] || { echo "refusing: $WT is the main checkout"; exit 2; }

status=0
step() { printf '%-12s %s\n' "$1" "$2"; }
git -C "$WT" checkout -q -- . && git -C "$WT" clean -fdq -e target/ -e node_modules/ \
  && git -C "$WT" checkout -q --detach "$BASE" || { step reset FAIL; exit 1; }
step reset "ok ($BASE)"

copied=0 diffs=0
while IFS= read -r f || [ -n "$f" ]; do
  f="${f%$'\r'}"; [ -n "$f" ] || continue
  [ -e "$f" ] || { step copy "missing in checkout: $f"; diffs=$((diffs + 1)); continue; }
  mkdir -p "$WT/$(dirname "$f")" && cp "$f" "$WT/$f" && cmp -s "$f" "$WT/$f" || { diffs=$((diffs + 1)); continue; }
  copied=$((copied + 1))
  case "$f" in
    "$MIG"/*)
      # hash-object --path applies the same line-ending filters as a commit, so CRLF checkouts do not warn.
      if git cat-file -e "$BASE:$f" 2>/dev/null && [ "$(git rev-parse "$BASE:$f")" != "$(git hash-object --path="$f" "$f")" ]; then
        step migration "WARN $f exists at $BASE with other content: applied migrations are never edited (OPS-04.18)"; status=1
      fi ;;
  esac
done < "$LIST"
[ "$diffs" -eq 0 ] && step copy "ok ($copied files)" || { step copy "FAIL ($diffs files)"; exit 1; }

: > "$LOG"
run() {
  local name="$1" cmd="$2"
  [ -n "$cmd" ] || return 0
  echo "== $name: $cmd" >> "$LOG"
  if (cd "$WT" && bash -c "$cmd") >> "$LOG" 2>&1; then step "$name" ok; else step "$name" "FAIL (see $LOG)"; status=1; fi
}
run fmt "$FMT"
run lint "$LINT"
run test "$TEST"
echo "== red-green" >> "$LOG"
if (cd "$WT" && bash .agents/audit/red-green.sh --base "$BASE" --cmd "$TEST") >> "$LOG" 2>&1; then
  step red-green "PASS (read the red output: a compile-only red needs targeted mutations, TST-01.21)"
else
  step red-green "FAIL (see $LOG)"; status=1
fi
[ "$status" -eq 0 ] && echo "VERDICT ok" || echo "VERDICT not ok"
exit "$status"
