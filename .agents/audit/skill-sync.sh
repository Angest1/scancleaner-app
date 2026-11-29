#!/usr/bin/env bash
# Keeps project skills (overlays, metadata kind: project) honest. Dependency-free (bash, grep, awk, find; git for `changed`).
# Run from the repository root.
#
# Usage:
#   skill-sync.sh changed [--staged | --base REF] [--strict]   project skills that may be stale for the current changes
#   skill-sync.sh refs [--strict]                              paths named by project skills must exist
#   skill-sync.sh lint [skill ...] [--strict]                  structure and control coverage of project skills
#   skill-sync.sh coverage [skill ...]                         control coverage counts per project skill
#
# A project skill names the code it documents in its `## Files` section (and backticked paths in its description).
# `changed` maps changed files to those skills. A skill counts as handled when it was edited in the same change set,
# or acknowledged with SKILL_SYNC_ACK=name[,name] or a commit trailer `Skill-Sync: name (reason)` (with --base).
# Override the skills directory with SKILLS_DIR. Exit code 1 on errors, or on warnings with --strict.
set -u

MODE="${1:-}"; shift || true
SKILLS_DIR="${SKILLS_DIR:-.agents/skills}"
STRICT=0; STAGED=0; BASE=""; NAMES=()
while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1 ;;
    --staged) STAGED=1 ;;
    --base) BASE="$2"; shift ;;
    *) NAMES+=("$1") ;;
  esac
  shift
done

ERR=0; WARN=0
err()  { ERR=$((ERR + 1));  printf '[ERROR] %s\n' "$*"; }
warn() { WARN=$((WARN + 1)); printf '[WARN]  %s\n' "$*"; }
info() { printf '[INFO]  %s\n' "$*"; }
ok()   { printf '[OK]    %s\n' "$*"; }

[ -d "$SKILLS_DIR" ] || { echo "skills directory not found: $SKILLS_DIR"; exit 2; }

is_project() { grep -qx '  kind: project' "$1" 2>/dev/null; }
project_skills() { # prints skill names, filtered by NAMES when given
  for d in "$SKILLS_DIR"/*/; do
    n=$(basename "$d"); f="$d""SKILL.md"
    [ -f "$f" ] && is_project "$f" || continue
    if [ "${#NAMES[@]}" -gt 0 ]; then local keep=0; for x in "${NAMES[@]}"; do [ "$x" = "$n" ] && keep=1; done; [ "$keep" -eq 1 ] || continue; fi
    echo "$n"
  done
}
fm() { awk -v k="$2" 'NR==1&&$0=="---"{f=1;next} f&&$0=="---"{exit} f{ if (match($0,"^[ ]*" k ":[ ]*")) {print substr($0,RLENGTH+1); exit} }' "$1"; }
section() { awk -v h="## $2" 'BEGIN{IGNORECASE=1} $0==h{f=1;next} /^## /{f=0} f' "$1"; }
has_section() { grep -qiE "^## $2\$" "$1"; }

looks_like_path() { # $1 token
  case "$1" in /*|http*|www.*|*" "*|"") return 1 ;; esac
  case "$1" in */*) return 0 ;; esac
  echo "$1" | grep -qE '\.(ts|tsx|js|jsx|mjs|cjs|php|py|rb|go|rs|kt|kts|java|cs|swift|md|json|yml|yaml|toml|sh|css|scss|html|xml|sql|vue|svelte|conf|gradle|twig)$'
}
backticked() { grep -oE '`[^`]+`' | tr -d '`'; }
clean() { sed -E 's/[.,;:)]+$//'; }

files_paths() { # paths named in the Files section: first word of fenced lines + backticked tokens
  local f="$1"
  section "$f" "Files" | awk '/^```/{c=!c;next} c&&NF{print $1}' | clean | while IFS= read -r t; do looks_like_path "$t" && echo "$t"; done
  section "$f" "Files" | backticked | clean | while IFS= read -r t; do looks_like_path "$t" && echo "$t"; done
}
desc_paths() { fm "$1" description | backticked | clean | while IFS= read -r t; do looks_like_path "$t" && echo "$t"; done; }
evidence_paths() { section "$1" "Control coverage" | grep -E '^\|' | awk -F'|' '{print $4}' | backticked | clean | while IFS= read -r t; do looks_like_path "$t" && echo "$t"; done; }

matches() { # matches <file> <token>
  local f="$1" t="$2"
  case "$t" in
    */) [[ "$f" == "$t"* ]] ;;
    *\**) [[ "$f" == $t ]] ;;
    */*) [ "$f" = "$t" ] || [[ "$f" == "$t"/* ]] ;;
    *) [ "${f##*/}" = "$t" ] ;;
  esac
}
exists() { # exists <token>
  local t="$1"
  case "$t" in
    *\**) compgen -G "$t" >/dev/null ;;
    */*) [ -e "$t" ] ;;
    *) [ -n "$(find . -name "$t" -not -path './node_modules/*' -not -path './.git/*' -not -path './vendor/*' 2>/dev/null | head -1)" ] ;;
  esac
}

base_controls() { # ids of an extended base skill
  local f="$SKILLS_DIR/$1/SKILL.md"; [ -f "$f" ] || return 1
  section "$f" "Controls" | grep -E '^\| [A-Z]{2,4}-[0-9]{2}\.[0-9]+ \|' | awk -F'|' '{gsub(/ /,"",$2); print $2}'
}
extends_list() { fm "$1" extends | tr ',' '\n' | sed -E 's/^[ ]+|[ ]+$//g' | sed '/^$/d'; }
coverage_rows() { # id|status|evidence|notes
  section "$1" "Control coverage" | grep -E '^\|[[:space:]]*[A-Z]{2,4}-[0-9]{2}\.[0-9]+[[:space:]]*\|' | awk -F'|' '{for(i=2;i<=5;i++){gsub(/^[ \t]+|[ \t]+$/,"",$i)} print $2"|"$3"|"$4"|"$5}'
}

# ---------------------------------------------------------------- changed
cmd_changed() {
  git rev-parse --git-dir >/dev/null 2>&1 || { echo "not a git repository"; exit 2; }
  if [ -n "$BASE" ]; then CH=$(git diff --name-only "$BASE" 2>/dev/null)
  elif [ "$STAGED" -eq 1 ]; then CH=$(git diff --cached --name-only)
  else CH=$({ git diff --name-only HEAD 2>/dev/null; git ls-files --others --exclude-standard; } | sort -u); fi
  CH=$(echo "$CH" | sed '/^$/d')
  [ -z "$CH" ] && { echo "no changed files"; return 0; }
  ACK=",${SKILL_SYNC_ACK:-},"
  if [ -n "$BASE" ]; then
    for n in $(git log "$BASE"..HEAD --format=%B 2>/dev/null | grep -E '^Skill-Sync:' | sed -E 's/^Skill-Sync:[ ]*//' | sed -E 's/\(.*//' | tr ',' ' '); do ACK="$ACK$n,"; done
  fi
  MAPPED=$(mktemp); trap 'rm -f "$MAPPED"' EXIT
  found=0
  for n in $(project_skills); do
    found=1; f="$SKILLS_DIR/$n/SKILL.md"
    toks=$( { files_paths "$f"; desc_paths "$f"; } | sort -u)
    hit=""
    while IFS= read -r file; do
      [ -z "$file" ] && continue
      case "$file" in "$SKILLS_DIR/$n/"*) continue ;; esac
      for t in $toks; do if matches "$file" "$t"; then hit="$hit$file "; echo "$file" >> "$MAPPED"; break; fi; done
    done <<< "$CH"
    [ -z "$hit" ] && continue
    cnt=$(echo $hit | wc -w)
    if echo "$CH" | grep -q "^$SKILLS_DIR/$n/"; then ok "$n: $cnt changed file(s) in its scope, skill updated in the same change"
    elif echo "$ACK" | grep -q ",$n,"; then ok "$n: $cnt changed file(s) in its scope, acknowledged (no skill change needed)"
    else
      WARN=$((WARN + 1)); printf '[STALE?] %s: %s changed file(s) in its scope but the skill was not updated: %s\n' "$n" "$cnt" "$(echo $hit | cut -c1-160)"
      echo "         -> update .agents/skills/$n/SKILL.md, or acknowledge: SKILL_SYNC_ACK=$n or commit trailer 'Skill-Sync: $n (reason)'"
    fi
  done
  [ "$found" -eq 0 ] && info "no project skills (metadata kind: project) found in $SKILLS_DIR"
  unmapped=$(echo "$CH" | grep -vE '^\.agents/|^docs/|^\.github/|(^|/)(README|CHANGELOG|LICENSE)' | grep -E '\.(ts|tsx|js|jsx|php|py|rb|go|rs|kt|java|cs|swift|vue|svelte|sql)$' | grep -vxFf "$MAPPED" 2>/dev/null | head -10)
  [ -n "$unmapped" ] && info "changed code not covered by any project skill (create one from .agents/templates/project-skill.md if this is a new subsystem with rules worth recording): $(echo $unmapped | cut -c1-200)"
}

# ---------------------------------------------------------------- refs
cmd_refs() {
  for n in $(project_skills); do
    f="$SKILLS_DIR/$n/SKILL.md"; bad=0
    for t in $( { files_paths "$f"; evidence_paths "$f"; } | sort -u); do exists "$t" || { err "$n: path named in Files or evidence does not exist: $t"; bad=1; }; done
    for t in $(desc_paths "$f" | sort -u); do exists "$t" || warn "$n: path in the description does not exist: $t"; done
    [ "$bad" -eq 0 ] && ok "$n: referenced paths exist"
  done
}

# ---------------------------------------------------------------- lint
STATUSES="met partial gap accepted n/a"
cmd_lint() {
  local count=0
  for n in $(project_skills); do
    count=$((count + 1)); f="$SKILLS_DIR/$n/SKILL.md"; e0=$ERR
    [ "$(fm "$f" name)" = "$n" ] || err "$n: frontmatter name must equal the directory name"
    d=$(fm "$f" description); [ "${#d}" -ge 40 ] || err "$n: description missing or shorter than 40 characters"
    [ -n "$(desc_paths "$f")$(fm "$f" description | backticked)" ] || warn "$n: description names no files, symbols or variables in backticks; agents will not know when to load it"
    for s in "Purpose and scope" "Files" "Common errors / traps" "Upstream candidates"; do has_section "$f" "$s" || err "$n: missing required section '## $s'"; done
    [ -n "$(files_paths "$f")" ] || err "$n: the Files section names no paths"
    ext=$(extends_list "$f")
    if [ -n "$ext" ]; then
      has_section "$f" "Control coverage" || err "$n: extends a base skill but has no '## Control coverage' section"
      allids=""
      for b in $ext; do
        if [ ! -f "$SKILLS_DIR/$b/SKILL.md" ]; then err "$n: extends '$b' but $SKILLS_DIR/$b/SKILL.md does not exist (install the base skill)"; continue; fi
        ids=$(base_controls "$b" | tr '\n' ' '); [ -z "${ids// /}" ] && { warn "$n: base skill '$b' has no control table; coverage not checked"; continue; }
        allids="$allids $ids"
      done
      seen=" "
      while IFS='|' read -r id st ev nt; do
        [ -z "$id" ] && continue
        case " $allids " in *" $id "*) ;; *) err "$n: coverage row for unknown control $id (not in the extended base skills)"; continue ;; esac
        case "$seen" in *" $id "*) err "$n: duplicate coverage row $id" ;; esac; seen="$seen$id "
        case " $STATUSES " in *" $st "*) ;; *) err "$n: $id has invalid status '$st' (use: $STATUSES)"; continue ;; esac
        if [ "$st" = met ]; then [ -n "$ev" ] || err "$n: $id is 'met' but has no evidence (path or test name in backticks)"
        else [ -n "$nt" ] || err "$n: $id is '$st' but has no note explaining why"; fi
      done < <(coverage_rows "$f")
      missing=""; for id in $allids; do case "$seen" in *" $id "*) ;; *) missing="$missing $id" ;; esac; done
      [ -n "$missing" ] && warn "$n: control coverage incomplete, missing rows:$missing"
      for t in $(evidence_paths "$f" | sort -u); do exists "$t" || err "$n: evidence path does not exist: $t"; done
    fi
    [ "$ERR" -eq "$e0" ] && ok "$n: structure and coverage valid"
  done
  [ "$count" -eq 0 ] && info "no project skills (metadata kind: project) found in $SKILLS_DIR"
}

# ---------------------------------------------------------------- coverage
cmd_coverage() {
  for n in $(project_skills); do
    f="$SKILLS_DIR/$n/SKILL.md"; ext=$(extends_list "$f"); total=0
    for b in $ext; do total=$((total + $(base_controls "$b" 2>/dev/null | wc -l))); done
    rows=$(coverage_rows "$f")
    printf '%s (extends: %s): %s controls in base\n' "$n" "$(echo $ext)" "$total"
    for s in met partial gap accepted n/a; do printf '  %-9s %s\n' "$s" "$(echo "$rows" | awk -F'|' -v s="$s" '$2==s' | grep -c .)"; done
    cov=$(echo "$rows" | grep -c .); printf '  %-9s %s\n' "missing" "$((total - cov))"
    echo "$rows" | awk -F'|' '$2=="gap"{printf "  gap: %s %s\n",$1,$4}'
  done
}

case "$MODE" in
  changed) cmd_changed ;;
  refs) cmd_refs ;;
  lint) cmd_lint ;;
  coverage) cmd_coverage ;;
  *) sed -n '2,12p' "$0"; exit 2 ;;
esac
echo
echo "skill-sync: mode=$MODE errors=$ERR warnings=$WARN"
[ "$ERR" -gt 0 ] && exit 1
[ "$STRICT" -eq 1 ] && [ "$WARN" -gt 0 ] && exit 1
exit 0
