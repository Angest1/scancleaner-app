#!/usr/bin/env python3
"""Batch of targeted mutations for one phase (TST-01.13, TST-01.18, TST-01.21).

Usage: python mutate-batch.py <mutations.json> "<test command>" [--log-dir DIR]

mutations.json is a list of {"file": ..., "old": ..., "new": ..., "note": ...}; each "old" must occur
exactly once in its file. For each mutation the file is changed, the command runs, and the file is
restored byte for byte with a fresh modification time. Verdicts:
  RED       the command failed and names the failing test
  RED?      the command failed but no failing test was named, even on a re-run: read the log
  SURVIVED  the command passed with the fault in place: a test is missing
  NO-BUILD  the fault did not compile; pick another fault
The unmutated command runs before and after the batch and must pass both times. A base failure with
no code diagnostic (a locked file, a killed linker) is re-run once before the batch is abandoned.
Full output of every run is kept in --log-dir (default: mutate-logs/ beside the JSON file).
Exit codes: 0 every mutation RED, 1 something survived or is unclear, 2 usage error or red base.
"""
import json
import os
import shutil
import subprocess
import sys

BUILD_ERRORS = os.environ.get("MUTATE_BUILD_ERRORS", "error[E|SyntaxError|TS2|cannot find symbol|undefined: ").split("|")
FAILED_MARKERS = ("FAILED", "FAIL ", "✖", "not ok", "panicked at")


def run(cmd, log):
    res = subprocess.run(cmd, shell=True, capture_output=True, text=True, encoding="utf-8", errors="replace")
    out = res.stdout + res.stderr
    with open(log, "w", encoding="utf-8") as fh:
        fh.write(out)
    return res.returncode, out


def failing_tests(out):
    names = []
    for line in out.splitlines():
        s = line.strip()
        if s.startswith("test ") and s.endswith("FAILED"):
            names.append(s[5:-6].rstrip(" .").strip())
        elif s.startswith(("FAIL ", "✖", "not ok")):
            names.append(s)
    return names


def base(cmd, log_dir, label):
    for attempt in (1, 2):
        code, out = run(cmd, os.path.join(log_dir, f"base-{label}-{attempt}.log"))
        if code == 0:
            return True
        if any(m and m in out for m in BUILD_ERRORS) or failing_tests(out):
            return False
    return False


def mutate(m, cmd, log_dir, idx):
    path, old, new = m["file"], m["old"], m["new"]
    with open(path, encoding="utf-8", newline="") as fh:
        text = fh.read()
    if text.count(old) != 1:
        return "ERROR", [f"old text occurs {text.count(old)} times in {path}"]
    backup = path + ".bk-mutate"
    shutil.copy2(path, backup)
    try:
        tmp = path + ".nuevo"
        with open(tmp, "w", encoding="utf-8", newline="") as fh:
            fh.write(text.replace(old, new))
        os.replace(tmp, path)
        for attempt in (1, 2):
            code, out = run(cmd, os.path.join(log_dir, f"mut-{idx:02d}-{attempt}.log"))
            if any(mk and mk in out for mk in BUILD_ERRORS):
                return "NO-BUILD", []
            if code == 0:
                return "SURVIVED", []
            names = failing_tests(out)
            if names:
                return "RED", names
        return "RED?", []
    finally:
        shutil.move(backup, path)
        os.utime(path, None)  # fresh timestamp, or incremental builds keep the mutated binary


def main():
    sys.stdout.reconfigure(errors="replace")
    args = sys.argv[1:]
    if len(args) < 2:
        print(__doc__.strip())
        return 2
    spec, cmd = args[0], args[1]
    log_dir = args[args.index("--log-dir") + 1] if "--log-dir" in args else os.path.join(os.path.dirname(os.path.abspath(spec)), "mutate-logs")
    os.makedirs(log_dir, exist_ok=True)
    with open(spec, encoding="utf-8") as fh:
        muts = json.load(fh)
    for m in muts:
        with open(m["file"], encoding="utf-8", newline="") as fh:
            if fh.read().count(m["old"]) != 1:
                print(f"ERROR old text is not unique in {m['file']}: {m['old'][:60]}")
                return 2
    if not base(cmd, log_dir, "before"):
        print("BASE RED before the batch: fix the suite first")
        return 2
    results = []
    for i, m in enumerate(muts, 1):
        verdict, names = mutate(m, cmd, log_dir, i)
        results.append(verdict)
        print(f"{i:2d} {verdict:8s} {m['file']}  {m.get('note', '')}", flush=True)
        for n in names[:3]:
            print(f"      {n}")
    if not base(cmd, log_dir, "after"):
        print("BASE RED after the batch: a file was not restored; check git status")
        return 2
    red = results.count("RED")
    print(f"{red}/{len(results)} RED; logs in {log_dir}")
    return 0 if red == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
