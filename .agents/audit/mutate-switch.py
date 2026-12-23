#!/usr/bin/env python3
"""Fast mutation testing for a Rust crate: one build for every mutant (TST-01.17, TST-01.23).

Usage:
  python mutate-switch.py --worktree DIR --crate PATH --out DIR [options] [file.rs ...]

  --worktree DIR   an isolated `git worktree` that holds the code to check; the main tree is refused,
                   because the sources are rewritten while the tool runs (they are restored at the end)
  --crate PATH     crate directory relative to the worktree (it needs src/lib.rs or src/main.rs)
  --out DIR        state, logs and results; keep it outside the crate, on a drive with room
  file.rs ...      files relative to the crate's src/ (default: all of them, or the changed ones)
  --diff BASE      only the lines changed since BASE, untracked files included: the phase-sized run
  --accepted FILE  survivors with a written reason, one per line: mutant key, a tab, the reason
  --resume         keep the kills of the previous run and check only the rest: use it after adding
                   tests, never after weakening or deleting one
  --jobs N         test processes at once (default 2)          --minutes M  deadline (default 60)
  --min-timeout S  seconds a mutant always gets, plus 5 times what its tests take (default 30)
  --cargo-args S   extra cargo arguments, for example "--offline --features x"
                   (with --resume, "--test new_tests" builds and runs only that test file)

How it works: each mutant is compiled in behind a switch read from the environment (MUT_ID). Every
test runs once alone to record which mutants it reaches, then each mutant runs only those tests, in
a new process, until one fails. Mutants that do not compile are dropped and counted.
Not covered: doc tests, code inside macros, `const` contexts, and crates that spawn another crate's
binary. A mutant no test reaches is reported as NO-COVERAGE.
Verdicts in <out>/results.tsv: KILLED (with the test), TIMEOUT (counts as killed), SURVIVED, NO-COVERAGE.
Exit codes: 0 every mutant killed or accepted with a reason, 1 some are not, 2 usage error, red base
or a run cut by the deadline.
"""
import argparse
import collections
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import threading
import time

WIN = os.name == "nt"
HERE = os.path.dirname(os.path.abspath(__file__))
SWITCH = """
pub mod mutsw {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::OnceLock;
    static ID: OnceLock<u32> = OnceLock::new();
    static COV: OnceLock<Option<String>> = OnceLock::new();
    static SEEN: [AtomicBool; @N@] = [const { AtomicBool::new(false) }; @N@];
    pub fn on(n: u32) -> bool {
        if let Some(p) = COV.get_or_init(|| std::env::var("MUT_COV").ok()) {
            if !SEEN[n as usize].swap(true, Relaxed) {
                use std::io::Write;
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(p)
                    .and_then(|mut f| f.write_all(format!("{n}\\n").as_bytes()));
            }
        }
        *ID.get_or_init(|| std::env::var("MUT_ID").ok().and_then(|v| v.parse().ok()).unwrap_or(0)) == n
    }
}
"""
HEADER = ("#![allow(warnings)]\n#![allow(arithmetic_overflow, unconditional_panic, unconditional_recursion)]\n"
          "#![recursion_limit = \"512\"]\n")


def fail(msg):
    print("ERROR " + msg)
    sys.exit(2)


def read(p):
    with open(p, encoding="utf-8", newline="") as fh:
        return fh.read()


def write(p, s):
    with open(p, "w", encoding="utf-8", newline="") as fh:
        fh.write(s)


def rows(p):
    return [l.split("\t") for l in read(p).splitlines() if l] if os.path.exists(p) else []


def git(wt, *a):
    r = subprocess.run(["git", "-C", wt, *a], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        fail(f"git {' '.join(a)}: {r.stderr.strip()}")
    return r.stdout


def changed_lines(wt, src_rel, base):
    ranges = []
    cur = None
    for l in git(wt, "diff", "-U0", "--no-color", "--no-ext-diff", "--relative", base, "--", ".").splitlines():
        if l.startswith("+++ "):
            cur = l[6:] if l.startswith("+++ b/") else None
        m = re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", l)
        if m and cur:
            first, n = int(m.group(1)), int(m.group(2) or 1)
            ranges.append((cur, max(first, 1), max(first, 1) + max(n, 1) - 1))
    for f in git(wt, "ls-files", "--others", "--exclude-standard", "--", ".").splitlines():
        ranges.append((f, 1, 10 ** 9))
    pre = src_rel.rstrip("/") + "/"
    return [(f[len(pre):], a, b) for f, a, b in ranges if f.startswith(pre) and f.endswith(".rs")]


class Run:
    def __init__(self, a):
        self.a = a
        self.wt = os.path.abspath(a.worktree)
        self.crate = os.path.join(self.wt, a.crate)
        self.src = os.path.join(self.crate, "src")
        self.out = os.path.abspath(a.out)
        self.orig = os.path.join(self.out, "orig")
        if not os.path.isdir(self.src):
            fail(f"no src/ directory in {self.crate}")
        gd, cd = (os.path.realpath(os.path.join(self.wt, x)) for x in git(self.wt, "rev-parse", "--git-dir", "--git-common-dir").splitlines())
        if gd == cd:
            fail("that is the main working tree; make a copy with: git worktree add --detach <dir> <commit>")
        if (self.out + os.sep).startswith(self.src + os.sep):
            fail("--out must be outside the crate's src/")
        os.makedirs(self.out, exist_ok=True)
        self.restore()  # a previous run that was killed may have left instrumented sources
        self.root = next((f for f in ("lib.rs", "main.rs") if os.path.exists(os.path.join(self.src, f))), None)
        if not self.root:
            fail("the crate needs src/lib.rs or src/main.rs")
        self.env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_TEST_DEBUG="0")
        self.env.setdefault("CARGO_BUILD_JOBS", "2")
        self.env.pop("MUT_ID", None)
        self.env.pop("MUT_COV", None)
        self.args = a.cargo_args.split()
        self.deadline = time.time() + a.minutes * 60

    def restore(self):
        for d, _, fs in os.walk(self.orig):
            for f in fs:
                p = os.path.join(d, f)
                t = os.path.join(self.src, os.path.relpath(p, self.orig))
                shutil.copyfile(p, t)  # copyfile gives a fresh timestamp, so cargo rebuilds (TST-01.18)
        shutil.rmtree(self.orig, ignore_errors=True)

    def files(self):
        rng = None
        fs = [f.replace("\\", "/") for f in self.a.files]
        if self.a.diff:
            rng = changed_lines(self.crate, "src", self.a.diff)
            hit = {r[0] for r in rng}
            fs = [f for f in (fs or sorted(hit)) if f in hit]
        elif not fs:
            fs = sorted(os.path.relpath(os.path.join(d, f), self.src).replace("\\", "/")
                        for d, _, x in os.walk(self.src) for f in x if f.endswith(".rs"))
        if self.root == "lib.rs":  # binaries are other crates: the switch lives in the library
            fs = [f for f in fs if f != "main.rs" and not f.startswith("bin/")]
        for f in fs:
            if not os.path.isfile(os.path.join(self.src, f)):
                fail(f"no such file: src/{f}")
        return fs, rng

    def tool(self):
        td = os.path.join(self.out, "tool")
        r = subprocess.run(["cargo", "build", "--locked", "--manifest-path", os.path.join(HERE, "mutate-switch", "Cargo.toml"),
                            "--target-dir", td], env=self.env, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if r.returncode:
            fail("the instrumenter does not build:\n" + r.stderr[-2000:])
        return os.path.join(td, "debug", "mutate-switch" + (".exe" if WIN else ""))

    def cargo(self, *a):
        p = subprocess.run(["cargo", *a, *self.args, "--message-format=json"], cwd=self.crate, env=self.env,
                           capture_output=True, text=True, encoding="utf-8", errors="replace")
        msgs = []
        for l in p.stdout.splitlines():
            try:
                msgs.append(json.loads(l))
            except ValueError:
                pass
        return p, msgs

    def instrument(self, fs, rng):
        tool = self.tool()
        save = sorted(set(fs) | {self.root})
        for f in save:
            t = os.path.join(self.orig, f)
            os.makedirs(os.path.dirname(t), exist_ok=True)
            shutil.copyfile(os.path.join(self.src, f), t)
        dig = hashlib.sha256()
        for f in save:
            dig.update(f.encode() + open(os.path.join(self.orig, f), "rb").read())
        exc = os.path.join(self.out, "excluded.txt")
        mark = os.path.join(self.out, "sources.sha256")
        if not os.path.exists(mark) or read(mark) != dig.hexdigest():
            write(exc, "")
            write(mark, dig.hexdigest())
        rf = "-"
        if rng is not None:
            rf = os.path.join(self.out, "ranges.txt")
            write(rf, "".join(f"{f}\t{a}\t{b}\n" for f, a, b in rng))
        tsv = os.path.join(self.out, "mutants.tsv")
        for _ in range(12):
            for f in save:
                shutil.copyfile(os.path.join(self.orig, f), os.path.join(self.src, f))
            r = subprocess.run([tool, tsv, exc, rf, self.src, *fs], capture_output=True, text=True)
            if r.returncode:
                fail("instrumenter: " + r.stderr[-1500:])
            muts = rows(tsv)
            if not muts:
                return []
            rp = os.path.join(self.src, self.root)
            write(rp, HEADER + read(rp) + SWITCH.replace("@N@", str(len(muts) + 1)))
            p, msgs = self.cargo("check", "--lib" if self.root == "lib.rs" else "--bins")
            if p.returncode == 0:
                print(f"{len(muts)} mutants, {len(rows(exc))} dropped because they do not compile", flush=True)
                return muts
            bad = self.culprits(msgs)
            if not bad:
                write(os.path.join(self.out, "check.log"), p.stderr + "\n".join(
                    m["message"].get("rendered") or "" for m in msgs if m.get("reason") == "compiler-message"))
                fail(f"the crate does not compile and no mutant explains it: see {self.out}/check.log")
            key = {m[0]: m[1] for m in muts}
            write(exc, read(exc) + "".join(key[i] + "\n" for i in sorted(bad, key=int)))
        fail("mutants that do not compile keep appearing after 12 rounds")

    def culprits(self, msgs):
        bad = set()
        for m in msgs:
            if m.get("reason") != "compiler-message" or m["message"]["level"] != "error":
                continue
            for s in [s for s in m["message"]["spans"] if s["is_primary"]][:1]:
                f = os.path.join(self.wt, s["file_name"])
                f = f if os.path.exists(f) else os.path.join(self.crate, s["file_name"])
                if not os.path.exists(f):
                    continue
                lines = read(f).split("\n")
                hit = re.findall(r"mutsw::on\((\d+)\)", lines[s["line_start"] - 1][:s["column_start"] + 2])
                q = s["line_start"] - 2
                while not hit and q >= max(0, s["line_start"] - 12):
                    hit = re.findall(r"mutsw::on\((\d+)\)", lines[q])
                    q -= 1
                if hit:
                    bad.add(hit[-1])
        return bad

    def build(self):
        p, msgs = self.cargo("test", "--no-run")
        if p.returncode:
            write(os.path.join(self.out, "build.log"), p.stderr)
            fail(f"the tests do not build: see {self.out}/build.log")
        bins = {}
        for m in msgs:
            if m.get("reason") == "compiler-artifact" and m.get("executable") and m["profile"]["test"]:
                bins[f"{m['target']['kind'][0]}:{m['target']['name']}"] = m["executable"]
        return bins

    def kill(self, p):
        if WIN:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
        else:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass

    def test(self, exe, tests, extra, limit, threads):
        """None when every test passes, else the failing test, 'TIMEOUT' or 'CRASH'."""
        env = dict(self.env, CARGO_MANIFEST_DIR=self.crate, **extra)
        p = subprocess.Popen([exe, "--exact", f"--test-threads={threads}", *tests], cwd=self.crate, env=env,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                             errors="replace", start_new_session=not WIN)
        verdict = []

        def late():
            verdict.append("TIMEOUT")
            self.kill(p)
        timer = threading.Timer(limit, late)
        timer.start()
        for l in p.stdout:
            m = re.match(r"test (.+?)(?: - should panic)? \.\.\. FAILED", l)
            if m and not verdict:
                verdict.append(m.group(1))
                self.kill(p)
        p.wait()
        timer.cancel()
        return verdict[0] if verdict else ("CRASH" if p.returncode else None)

    def coverage(self, bins):
        cov = os.path.join(self.out, "cov")
        shutil.rmtree(cov, ignore_errors=True)
        os.makedirs(cov)
        todo = []
        for b, x in bins.items():
            def names(*extra):
                o = subprocess.run([x, "--list", "--format", "terse", *extra], cwd=self.crate, env=self.env,
                                   capture_output=True, text=True, encoding="utf-8", errors="replace").stdout
                return [l[:-6] for l in o.splitlines() if l.endswith(": test")]
            skip = set(names("--ignored"))
            todo += [(b, t) for t in names() if t not in skip]
        if not todo:
            fail("the crate has no tests to run")

        def one(job):
            i, (b, t) = job
            f = os.path.join(cov, f"{i}.txt")
            c = time.time()
            bad = self.test(bins[b], [t], {"MUT_COV": f}, 300, 1)
            return b, t, time.time() - c, bad, {int(n) for n in read(f).split()} if os.path.exists(f) else set()
        c = time.time()
        with concurrent.futures.ThreadPoolExecutor(self.a.jobs) as ex:
            res = list(ex.map(one, enumerate(todo)))
        red = [f"{b}::{t} ({bad})" for b, t, _, bad, _ in res if bad]
        print(f"{len(res)} tests in {time.time() - c:.0f} s with every switch off", flush=True)
        if red:
            fail("the base is red, nothing was checked:\n  " + "\n  ".join(red[:20]))
        by = collections.defaultdict(lambda: collections.defaultdict(list))
        for b, t, s, _, ms in res:
            for m in ms:
                by[m][b].append((s, t))
        return by

    def one(self, m, by, bins):
        n = int(m[0])
        if n not in by:
            return "NO-COVERAGE", ""
        for b, ts in sorted(by[n].items(), key=lambda kv: min(kv[1])[0]):
            ts = sorted(ts)
            for part in (ts[:3], ts[3:]):  # the quickest tests first: most mutants die there
                for k in range(0, len(part), 200):  # Windows caps the command line
                    chunk = part[k:k + 200]
                    limit = self.a.min_timeout + 5 * sum(s for s, _ in chunk)
                    bad = self.test(bins[b], [t for _, t in chunk], {"MUT_ID": m[0]}, limit, 2)
                    if bad == "TIMEOUT":
                        return "TIMEOUT", f"{b} after {limit:.0f} s"
                    if bad:
                        return "KILLED", f"{b}::{bad}"
        return "SURVIVED", f"{sum(map(len, by[n].values()))} tests reach it"

    def run(self):
        fs, rng = self.files()
        res = os.path.join(self.out, "results.tsv")
        old = {r[2]: r for r in rows(res) if r[0] in ("KILLED", "TIMEOUT")} if self.a.resume else {}
        muts = self.instrument(fs, rng) if fs else []
        if not muts:
            write(res, "")
            print("no mutants in scope")
            return 0
        bins = self.build()
        by = self.coverage(bins)
        done = [old[m[1]] for m in muts if m[1] in old]
        todo = [m for m in muts if m[1] not in old]
        if done:
            print(f"{len(done)} kills kept from the previous run (--resume)", flush=True)
        lock = threading.Lock()

        def job(m):
            if time.time() > self.deadline:
                return
            v, d = self.one(m, by, bins)
            with lock:
                done.append([v, d, m[1], m[2] if len(m) > 2 else ""])
                if len(done) % 100 == 0:
                    print(f"  {len(done)}/{len(muts)}", flush=True)
        c = time.time()
        with concurrent.futures.ThreadPoolExecutor(self.a.jobs) as ex:
            list(ex.map(job, todo))
        order = {m[1]: int(m[0]) for m in muts}
        done.sort(key=lambda r: order[r[2]])
        write(res, "".join("\t".join(r) + "\n" for r in done))
        return self.report(muts, done, time.time() - c)

    def report(self, muts, done, secs):
        n = collections.Counter(r[0] for r in done)
        killed = n["KILLED"] + n["TIMEOUT"]
        reasons = {}
        if self.a.accepted:
            for r in rows(self.a.accepted):
                if not r[0].startswith("#") and len(r) > 1 and r[1].strip():
                    reasons[r[0]] = r[1].strip()
        left = [r for r in done if r[0] in ("SURVIVED", "NO-COVERAGE")]
        open_ = [r for r in left if r[2] not in reasons]
        print(f"{killed} of {len(muts)} mutants killed ({100 * killed / len(muts):.1f} %), {n['TIMEOUT']} by timeout, "
              f"{n['SURVIVED']} survived, {n['NO-COVERAGE']} without coverage, {len(left) - len(open_)} accepted "
              f"with a reason; {secs:.0f} s")
        for r in open_:
            print(f"{r[0]:<12} {r[2]}   [{r[3]}] {r[1]}")
        stale = set(reasons) - {r[2] for r in left}
        if stale:
            print(f"note: {len(stale)} accepted entries no longer match a survivor; remove them")
        if len(done) < len(muts):
            print(f"INCOMPLETE {len(muts) - len(done)} mutants were not checked before the deadline; rerun with --resume")
            return 2
        return 1 if open_ else 0


def main():
    sys.stdout.reconfigure(errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--worktree", required=True)
    ap.add_argument("--crate", default=".")
    ap.add_argument("--out", required=True)
    ap.add_argument("--diff")
    ap.add_argument("--accepted")
    ap.add_argument("--resume", action="store_true")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--minutes", type=float, default=60)
    ap.add_argument("--min-timeout", type=float, default=30)
    ap.add_argument("--cargo-args", default="")
    ap.add_argument("files", nargs="*")
    r = Run(ap.parse_args())
    try:
        return r.run()
    finally:
        r.restore()


if __name__ == "__main__":
    sys.exit(main())
