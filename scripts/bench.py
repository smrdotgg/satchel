#!/usr/bin/env python3
"""Startup, listing and key-latency benchmark against the speed budgets in NORTHSTAR.md.
Run through `scripts/bench.sh`, which builds first:

  bench.py --bin PATH [RUNS] [ROUNDS] [--keep] [--tabs N] [--preview N] [--jump N] [--search N]
           [--rename N] [--grid N] [--tiles N] [--columns N] [--window N] [--idle N] [--pace MS]
           [--gap MS] [--all-columns]

It makes a folder of 10,000 entries in the temp folder, then cold-starts Satchel on it RUNS times
(10) with `SATCHEL_BENCH=ROUNDS` (10): each run logs its first frame, then ROUNDS times leaves the
folder, comes back (a fresh 10k listing) and presses ↓, then quits. Satchel drives itself
(`src/timing/bench.blood`) and logs the times; this only starts it and reads them. The median and
p95 of each measure are printed against its budget. The first run is reported on its own and left
out of the cold-start numbers: on macOS the first start of a newly built program spends hundreds of
milliseconds before `main` (the system checks its signature), which a user pays once per update.

"Cold start" is from just before Satchel is started to its first frame being submitted, so it
includes loading, window and GPU setup and reading the folder. The folder is in the system's cache
after the first run (a true cold cache needs root to drop it). The window waits only a bounded time
for the folder, so the last lines say whether the listing made the first frame.

All times end when the frame is submitted to the GPU: a proxy for pixels on screen, which come at
least one refresh later.

A run counts only if Satchel ends well and logs exactly the listings, keys and frames it was asked
for. Otherwise it's reported INVALID, and the bench exits with 1 after printing what it has. A run
that isn't done in 60 s is killed and INVALID too (on macOS after `sample` writes where it was stuck
to a file in the temp folder).

Each of these adds N cold starts:

  --tabs     a second tab on the parent folder, then each round the first tab again (a fresh read of
             the 10k folder, from the key to the frame showing it) and back
  --preview  in a folder with 300 KB of text (256 KB of it shown) and a 12 MP JPEG: each round
             previews both, from Space to the frame showing it, and moves the selection meanwhile
  --jump     a Jump history of 5,000 folders: each round opens Jump to Folder (the first reads the
             log, later ones rank what's in memory), types two letters and closes it
  --search   a tree of 120,000 files: each round searches for `1` (about half the names match), and
             presses ↓ once a frame while results stream in
  --rename   each round selects all 10,000 entries, opens Batch Rename, types `e`, turns on regex and
             types `$`, each from the key to the frame showing the whole preview
  --grid     N in the 10k folder and N in one of 1,000 photos: As Icons, then each round Page Down and
             ↓; for the photos also the time to the first thumbnail and to a screenful
  --tiles    As Tiles in the 10k folder, then each round Page Down and ↓
  --columns  in a folder of 10,000 files: As Columns, then each round ← ↓ ↑ →. Keys that only move
             listings already on screen are held to the key budget, those that read a folder to the
             listing's
  --window   each round opens a window on the 10k folder, to its first frame showing it

`--idle N` (1; 0 skips it) checks "idle means idle": N starts in a folder of a few pictures and text
files in each view, and N in the list with a second window open. Once Satchel says it's idle it's
left to settle for 2 s, and its CPU time over the next 5 s is read from outside. More than 0.05 s
fails the bench: an idle window draws nothing, so it should be none.

`--pace MS` spaces every step at least that far apart, as a person types (120 is brisk): the CPU
cools between keys, as it does for a real user, which back-to-back steps hide. `--gap MS` waits
between cold starts. Report both back-to-back and paced numbers. `--all-columns` shows every list
column in every run.

Every run gets a settings folder of its own, so the user's settings don't change the numbers and the
runs don't land in their history.
"""
import argparse
import json
import math
import os
import pathlib
import platform
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import threading
import time
import zlib

ENTRIES = 10_000
JUMP_FOLDERS = 5_000
SEARCH_FILES, SEARCH_DIRS = 120_000, 2_000
PHOTOS = 1_000
IDLE_SETTLE, IDLE_WINDOW, IDLE_MAX_CPU = 2.0, 5.0, 0.05
TIMEOUT = 60.0
MAC, WINDOWS = sys.platform == "darwin", sys.platform == "win32"
CONFIG = "Satchel" if MAC or WINDOWS else "satchel"

# (mode, measure, what it's called, its budget in ms), in the order they're printed. A run's log may
# hold other times too; only its own mode's count.
KEY, LISTING, COLD = 8.0, 50.0, 100.0
MEASURES = [
    ("nav", "cold", "cold start (spawn → first frame)*", COLD),
    ("nav", "main", "  of which main → first frame", None),
    ("nav", "nav", "listing visible (10k, nav → frame)", LISTING),
    ("nav", "key", "key → frame (synthetic ↓)", KEY),
    ("tabs", "tab", "tab switch to 10k (key → frame)", LISTING),
    ("preview", "text", "preview 256 KB text (Space → frame)", None),
    ("preview", "photo", "preview 12 MP JPEG (Space → frame)", None),
    ("preview", "key_open", "key → frame, preview open", KEY),
    ("preview", "key_decoding", "  … while the JPEG decodes", KEY),
    ("jump", "jump_cold", "jump open, 5k history, cold", None),
    ("jump", "jump_warm", "jump open, 5k history, warm", KEY),
    ("jump", "jump_key", "key → frame, typing in Jump (5k)", KEY),
    ("search", "search_first", "search 120k: key → first results", None),
    ("search", "search_total", "search 120k: key → walk done", None),
    ("search", "search_query", "key → frame, query (starts walk)", KEY),
    ("search", "search_key", "key → frame while results stream", KEY),
    ("rename", "rename_plain", "rename 10k: key → preview (plain)", None),
    ("rename", "rename_regex", "rename 10k: key → preview (regex)", None),
    ("rename", "rename_key", "key → frame, typing in rename (10k)", KEY),
    ("grid", "grid_key", "grid 10k: key → frame (PgDn, ↓)", KEY),
    ("photos", "photos_key", "grid photos: key → frame, streaming", KEY),
    ("photos", "thumb_first", "grid 1k photos: first thumbnail", None),
    ("photos", "thumb_screen", "grid 1k photos: screen of thumbnails", None),
    ("tiles", "tiles_key", "tiles 10k: key → frame (PgDn, ↓)", KEY),
    ("columns", "col_moves", "columns: ←/→ over 10k, no read", KEY),
    ("columns", "col_reads", "columns: ↓/↑ onto a folder (reads)", LISTING),
    ("window", "window", "new window on 10k (⌘N → frame)", LISTING),
]


class Invalid(Exception):
    """A run whose numbers don't count, and why."""


# ---- Reading a run's log -------------------------------------------------------------------------


class Log:
    """What one run logged: `got[measure]` is its times."""

    def __init__(self, mode, spawned_us):
        self.mode, self.spawned_us = mode, spawned_us
        self.got = {}
        self.first_listing = None
        self.keys = self.same_frame = 0
        self.found, self.thumbs = [], []
        self.streaming = False

    def add(self, measure, ms):
        self.got.setdefault(measure, []).append(ms)

    def n(self, measure):
        return len(self.got.get(measure, []))

    def line(self, line):
        if not line.startswith("satchel-timing "):
            return
        kind, *rest = line.split()[1:] or [""]
        text = dict(f.split("=", 1) for f in rest if "=" in f)

        def field(name, default=math.nan):
            try:
                return float(text[name])
            except (KeyError, ValueError):
                return default

        ms, whole = field("ms"), field("entries", 0) >= ENTRIES
        if kind == "first-frame":
            self.add("cold", (field("epoch_us") - self.spawned_us) / 1000)
            self.add("main", field("main_ms"))
        elif kind == "first-listing":
            self.first_listing = field("main_ms")
        elif kind == "nav" and whole:
            self.add("nav", ms)
        elif kind == "key":
            self.key(ms, field)
        elif kind == "jump" and field("folders", 0) >= JUMP_FOLDERS:
            self.add("jump_cold" if field("cold") == 1 else "jump_warm", ms)
            self.same_frame += field("same_frame") == 1
        elif kind == "rename" and field("items", 0) >= ENTRIES:
            self.add("rename_regex" if field("regex") == 1 else "rename_plain", ms)
        elif kind == "thumb-first":
            self.add("thumb_first", ms)
        elif kind == "thumb-screen":
            self.add("thumb_screen", ms)
            self.thumbs.append(int(field("thumbs", 0)))
        elif kind == "search-first":
            self.add("search_first", ms)
        elif kind == "search-done":
            self.add("search_total", ms)
            self.found.append((int(field("found", 0)), int(field("visited", 0))))
        elif kind == "preview" and text.get("from") == "open" and text.get("kind") in ("text", "image"):
            self.add("text" if text["kind"] == "text" else "photo", ms)
        elif kind in ("window", "tab") and whole:
            self.add(kind, ms)
            self.same_frame += field("same_frame") == 1

    def key(self, ms, field):
        """A key's time goes to the measure that this mode's key at this place in the round is for."""
        k, mode = self.keys, self.mode
        self.keys += 1
        if mode == "preview":
            # Space, Space, ↓, Space, ↑, ↓, ↑, Space. The ↑ ↓ ↑ move the selection with the preview
            # open; the last ↑ comes while the photo decodes.
            if k % 8 in (4, 5, 6):
                self.add("key_open", ms)
            if k % 8 == 6:
                self.add("key_decoding", ms)
        elif mode == "jump":
            # Open, a letter, another, Esc.
            if k % 4 in (1, 2):
                self.add("jump_key", ms)
        elif mode == "search":
            # The first key of a walk is the query; later ones while it streams are ↓.
            walk = field("search") == 1
            if walk:
                self.add("search_key" if self.streaming else "search_query", ms)
            self.streaming = walk
        elif mode == "rename":
            # Select all, open, e, regex on, $, Esc.
            if k % 6 in (2, 3, 4):
                self.add("rename_key", ms)
        elif mode == "columns":
            # As Columns first, then ←, ↓, ↑ and → each round, split by whether they read.
            if k > 0:
                self.add("col_reads" if field("reads") == 1 else "col_moves", ms)
        elif mode in ("grid", "photos", "tiles"):
            # As Icons first. Among photos only the keys while thumbnails were decoding count.
            if k > 0 and (mode != "photos" or field("thumbs", 0) > 0):
                self.add(f"{mode}_key", ms)
        else:
            self.add("key", ms)

    def check(self, rounds):
        """Raises Invalid unless the run logged exactly what its mode asks for."""
        n = self.n
        if not (n("cold") == 1 and math.isfinite(self.got["cold"][0]) and math.isfinite(self.got["main"][0])):
            raise Invalid("no first frame logged")
        want = {
            "nav": {"nav": rounds, "key": rounds},
            "tabs": {"tab": rounds},
            "preview": {"keys": rounds * 8, "text": rounds, "photo": rounds},
            "jump": {"keys": rounds * 4, "jump_cold": 1, "jump_warm": rounds - 1},
            "search": {"search_first": rounds, "search_total": rounds},
            "rename": {"keys": rounds * 6, "rename_plain": rounds, "rename_regex": rounds * 2},
            "grid": {"keys": rounds * 2 + 1},
            "photos": {"keys": rounds * 2 + 1, "thumb_first": 1, "thumb_screen": 1},
            "tiles": {"keys": rounds * 2 + 1},
            "columns": {"keys": rounds * 4 + 1, "col_reads": rounds * 2},
            "window": {"window": rounds},
        }[self.mode]
        got = {k: self.keys if k == "keys" else n(k) for k in want}
        if got != want:
            raise Invalid(f"expected {want}, got {got}")


# ---- Running Satchel -----------------------------------------------------------------------------

MODE_VARS = {
    "nav": {},
    "tabs": {"SATCHEL_BENCH_TABS": "1"},
    "preview": {"SATCHEL_BENCH_PREVIEW": "1"},
    "jump": {"SATCHEL_BENCH_JUMP": "1"},
    "search": {"SATCHEL_BENCH_SEARCH": "1"},
    "rename": {"SATCHEL_BENCH_RENAME": "1"},
    "grid": {"SATCHEL_BENCH_GRID": "1"},
    "photos": {"SATCHEL_BENCH_GRID": "2"},
    "tiles": {"SATCHEL_BENCH_GRID": "3"},
    "columns": {"SATCHEL_BENCH_COLUMNS": "1"},
    "window": {"SATCHEL_BENCH_WINDOW": "1"},
}


def start(exe, folder, settings, extra):
    """Satchel in `folder`, with only `extra` of its bench settings, and its stderr's lines so far."""
    env = {k: v for k, v in os.environ.items() if not k.startswith(("SATCHEL_BENCH", "SATCHEL_TIMING"))}
    env.update(extra, RUNE_DIRS_ROOT=str(settings))
    child = subprocess.Popen(
        [exe, folder], env=env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE
    )
    lines = []

    def read():
        for line in child.stderr:
            lines.append(line.decode("utf-8", "replace").rstrip("\r\n"))

    reader = threading.Thread(target=read, daemon=True)
    reader.start()
    return child, lines, reader


def last(lines):
    return "; its last lines:\n" + "\n".join(lines[-12:])


def end(child):
    child.kill()
    child.wait()


def run_once(exe, folder, rounds, mode, pace, gap):
    time.sleep(gap / 1000)
    settings = folder.parent / {"jump": "dirs-jump", "columns": "dirs-columns"}.get(mode, "dirs")
    extra = dict(MODE_VARS[mode], SATCHEL_BENCH=str(rounds))
    if pace:
        extra["SATCHEL_BENCH_PACE_MS"] = str(pace)
    log = Log(mode, time.time_ns() / 1000)
    child, lines, reader = start(exe, folder, settings, extra)
    try:
        status = child.wait(TIMEOUT)
    except subprocess.TimeoutExpired:
        note = stuck(child.pid) if MAC else ""
        end(child)
        reader.join()
        raise Invalid(f"timed out after {TIMEOUT:.0f} s{note}{last(lines)}")
    reader.join()
    if status != 0:
        raise Invalid(f"satchel ended with {status}{last(lines)}")
    for line in lines:
        log.line(line)
    try:
        log.check(rounds)
    except Invalid as e:
        raise Invalid(f"{e}{last(lines)}")
    return log


def stuck(pid):
    """Where macOS says the process is, in a file; and whether the display is to blame."""
    file = pathlib.Path(tempfile.gettempdir()) / f"satchel-bench-stuck-{pid}.txt"
    done = subprocess.run(["sample", str(pid), "1", "-mayDie", "-file", str(file)], capture_output=True)
    asleep = " (the display is asleep)" if display_asleep() else ""
    return asleep + (f"; where it was stuck: {file}" if done.returncode == 0 else "")


def display_asleep():
    """Whether macOS last said the display was turned off. False elsewhere, and when it can't tell."""
    if not MAC:
        return False
    out = subprocess.run(["pmset", "-g", "log"], capture_output=True).stdout.decode("utf-8", "replace")
    said = [line for line in out.splitlines() if "Display is turned" in line]
    return bool(said) and "Display is turned off" in said[-1]


def cpu_secs(child):
    """The CPU time `child` has used so far, in seconds, or None."""
    if sys.platform.startswith("linux"):
        # After the name (in brackets, which may hold spaces) the state is field 3, the user's time 14
        # and the system's 15, in clock ticks.
        fields = pathlib.Path(f"/proc/{child.pid}/stat").read_text().rpartition(")")[2].split()
        return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")
    if WINDOWS:
        import ctypes

        times = (ctypes.c_uint64 * 4)()
        at = [ctypes.byref(times, i * 8) for i in range(4)]
        get = ctypes.windll.kernel32.GetProcessTimes
        get.argtypes = [ctypes.c_void_p] * 5
        # Made, ended, kernel, user, in units of 100 ns.
        return (times[2] + times[3]) / 1e7 if get(int(child._handle), *at) else None
    out = subprocess.run(["ps", "-o", "time=", "-p", str(child.pid)], capture_output=True, text=True).stdout.strip()
    secs = 0.0
    for part in out.split(":") if out else []:
        secs = secs * 60 + float(part)
    return secs if out else None


def idle_once(exe, folder, view, two):
    """The CPU seconds Satchel uses over IDLE_WINDOW once it says it's idle."""
    extra = {"SATCHEL_BENCH": "1", "SATCHEL_BENCH_IDLE": view}
    if two:
        extra["SATCHEL_BENCH_IDLE_WINDOWS"] = "2"
    child, lines, _reader = start(exe, folder, folder.parent / "dirs-idle", extra)
    try:
        deadline = time.monotonic() + TIMEOUT
        while not any(line.startswith("satchel-timing idle-ready") for line in list(lines)):
            if child.poll() is not None:
                raise Invalid(f"satchel ended with {child.returncode} before it was idle{last(lines)}")
            if time.monotonic() > deadline:
                raise Invalid(f"never said it was idle{last(lines)}")
            time.sleep(0.05)
        time.sleep(IDLE_SETTLE)
        before = cpu_secs(child)
        time.sleep(IDLE_WINDOW)
        after = cpu_secs(child)
        if child.poll() is not None or before is None or after is None:
            raise Invalid("couldn't read its CPU time")
        return after - before
    finally:
        end(child)


# ---- What it runs on -----------------------------------------------------------------------------


def make_big(folder):
    """ENTRIES entries: a few hundred folders and files with mixed names and extensions."""
    exts = ["jpg", "txt", "pdf", "rs", "mp3", "png", "md", "zip"]
    folder.mkdir(parents=True)
    for i in range(ENTRIES):
        n = i % 40
        if n == 0:
            (folder / f"Folder {i}").mkdir()
        elif n % 3 == 0:
            (folder / f"IMG_{i:05}.{exts[i % 8]}").write_bytes(b"x")
        elif n % 3 == 1:
            (folder / f"notes {i} draft.{exts[i // 3 % 8]}").write_bytes(b"x")
        else:
            (folder / f"report-{i // 7}-v{i % 7}.{exts[i // 5 % 8]}").write_bytes(b"x")


def make_files(folder):
    """ENTRIES files and no folders, which sort first: → would select one and read it."""
    folder.mkdir()
    for i in range(ENTRIES):
        (folder / f"IMG_{i:05}.jpg").write_bytes(b"x")


def make_tree(folder):
    """SEARCH_FILES small files in SEARCH_DIRS folders, two levels deep, named like a project's."""
    names, exts = ["report", "IMG", "notes", "draft", "main", "photo"], ["txt", "jpg", "md", "rs", "png", "pdf"]
    per = SEARCH_FILES // SEARCH_DIRS
    for d in range(SEARCH_DIRS):
        sub = folder / f"d{d // 50}" / f"e{d % 50}"
        sub.mkdir(parents=True)
        for i in range(d * per, (d + 1) * per):
            (sub / f"{names[i % 6]}-{i}.{exts[i // 7 % 6]}").write_bytes(b"x")


def make_history(settings):
    """A Jump history of JUMP_FOLDERS folders, two visits to every fifth, spread over a month, so none
    is too old. They needn't exist: Jump ranks what the log says. They're as people have them: under
    the home folder, 2 to 9 levels deep, with short names and long ones, most too long to show whole."""
    words = (
        "Documents|projects|satchel|src|Library|Mobile Documents|com~apple~CloudDocs|clients|acme-corporation|2024|"
        "Q3 reports|photos|Exports|node_modules|packages|components|build|release|notes|music|Archive|drafts|"
        "design-system|tokens|Downloads"
    ).split("|")
    rng, now, home, lines = random.Random(1), int(time.time()), pathlib.Path.home(), []
    for i in range(JUMP_FOLDERS):
        path = home.joinpath(*(rng.choice(words) for _ in range(2 + i % 8)))
        path = path.with_name(f"{path.name}-{i}")
        lines.append(f"{now - i * 517 % (30 * 86_400)}\t{1 + (i % 5 == 0)}\t{path}\n")
    folder = settings / "config" / CONFIG
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "history.log").write_text("".join(lines), encoding="utf-8", newline="\n")


ZIGZAG = sorted(range(64), key=lambda i: (i // 8 + i % 8, i // 8 if (i // 8 + i % 8) % 2 else i % 8))
QUANT = (
    "16 11 10 16 24 40 51 61 12 12 14 19 26 58 60 55 14 13 16 24 40 57 69 56 14 17 22 29 51 87 80 62 "
    "18 22 37 56 68 109 103 77 24 35 55 64 81 104 113 92 49 64 78 87 103 121 120 101 72 92 95 98 112 100 103 99"
)
# The Huffman codes nearly every JPEG uses: how many there are of each length, and what they stand for.
DC_LENGTHS, DC = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], bytes(range(12))
AC_LENGTHS = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125]
AC = bytes.fromhex(
    "0102030004110512213141061351610722711432 8191a1082342b1c11552d1f02433627282 090a161718191a25262728292a"
    "3435363738393a434445464748494a535455565758595a636465666768696a737475767778797a838485868788898a"
    "92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9da"
    "e1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9fa"
)


def codes(lengths, symbols):
    out, code, at = {}, 0, 0
    for length, n in enumerate(lengths, 1):
        for s in symbols[at : at + n]:
            out[s] = f"{code:0{length}b}"
            code += 1
        at += n
        code <<= 1
    return out


def jpeg(w, h, color, noise):
    """A photo-like JPEG as its (head, scan): `color(x, y)` is each 8 × 8 block's middle, and each has
    camera noise over it when `noise`. It's written from its frequencies, since nothing Python comes
    with makes JPEGs and a pixel at a time would take minutes."""
    rng = random.Random(w)
    dc, ac = codes(DC_LENGTHS, DC), codes(AC_LENGTHS, AC)
    quant = [max(1, (int(q) * 30 + 50) // 100) for q in QUANT.split()]
    zz = [quant[i] for i in ZIGZAG]

    def bits(v):
        n = abs(v).bit_length()
        return n, f"{v if v > 0 else v + (1 << n) - 1:0{n}b}" if n else ""

    def grain():
        out, run = [], 0
        for q in zz[1:]:
            v = round(rng.gauss(0, 9) / q)
            if v == 0:
                run += 1
                continue
            out.append(ac[0xF0] * (run // 16))
            n, text = bits(v)
            out.append(ac[run % 16 << 4 | n] + text)
            run = 0
        return "".join(out) + (ac[0] if run else "")

    grains = [grain() for _ in range(256)] if noise else [ac[0]]
    was, out = [0, 0, 0], []
    for y in range(4, h + 4, 8):
        for x in range(4, w + 4, 8):
            r, g, b = color(min(x, w - 1), min(y, h - 1))
            luma = 0.299 * r + 0.587 * g + 0.114 * b
            for i, v in enumerate((luma - 128, (b - luma) * 0.564, (r - luma) * 0.713)):
                v = round(max(-127, min(127, v)) * 8 / zz[0])
                n, text = bits(v - was[i])
                was[i] = v
                out.append(dc[n] + text + (rng.choice(grains) if i == 0 else ac[0]))
    scan = "".join(out)
    scan += "1" * (-len(scan) % 8)
    scan = int(scan, 2).to_bytes(len(scan) // 8, "big").replace(b"\xff", b"\xff\x00")

    def head(tint=0):
        """`tint` makes the same picture in other colours, so no two of many files are alike."""
        luma, cb, cr = list(zz), list(zz), list(zz)
        cb[0], cr[0], luma[1], luma[2] = (q + (tint >> 3 * i) % 8 for i, q in enumerate((zz[0], zz[0], zz[1], zz[2])))
        part = lambda mark, body: struct.pack(">BBH", 0xFF, mark, len(body) + 2) + body
        return (
            b"\xff\xd8"
            + part(0xE0, b"JFIF\0\1\1\0\0\1\0\1\0\0")
            + b"".join(part(0xDB, bytes([i, *t])) for i, t in enumerate((luma, cb, cr)))
            + part(0xC0, struct.pack(">BHHB", 8, h, w, 3) + bytes([1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 2]))
            + part(0xC4, bytes([0x00, *DC_LENGTHS]) + DC)
            + part(0xC4, bytes([0x10, *AC_LENGTHS]) + AC)
            + part(0xDA, bytes([3, 1, 0, 2, 0, 3, 0, 0, 63, 0]))
        )

    return head, scan + b"\xff\xd9"


def png(w, h, color):
    chunk = lambda kind, body: struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    rows = b"".join(b"\0" + bytes(c for x in range(w) for c in color(x, y)) for y in range(h))
    header = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def make_photos(folder):
    """PHOTOS photo-like JPEGs of 1600 × 1200, a few hundred KB each."""
    folder.mkdir()
    head, scan = jpeg(1600, 1200, lambda x, y: (x * 255 // 1600, y * 255 // 1200, 128), True)
    for i in range(PHOTOS):
        (folder / f"IMG_{i:04}.jpg").write_bytes(head(i) + scan)


def make_preview(folder):
    """`a.txt`, 300 KB of text, and `b.jpg`, a photo-like JPEG of 4000 × 3000."""
    folder.mkdir()
    line = lambda i: f"{i:06}\tfn line_{i}() -> usize {{ {i * 7 % 1000} }} // some code-like text\n"
    (folder / "a.txt").write_text("".join(map(line, range(6_000)))[:300_000], newline="\n")

    def color(x, y):
        disc = (x // 250 + y // 250) % 3 * 40
        return x * 255 // 4000 + disc // 2, y * 255 // 3000, 160 - disc

    head, scan = jpeg(4000, 3000, color, True)
    (folder / "b.jpg").write_bytes(head() + scan)


def make_idle(folder):
    """A few small JPEGs and PNGs, so the icon view decodes thumbnails, and text files."""
    folder.mkdir()
    for i in range(4):
        color = lambda x, y, i=i: (x * 255 // 96, y * 255 // 64, i * 60)
        head, scan = jpeg(96, 64, color, False)
        (folder / f"photo-{i}.jpg").write_bytes(head() + scan)
        (folder / f"picture-{i}.png").write_bytes(png(96, 64, color))
        (folder / f"notes-{i}.txt").write_text("idle\n", newline="\n")


# ---- The bench -----------------------------------------------------------------------------------


def percentile(sorted_ms, p):
    """The nearest rank."""
    return sorted_ms[max(1, math.ceil(p / 100 * len(sorted_ms))) - 1]


def table(all_ms, ran):
    print(f"{'measure':<36} {'n':>5} {'median':>9} {'p95':>9} {'budget':>8}  result (submission proxy)")
    for mode, measure, name, budget in MEASURES:
        ms = sorted(all_ms.get(measure, []))
        if not ms:
            if mode in ran:
                print(f"{name:<36} {0:>5}")
            continue
        median, p95 = percentile(ms, 50), percentile(ms, 95)
        verdict = "" if budget is None else "under" if p95 < budget else "p95 over" if median < budget else "OVER"
        limit = "" if budget is None else f"{budget:.0f} ms"
        print(f"{name:<36} {len(ms):>5} {median:>6.1f} ms {p95:>6.1f} ms {limit:>8}  {verdict}")


def middle(items):
    return sorted(items)[len(items) // 2] if items else None


def main():
    p = argparse.ArgumentParser(usage=__doc__.split("\n\n")[1], add_help=True)
    p.add_argument("runs", nargs="?", type=int, default=10)
    p.add_argument("rounds", nargs="?", type=int, default=10)
    p.add_argument("--bin", required=True, type=pathlib.Path)
    for flag in ("keep", "all-columns"):
        p.add_argument(f"--{flag}", action="store_true")
    for flag in ("tabs", "preview", "jump", "search", "rename", "grid", "tiles", "columns", "window", "pace", "gap"):
        p.add_argument(f"--{flag}", type=int, default=0)
    p.add_argument("--idle", type=int, default=1)
    a = p.parse_args()
    if a.runs < 0 or a.rounds < 1:
        p.error("a run needs a round")
    exe = a.bin.resolve()
    if not exe.exists():
        p.error(f"there's no {exe}")
    if display_asleep():
        print("WARNING: the display is asleep: windows never count as visible, so runs hang or mean nothing.", file=sys.stderr)

    root = pathlib.Path(tempfile.mkdtemp(prefix="satchel-bench-")).resolve()
    try:
        return bench(a, exe, root)
    finally:
        if a.keep:
            print(f"kept {root}")
        else:
            shutil.rmtree(root, ignore_errors=True)


def bench(a, exe, root):
    big = root / "big"
    make_big(big)
    if a.all_columns:
        for settings in ("dirs", "dirs-jump", "dirs-columns", "dirs-idle"):
            folder = root / settings / "config" / CONFIG
            folder.mkdir(parents=True)
            shown = '["kind", "extension", "size", "modified", "created", "permissions"]'
            (folder / "columns.toml").write_text(f"shown = {shown}\n", newline="\n")
    # (mode, runs, folder), after what each needs is made.
    plan = [("nav", a.runs, big), ("tabs", a.tabs, big)]
    if a.preview:
        make_preview(root / "preview")
        plan.append(("preview", a.preview, root / "preview"))
    if a.jump:
        make_history(root / "dirs-jump")
        plan.append(("jump", a.jump, big))
    if a.search:
        make_tree(root / "tree")
        plan.append(("search", a.search, root / "tree"))
    plan.append(("rename", a.rename, big))
    if a.grid:
        make_photos(root / "photos")
        plan += [("grid", a.grid, big), ("photos", a.grid, root / "photos")]
    plan += [("window", a.window, big), ("tiles", a.tiles, big)]
    if a.columns:
        make_files(root / "colbig")
        # This folder is the sidebar's one place, so the columns start there and not at the disk's root,
        # through a temp folder of any size.
        folder = root / "dirs-columns" / "config" / CONFIG
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "settings.json").write_text(json.dumps({"general": {"places": [str(root)]}}), encoding="utf-8")
        plan.append(("columns", a.columns, root / "colbig"))

    logs, all_ms, invalid, first = {}, {}, [], None
    for mode, runs, folder in plan:
        for run in range(runs):
            try:
                log = run_once(exe, folder, a.rounds, mode, a.pace, a.gap)
            except Invalid as e:
                print(f"{mode} run {run}: INVALID: {e}", file=sys.stderr)
                invalid.append(f"{mode} {run}")
                continue
            logs.setdefault(mode, []).append((run, log))
            left_out = ()
            if mode == "nav" and run == 0 and runs > 1:
                first, left_out = (log.got["cold"][0], log.got["main"][0]), ("cold", "main")
            for of, measure, _, _ in MEASURES:
                if of == mode and measure not in left_out:
                    all_ms.setdefault(measure, []).extend(log.got.get(measure, []))

    idle, idle_over = [], []
    if a.idle:
        make_idle(root / "idle")
        for view, two in [("list", False), ("icons", False), ("tiles", False), ("columns", False), ("list", True)] * a.idle:
            name = f"{view}, 2 windows" if two else view
            try:
                secs = idle_once(exe, root / "idle", view, two)
                idle.append(f"{name} {secs:.2f} s")
                if secs > IDLE_MAX_CPU:
                    idle_over.append(f"{name} {secs:.2f} s")
            except Invalid as e:
                print(f"idle run ({name}): INVALID: {e}", file=sys.stderr)
                idle_over.append(f"{name} invalid")

    print(f"{platform.system()} {platform.machine()} · {a.runs} runs × {a.rounds} rounds · {ENTRIES} entries")
    table(all_ms, {mode for mode, runs, _ in plan if runs})
    of = lambda mode: [log for _, log in logs.get(mode, [])]
    same = lambda mode: sum(log.same_frame for log in of(mode))
    if a.tabs:
        print(f"tab switches whose listing was in the key's own frame: {same('tabs')} of {len(all_ms.get('tab', []))}")
    if a.jump:
        opens = len(all_ms.get("jump_cold", [])) + len(all_ms.get("jump_warm", []))
        print(f"Jump opens whose rows were in the key's own frame: {same('jump')} of {opens}")
    if a.search:
        found, visited = middle([f for log in of("search") for f in log.found]) or (0, 0)
        streamed = len(all_ms.get("search_key", []))
        print(f"search walks: {found} found of {visited} items each (median); {streamed} ↓ keys while streaming")
    if a.grid:
        thumbs = middle([t for log in of("photos") for t in log.thumbs]) or 0
        keys = f"{len(all_ms.get('photos_key', []))} of {a.rounds * 2 * a.grid}"
        print(f"grid photos: {thumbs} thumbnails on the first screen (median); {keys} keys while thumbnails were decoding")
    if a.window:
        print(f"new windows whose listing was in their first frame: {same('window')} of {len(all_ms.get('window', []))}")
    if first:
        print(f"* first run left out: {first[0]:.0f} ms cold, {first[1]:.0f} ms of it from main")
    if a.runs:
        nav = logs.get("nav", [])
        print("each run, cold/main ms:", " ".join(f"{g['cold'][0]:.0f}/{g['main'][0]:.0f}" for g in (log.got for _, log in nav)))
        late = [f"run {run}: {log.first_listing:.0f} ms from main" for run, log in nav if log.first_listing is not None]
        print(f"listing in the first frame: {len(nav) - len(late)} of {len(nav)} runs" + (f" (late: {', '.join(late)})" if late else ""))
    print("Times end when the frame is submitted to the GPU (a proxy): pixels reach the screen at least one refresh later.")
    if a.idle:
        print(
            f"idle CPU over {IDLE_WINDOW:.0f} s in each view, after switching to it and ↓: {', '.join(idle)}"
            f" (at most {IDLE_MAX_CPU} s)" + (f"  OVER: {', '.join(idle_over)}" if idle_over else "")
        )
    if invalid:
        print(f"INVALID: {', '.join(invalid)}; see above. These numbers don't count.")
    if idle_over:
        print(f"IDLE OVER: an idle window used CPU ({', '.join(idle_over)}); NORTHSTAR: idle means idle.")
    return 1 if invalid or idle_over else 0


if __name__ == "__main__":
    sys.exit(main())
