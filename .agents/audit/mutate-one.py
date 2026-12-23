#!/usr/bin/env python3
"""Manual single-fault check (TST-01.13, TST-01.18).

Usage: python mutate-one.py <file> <old text> <new text> <test command>

Applies one fault (the old text must occur exactly once), runs the test command, restores the
file byte for byte with a fresh modification time, and prints one verdict line:
  RED       the command failed: the tests caught the fault
  SURVIVED  the command passed with the fault in place: a test is missing
  NO-BUILD  the fault did not compile; pick another fault
Run the unmutated command before and after a batch: both runs must pass.
Set MUTATE_BUILD_ERRORS to a "|"-separated list of build-failure markers for your toolchain.
"""
import os
import shutil
import subprocess
import sys

DEFAULT_BUILD_ERRORS = "error[E|error: could not compile|SyntaxError|TS2|cannot find symbol|undefined: "


def main() -> int:
    sys.stdout.reconfigure(errors="replace")
    if len(sys.argv) != 5:
        print(__doc__.strip())
        return 2
    path, old, new, cmd = sys.argv[1:5]
    with open(path, encoding="utf-8", newline="") as fh:
        text = fh.read()
    count = text.count(old)
    if count != 1:
        print(f"ERROR old text occurs {count} times in {path}; it must occur exactly once")
        return 2
    backup = path + ".bk-mutate"
    shutil.copy2(path, backup)
    try:
        with open(path, "w", encoding="utf-8", newline="") as fh:
            fh.write(text.replace(old, new))
        run = subprocess.run(cmd, shell=True, capture_output=True, text=True, encoding="utf-8", errors="replace")
        out = run.stdout + run.stderr
        markers = os.environ.get("MUTATE_BUILD_ERRORS", DEFAULT_BUILD_ERRORS).split("|")
        if any(m and m in out for m in markers):
            verdict = "NO-BUILD"
        elif run.returncode != 0:
            verdict = "RED"
        else:
            verdict = "SURVIVED"
        print(f"{verdict} {path}")
        failed = [line for line in out.splitlines() if line.rstrip().endswith("FAILED") or line.lstrip().startswith(("FAIL ", "✖", "not ok"))]
        for line in failed[:5]:
            print("   ", line.strip())
        return 0
    finally:
        shutil.move(backup, path)
        os.utime(path, None)  # fresh timestamp, or incremental builds keep the mutated binary


if __name__ == "__main__":
    sys.exit(main())
