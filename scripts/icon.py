#!/usr/bin/env python3
"""Builds Satchel's icon assets from the Blender render master.

The source is `assets/icon/satchel-1024.png`: a 1024x1024, 8-bit sRGB, RGBA render of the leather
satchel. That is the largest canvas any platform's icon format uses (macOS's .icns goes up to
1024, Linux's hicolor theme to 512, Windows's .ico to 256), so it is kept as the master and every
other size is derived from it. Pure Python (no PIL, no ImageMagick): decodes that PNG, resamples
it on premultiplied alpha with a Lanczos-3 filter for the odd sizes and an exact box-halving mip
chain for the powers of two, and writes PNG, ICO and ICNS files.

    python3 scripts/icon.py                 # assets/icon/: png/satchel-N.png, satchel.ico,
                                            #   satchel-mac-1024.png, Satchel.icns
    python3 scripts/icon.py --icns FILE     # just the .icns at FILE (scripts/package.sh --icns)

`full` fills the canvas (Windows, Linux). `mac` puts the render on macOS's icon grid: the render's
rounded square spans 920 px of the 1024 master, and on macOS's grid the tile is 824 px of 1024
with a 100 px margin, so the whole render is scaled by 824/920 and centred.
"""
import math
import os
import struct
import sys
import zlib

FULL_SIZES = (16, 24, 32, 48, 64, 128, 256, 512)
ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
MAC_SIZES = (16, 32, 64, 128, 256, 512, 1024)

# The render's rounded-square tile is 920 px wide in the 1024 px master; macOS's grid is 824 px.
MAC_SCALE = 824 / 920


def read_png(path):
    """Width, height and RGBA byte rows of an 8-bit, non-interlaced, RGBA PNG."""
    with open(path, "rb") as f:
        b = f.read()
    if b[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{path}: not a PNG")
    pos = 8
    idat = []
    width = height = None
    while pos < len(b):
        (length,) = struct.unpack(">I", b[pos : pos + 4])
        kind = b[pos + 4 : pos + 8]
        body = b[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, depth, color, _, _, interlace = struct.unpack(">IIBBBBB", body)
            if (depth, color, interlace) != (8, 6, 0):
                raise ValueError(f"{path}: need an 8-bit RGBA, non-interlaced PNG (got depth {depth}, color type {color}, interlace {interlace})")
        elif kind == b"IDAT":
            idat.append(body)
        elif kind == b"IEND":
            break
    if width is None:
        raise ValueError(f"{path}: no IHDR chunk")
    raw = zlib.decompress(b"".join(idat))
    stride = width * 4
    rows = []
    prev = bytearray(stride)
    p = 0
    for _ in range(height):
        filter_kind = raw[p]
        p += 1
        line = bytearray(raw[p : p + stride])
        p += stride
        if filter_kind == 1:  # Sub
            for i in range(4, stride):
                line[i] = (line[i] + line[i - 4]) & 255
        elif filter_kind == 2:  # Up
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 255
        elif filter_kind == 3:  # Average
            for i in range(4):
                line[i] = (line[i] + (prev[i] >> 1)) & 255
            for i in range(4, stride):
                line[i] = (line[i] + ((line[i - 4] + prev[i]) >> 1)) & 255
        elif filter_kind == 4:  # Paeth
            for i in range(stride):
                a = line[i - 4] if i >= 4 else 0
                up = prev[i]
                c = prev[i - 4] if i >= 4 else 0
                pred = a + up - c
                pa = abs(pred - a)
                pb = abs(pred - up)
                pc = abs(pred - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else up if pb <= pc else c)) & 255
        elif filter_kind != 0:
            raise ValueError(f"{path}: unknown PNG filter {filter_kind}")
        rows.append(line)
        prev = line
    return width, height, rows


def png(width, height, rows):
    """A PNG (8-bit RGBA) from byte rows."""

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    raw = b"".join(b"\0" + bytes(r) for r in rows)
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico(images):
    """An .ico of PNG images (Windows Vista and later read PNG at every size)."""
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries, data = b"", b""
    for size, blob in images:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset + len(data))
        data += blob
    return out + entries + data


def icns(images):
    """A .icns of PNG elements: (four-byte type, PNG bytes) pairs."""
    body = b"".join(kind + struct.pack(">I", len(data) + 8) + data for kind, data in images)
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def lanczos(x):
    if x == 0:
        return 1.0
    if x <= -3 or x >= 3:
        return 0.0
    px = math.pi * x
    return (math.sin(px) / px) * (math.sin(px / 3) / (px / 3))


def weights(src, dst):
    """Lanczos-3 taps for each destination coordinate, widened on downsizing and normalised."""
    scale = src / dst
    support = 3.0 * max(1.0, scale)
    widen = max(1.0, scale)
    out = []
    for i in range(dst):
        center = (i + 0.5) * scale - 0.5
        lo = max(0, int(math.floor(center - support + 1)))
        hi = min(src, int(math.floor(center + support)) + 1)
        taps = []
        total = 0.0
        for j in range(lo, hi):
            w = lanczos((j - center) / widen)
            if w:
                taps.append((j, w))
                total += w
        out.append([(j, w / total) for j, w in taps])
    return out


def resample(width, height, rows, out_width, out_height):
    """Lanczos-3 resize of RGBA byte rows on premultiplied alpha."""
    hw = weights(width, out_width)
    mid = []
    for y in range(height):
        row = rows[y]
        src = [(row[i], row[i + 1], row[i + 2], row[i + 3]) for i in range(0, width * 4, 4)]
        out_row = []
        for taps in hw:
            r = g = b = a = 0.0
            for j, w in taps:
                sr, sg, sb, sa = src[j]
                af = sa / 255.0
                r += sr * af * w
                g += sg * af * w
                b += sb * af * w
                a += sa * w
            out_row.append((r, g, b, a))
        mid.append(out_row)
    vw = weights(height, out_height)
    out = []
    for taps in vw:
        out_row = bytearray(out_width * 4)
        o = 0
        for x in range(out_width):
            r = g = b = a = 0.0
            for y, w in taps:
                pr, pg, pb, pa = mid[y][x]
                r += pr * w
                g += pg * w
                b += pb * w
                a += pa * w
            if a <= 0.0:
                out_row[o : o + 4] = b"\0\0\0\0"
            else:
                inv = 255.0 / a
                out_row[o] = min(255, max(0, round(r * inv)))
                out_row[o + 1] = min(255, max(0, round(g * inv)))
                out_row[o + 2] = min(255, max(0, round(b * inv)))
                out_row[o + 3] = min(255, max(0, round(a)))
            o += 4
        out.append(out_row)
    return out


def box_half(width, height, rows):
    """Halve an RGBA image by averaging exact 2x2 blocks, on premultiplied alpha."""
    out_width, out_height = width // 2, height // 2
    out = []
    for y in range(0, height, 2):
        top, bottom = rows[y], rows[y + 1]
        out_row = bytearray(out_width * 4)
        o = 0
        for x in range(0, width, 2):
            i = x * 4
            a1, a2, a3, a4 = top[i + 3], top[i + 7], bottom[i + 3], bottom[i + 7]
            a_sum = a1 + a2 + a3 + a4
            if a_sum:
                for c in range(3):
                    v = top[i + c] * a1 + top[i + 4 + c] * a2 + bottom[i + c] * a3 + bottom[i + 4 + c] * a4
                    out_row[o + c] = round(v / a_sum)
                out_row[o + 3] = round(a_sum / 4)
            o += 4
        out.append(out_row)
    return out_width, out_height, out


def halving_chain(width, height, rows, stop):
    """Images at each power-of-two halving from width down to stop."""
    images = {width: rows}
    while width > stop:
        width, height, rows = box_half(width, height, rows)
        images[width] = rows
    return images


def centred(rows, width, height, canvas):
    """Paste RGBA rows (width x height) centred on a transparent canvas x canvas."""
    off = (canvas - width) // 2
    out = [bytearray(canvas * 4) for _ in range(canvas)]
    for y in range(height):
        out[y + off][off * 4 : (off + width) * 4] = rows[y]
    return out


def mac_1024(width, height, rows):
    """The 1024 px render scaled onto macOS's 824 px grid and centred on a 1024 canvas."""
    inner = round(1024 * MAC_SCALE)
    scaled = resample(width, height, rows, inner, inner)
    return centred(scaled, inner, inner, 1024)


def write(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


def main():
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "icon")
    master = os.path.join(root, "satchel-1024.png")
    width, height, src = read_png(master)
    if (width, height) != (1024, 1024):
        sys.exit(f"{master}: expected 1024x1024, got {width}x{height}")

    mac = mac_1024(width, height, src)
    mac_rows = halving_chain(1024, 1024, mac, 16)
    mac_pngs = {n: png(n, n, mac_rows[n]) for n in MAC_SIZES}
    mac_icns = [
        (b"icp4", mac_pngs[16]),
        (b"icp5", mac_pngs[32]),
        (b"icp6", mac_pngs[64]),
        (b"ic07", mac_pngs[128]),
        (b"ic08", mac_pngs[256]),
        (b"ic09", mac_pngs[512]),
        (b"ic10", mac_pngs[1024]),
        (b"ic11", mac_pngs[32]),
        (b"ic12", mac_pngs[64]),
        (b"ic13", mac_pngs[256]),
        (b"ic14", mac_pngs[512]),
    ]

    if len(sys.argv) >= 2 and sys.argv[1] == "--icns":
        if len(sys.argv) > 3:
            sys.exit(__doc__)
        out = sys.argv[2] if len(sys.argv) == 3 else os.path.join(root, "Satchel.icns")
        write(out, icns(mac_icns))
        return
    if len(sys.argv) != 1:
        sys.exit(__doc__)

    # Full canvas (Windows, Linux): powers of two from the exact box-halving chain, 48 and 24
    # from the nearest smaller power of two with Lanczos (close enough in scale to keep detail).
    chain = halving_chain(width, height, src, 16)
    full_rows = {n: chain[n] for n in (16, 32, 64, 128, 256, 512)}
    full_rows[48] = resample(128, 128, chain[128], 48, 48)
    full_rows[24] = resample(64, 64, chain[64], 24, 24)
    full_pngs = {n: png(n, n, full_rows[n]) for n in FULL_SIZES}

    for n in FULL_SIZES:
        write(os.path.join(root, "png", f"satchel-{n}.png"), full_pngs[n])
    write(os.path.join(root, "satchel.ico"), ico([(n, full_pngs[n]) for n in ICO_SIZES]))
    write(os.path.join(root, "satchel-mac-1024.png"), mac_pngs[1024])
    write(os.path.join(root, "Satchel.icns"), icns(mac_icns))


if __name__ == "__main__":
    main()
