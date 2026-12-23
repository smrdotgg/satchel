#!/usr/bin/env python3
"""Makes a program of Satchel's tests, so they can run where `blood test` can't.

    scripts/tests-exe.py write OUT [linux|macos|windows [NAME]]
    scripts/tests-exe.py run PROGRAM

`blood test` only runs on the machine it's on, and there is no Blood for Windows yet. A program can
be exported to Windows though (scripts/windows-exe.sh). So `write` makes a copy of the workspace in
OUT where every test is a function, and satchel.all.main runs the one it's given the number of.
Tests for another system than the one named (Windows if none is) are left out, and those tagged
bench or speed, as in every run on a shared machine. With NAME, it's only the tests with that in
their name, whatever their tags.

`run` runs them all, each in a process of its own, as `blood test` does (a failed `assert` ends the
program), and fails if one does or takes a minute. A program can't say which line an `assert` is on,
so the tests write down where they are before each, and `run` shows the last of those for a test that
failed. By hand:

    satchel-tests.exe --list      # number, tab, name
    satchel-tests.exe 12          # runs test 12: exits 0 if it passed
"""
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SEEDS = 8  # how often a test that takes a seed runs
# What a test may use without saying so, and what main gives it.
HOLDS = "satchel.Os, std.sys.Stdio, std.tasks.Tasks, std.test.Asserts"
GIVEN = "satchel.Live, std.Unsafe, std.sys.SystemStdio, std.tasks.PoolTasks, std.test.RecordAsserts"
# What a test's errors say, by type; the rest are only said to be something else.
SAYS = """
        std.sys.IoError { kind, path } => satchel.all.said("${path}: ${kind}")
        satchel.fs.IoError { say, .. } => satchel.all.said(say)
        satchel.Refused { say } => satchel.all.said(say)
        std.os.Errno { code } => satchel.all.said("error ${code}")
        std.sys.Nonzero { output } => satchel.all.said("a program failed: ${output.stderr}")
        _ => satchel.all.said("an error of another type")
"""
AT = "@ "  # before each place a test writes down


def marked(text, file):
    """`text` with every line that starts with `assert` saying first where it is, where it may print."""
    lines, may = text.split("\n"), False
    for i, line in enumerate(lines):
        if re.match(r'test "', line):
            may = True
        elif re.match(r"(pub |priv )?fn ", line):
            may = "satchel.Os" in line
        elif line.startswith("}"):
            may = False
        if may and (m := re.match(r"( +)(assert .*)$", line)):
            lines[i] = f'{m.group(1)}satchel.all.at("{file}:{i + 1}"); {m.group(2)}'
    return "\n".join(lines)


def tests_of(text):
    """Splits a file into its text and its tests: lines as they are, tests as (name, seeded, body lines)."""
    lines = text.split("\n")
    i = 0
    while i < len(lines):
        m = re.match(r'test ("(?:[^"\\]|\\.)*")( \(seed: u64\))? \{(.*)$', lines[i])
        if not m:
            yield lines[i]
            i += 1
            continue
        name, seeded, rest = m.group(1), bool(m.group(2)), m.group(3)
        if rest.rstrip().endswith("}"):
            body = [rest.rstrip()[:-1]]
        else:
            body = [rest]
            i += 1
            while lines[i] != "}":
                body.append(lines[i])
                i += 1
        yield (name, seeded, body)
        i += 1


def write(out, system, only):
    # Only what an earlier run wrote is thrown away, never another folder named by mistake.
    if out.exists():
        if not (out / "src" / "all.blood").is_file():
            sys.exit(f"tests-exe.py: {out} is there and isn't something this wrote")
        shutil.rmtree(out)
    skip = shutil.ignore_patterns("*.rs", ".blood")
    shutil.copytree(ROOT / "src", out / "src", ignore=skip)
    shutil.copytree(ROOT / "pkg", out / "pkg", ignore=skip)
    shutil.copy(ROOT / "workspace.blood", out)
    # Only a package's entry may be given the system, so the tests' main takes the place of Satchel's.
    (out / "src" / "main.blood").unlink()
    package = out / "src" / "package.blood"
    package.write_text(package.read_text().replace('entry: "satchel.main"', 'entry: "satchel.all.main"'))

    # Blood leaves *_tests.blood out of a program.
    for path in list((out / "src").rglob("*_tests.blood")):
        path.rename(path.with_name(path.name.replace("_tests.", "_tested.")))

    found = []
    for path in sorted((out / "src").rglob("*.blood")):
        text = path.read_text()
        if not re.search(r'^test "', text, re.M):
            continue
        space = re.search(r"^namespace ([a-z0-9_.]+)", text, re.M).group(1)
        text = marked(text, path.relative_to(out).as_posix().replace("_tested.", "_tests."))
        new, marks = [], []
        for part in tests_of(text):
            if isinstance(part, str):
                if part.startswith(("///", "@tag(", "@target(")):
                    marks.append(part)
                else:
                    new += marks + [part]
                    marks = []
                continue
            name, seeded, body = part
            other = only not in name if only else any('"bench"' in m or '"speed"' in m for m in marks)
            elsewhere = any(m.startswith("@target(") and f'"{system}"' not in m for m in marks)
            marks = []
            if other or elsewhere:
                continue
            n = len(found)
            found.append((space, name))
            new.append(f"pub fn satchel_test_{n}() needs {{ {HOLDS} }} {{")
            if seeded:
                new.append(f"    for seed in 0u64..{SEEDS} {{")
            # Not every test can fail, and Blood refuses a `catch` with nothing to catch.
            new.append("    try { satchel.all.may_fail()?")
            new += body
            new.append(f"    }} catch {{{SAYS}    }}")
            if seeded:
                new.append("    }")
            new.append("}")
        path.write_text("\n".join(new))

    # Blood refuses a function with a thousand branches, so they're in functions of a hundred.
    groups = [list(enumerate(found))[i : i + 100] for i in range(0, len(found), 100)]
    main = ["/// Runs one of the tests (scripts/tests-exe.py).", "namespace satchel.all", ""]
    main += ["pub fn main() -> u8 {", f"    provide {{ {GIVEN} }} {{ go() }}", "}", ""]
    main += ["pub struct Other {}", ""]
    main += ["pub fn may_fail() fails { satchel.Refused, satchel.fs.IoError, std.sys.IoError, std.os.Errno, std.sys.Nonzero, Other } {}", ""]
    main += [f'pub fn at(place: str) needs {{ std.os.Libc }} {{ let _ = try std.os.print("{AT}$place\\n") }}', ""]
    main += ["pub fn said(why: str) needs { std.os.Libc } {"]
    main += ['    let _ = try std.os.print("a `?` failed: $why\\n")', "    assert false", "}", ""]
    main += [f"priv fn go() -> u8 needs {{ {HOLDS} }} {{"]
    main += ["    let .Some(first) = std.sys.Env.arg_bytes(0) else { return 2 }"]
    main += ["    let a = std.text.from_utf8_lossy(first)"]
    main += ['    if a == "--list" {']
    main += [f"        let _ = try std.os.print(names{g}())" for g in range(len(groups))]
    main += ["        return 0", "    }"]
    main += ["    let number: Option<u64> = try std.num.parse_u64(a)", "    let .Some(n) = number else { return 2 }", "    match n / 100 {"]
    main += [f"        {g} => run{g}(n)" for g in range(len(groups))]
    main += ["        _ => 2", "    }", "}"]
    for g, group in enumerate(groups):
        names = "".join(f"{n}\\t{space}: {name[1:-1]}\\n" for n, (space, name) in group)
        main += ["", f'priv fn names{g}() -> str {{ "{names}" }}']
        main += ["", f"priv fn run{g}(n: u64) -> u8 needs {{ {HOLDS} }} {{", "    match n {"]
        main += [f"        {n} => {space}.satchel_test_{n}()" for n, (space, _) in group]
        main += ["        _ => return 2", "    }", "    0", "}"]
    (out / "src" / "all.blood").write_text("\n".join(main) + "\n")
    print(f"{len(found)} tests in {out}")


def shown(said):
    """What a failed test printed, with only the last place it wrote down."""
    lines = said.splitlines()
    places = [i for i, line in enumerate(lines) if line.startswith(AT)]
    kept = [line for i, line in enumerate(lines) if i not in places]
    if places:
        kept.insert(0, f"last assert: {lines[places[-1]][len(AT):]}")
    return "\n".join(kept) + "\n"


def run(program):
    # Tests' names and what they print hold characters a Windows console's own encoding hasn't got.
    sys.stdout.reconfigure(encoding="utf-8")
    listed = subprocess.run([program, "--list"], capture_output=True, text=True, encoding="utf-8", check=True).stdout
    tests = [line.split("\t", 1) for line in listed.splitlines()]

    def one(test):
        try:
            p = subprocess.run([program, test[0]], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
            return p.returncode, p.stdout
        except subprocess.TimeoutExpired as e:
            return "over a minute", e.stdout or b""

    failed = 0
    with ThreadPoolExecutor(os.cpu_count()) as pool:
        for (n, name), (code, said) in zip(tests, pool.map(one, tests)):
            if code != 0:
                failed += 1
                print(f"FAILED {n} {name} ({code})\n{shown(said.decode('utf-8', 'replace'))}", flush=True)
    print(f"{len(tests)} tests, {len(tests) - failed} passed, {failed} failed")
    # Nothing listed is nothing tested.
    return 1 if failed or not tests else 0


if 3 <= len(sys.argv) <= 5 and sys.argv[1] == "write":
    write(Path(sys.argv[2]), *(sys.argv[3:] + ["windows", ""][len(sys.argv) - 3 :]))
elif len(sys.argv) == 3 and sys.argv[1] == "run":
    sys.exit(run(str(Path(sys.argv[2]).resolve())))
else:
    sys.exit(__doc__)
