#!/usr/bin/env python3
"""Datasheet curve digitizer.

Extracts numeric curves from manufacturer datasheet PDFs (graininess,
characteristic, spectral-sensitivity, reciprocity, MTF ...). Uses ghostscript
to rasterise and ImageMagick to convert pixels, so it needs no Python imaging
libraries.

Pipeline
--------
  1. render  : PDF page -> PNG at a chosen DPI
  2. detect  : find the plot frame (long dark horizontal/vertical lines)
  3. digitize: trace the curve(s) inside a plot box and convert pixel -> data units
  4. overlay : draw the digitised points back on the image for visual verification

Axis value ranges (e.g. x = log exposure 0..4) are supplied on the command line
after inspecting the chart. By default the data y-axis is assumed to increase
upward (top of the box = YMAX, bottom = YMIN); pass ``--no-invert-y`` for axes
whose values increase downward.

Examples
--------
  python3 digitize_curve.py render datasheet.pdf 5 600 page5.png
  python3 digitize_curve.py detect page5.png
  python3 digitize_curve.py digitize page5.png --box 380 260 1180 900 \\
      --xdata 0 4 --ydata 0 3 --channel dark --out curve.csv
  python3 digitize_curve.py overlay page5.png --box 380 260 1180 900 \\
      --xdata 0 4 --ydata 0 3 --out overlay.png
"""
import argparse
import os
import subprocess  # nosec B404
import sys
import tempfile

# ---------------------------------------------------------------- tool runner
# Commands are fixed argv lists (gs/magick) built by this developer CLI; no shell is used.


def run(cmd, **kw):
    try:
        return subprocess.run(cmd, check=True, capture_output=True, **kw)  # nosec B603
    except FileNotFoundError as exc:
        raise SystemExit(f"Required tool not found on PATH: {cmd[0]}") from exc


# ---------------------------------------------------------------- pixel loading


def _read_pnm_header(data, pos=0):
    """Parse a PNM header; return (magic, width, height, maxval, data_offset)."""
    tokens = []
    while len(tokens) < 4:
        while pos < len(data) and data[pos:pos + 1].isspace():
            pos += 1
        if pos >= len(data):
            raise ValueError("truncated PNM header")
        if data[pos:pos + 1] == b"#":
            while pos < len(data) and data[pos:pos + 1] != b"\n":
                pos += 1
            continue
        start = pos
        while pos < len(data) and not data[pos:pos + 1].isspace():
            pos += 1
        tokens.append(data[start:pos])
    magic = tokens[0]
    try:
        width = int(tokens[1])
        height = int(tokens[2])
        maxval = int(tokens[3])
    except ValueError as exc:
        raise ValueError("invalid PNM header values") from exc
    if width <= 0 or height <= 0 or maxval <= 0:
        raise ValueError("invalid PNM dimensions or maxval")
    pos += 1  # single whitespace byte after maxval
    return magic, width, height, maxval, pos


def parse_pnm(data):
    """Parse a binary P5/P6 PNM byte string."""
    magic, width, height, maxval, pos = _read_pnm_header(data)
    if maxval != 255:
        raise ValueError(f"only 8-bit PNM supported (maxval={maxval})")
    channels = 3 if magic == b"P6" else 1 if magic == b"P5" else 0
    if channels == 0:
        raise ValueError(f"expected P5/P6 PNM, got {magic!r}")
    expected = width * height * channels
    pixels = data[pos:pos + expected]
    if len(pixels) != expected:
        raise ValueError("truncated PNM pixel data")
    return magic, width, height, pixels


def magick_to_pnm(png, grayscale=False):
    cmd = ["magick", png]
    if grayscale:
        cmd += ["-colorspace", "Gray"]
    cmd += ["-depth", "8", "pgm:-" if grayscale else "ppm:-"]
    return run(cmd).stdout


# ---------------------------------------------------------------- commands


def cmd_render(args):
    run([
        "gs", "-q", "-dNOPAUSE", "-dBATCH", "-dSAFER", "-sDEVICE=png16m",
        f"-r{args.dpi}", f"-dFirstPage={args.page}", f"-dLastPage={args.page}",
        f"-sOutputFile={args.out}", args.pdf,
    ])
    print(f"rendered {args.pdf} page {args.page} @ {args.dpi}dpi -> {args.out}")


def _group_lines(fraction, threshold):
    hits = [i for i, f in enumerate(fraction) if f >= threshold]
    groups = []
    for i in hits:
        if groups and i - groups[-1][-1] <= 2:
            groups[-1].append(i)
        else:
            groups.append([i])
    return [int(sum(g) / len(g)) for g in groups]


def cmd_detect(args):
    _magic, w, h, px = parse_pnm(magick_to_pnm(args.png, grayscale=True))
    dark = args.dark
    rows = [sum(1 for x in range(w) if px[y * w + x] < dark) / w for y in range(h)]
    cols = [sum(1 for y in range(h) if px[y * w + x] < dark) / h for x in range(w)]
    hl = _group_lines(rows, args.line_thr)
    vl = _group_lines(cols, args.line_thr)
    print(f"image {w}x{h}")
    print(f"horizontal frame lines (y): {hl}")
    print(f"vertical frame lines (x):   {vl}")
    if hl and vl:
        print(f"suggested box: {vl[0]} {hl[0]} {vl[-1]} {hl[-1]}")


def _classify(r, g, b, channel, dark):
    lum = (r + g + b) / 3
    if channel == "dark":
        return lum < dark
    if channel == "r":
        return r - max(g, b) > 25 and lum < 250
    if channel == "g":
        return g - max(r, b) > 25 and lum < 250
    if channel == "b":
        return b - max(r, g) > 25 and lum < 250
    return lum < dark


def _trace(px, w, h, box, xdata, ydata, channel, dark, invert_y):
    x0, y0o, x1, y1o = box
    y0, y1 = y0o + 3, y1o - 3          # inset to ignore the plot border
    span = y1 - y0 + 1
    pts = []
    for x in range(x0 + 2, x1 - 1):
        rows = []
        for y in range(y0, y1 + 1):
            i = (y * w + x) * 3
            if _classify(px[i], px[i + 1], px[i + 2], channel, dark):
                rows.append(y)
        if not rows:
            continue
        # A curve is a thin line; a column that is mostly dark is a frame/grid line.
        if len(rows) > 0.5 * span:
            continue
        y = sorted(rows)[len(rows) // 2]
        fx = (x - x0) / max(1, (x1 - x0))
        fy = (y - y0o) / max(1, (y1o - y0o))
        dx = xdata[0] + fx * (xdata[1] - xdata[0])
        if invert_y:
            dy = ydata[1] - fy * (ydata[1] - ydata[0])
        else:
            dy = ydata[0] + fy * (ydata[1] - ydata[0])
        pts.append((dx, dy, x, y))
    return pts, (w, h)


def _runs(px, w, x, y0, y1, channel, dark):
    """Return [(start,end)] pixel rows that are dark in column x."""
    runs = []
    start = None
    for y in range(y0, y1 + 1):
        i = (y * w + x) * 3
        on = _classify(px[i], px[i + 1], px[i + 2], channel, dark)
        if on and start is None:
            start = y
        elif not on and start is not None:
            runs.append((start, y - 1))
            start = None
    if start is not None:
        runs.append((start, y1))
    return runs


def _trace_multi(px, w, h, box, xdata, ydata, channel, dark, invert_y,
                 tol=15, min_points=30, min_range=0.0):
    """Trace several curves at once by tracking dark segments across columns."""
    x0, y0o, x1, y1o = box
    y0, y1 = y0o + 3, y1o - 3          # inset to ignore the plot border
    span = y1 - y0 + 1
    # minimum vertical extent (pixels) a trace must have to count as a curve
    min_px = min_range / max(1e-6, (ydata[1] - ydata[0])) * (y1o - y0o)
    traces = []  # list of [(x, midy)]
    for x in range(x0 + 2, x1 - 1):
        runs = [r for r in _runs(px, w, x, y0, y1, channel, dark) if (r[1] - r[0] + 1) < 0.5 * span]
        mids = [(a + b) / 2.0 for a, b in runs]
        used = set()
        for tr in traces:
            last = tr[-1][1]
            best, bestd = None, tol
            for i, m in enumerate(mids):
                if i in used:
                    continue
                d = abs(m - last)
                if d < bestd:
                    bestd, best = d, i
            if best is not None:
                used.add(best)
                tr.append((x, mids[best]))
        for i, m in enumerate(mids):
            if i not in used:
                traces.append([(x, m)])
    traces = [t for t in traces if len(t) >= min_points
              and (max(p[1] for p in t) - min(p[1] for p in t)) >= min_px]
    # merge traces that follow the same line (a thick/anti-aliased stroke can split)
    traces.sort(key=len, reverse=True)
    merged = []
    for tr in traces:
        ymap = {x: y for x, y in tr}
        attached = False
        for m in merged:
            my = {x: y for x, y in m}
            shared = [x for x, _ in tr if x in my]
            if len(shared) < 0.3 * len(tr):
                continue
            close = sum(1 for x in shared if abs(ymap[x] - my[x]) <= 6)
            if close >= 0.7 * len(shared):
                m.extend((x, y) for x, y in tr if x not in my)
                m.sort()
                attached = True
                break
        if not attached:
            merged.append(list(tr))
    traces = merged
    traces.sort(key=lambda t: t[0][1] + t[-1][1])
    out = []
    for ci, tr in enumerate(traces):
        pts = []
        for x, y in tr:
            fx = (x - x0) / max(1, (x1 - x0))
            fy = (y - y0o) / max(1, (y1o - y0o))
            dx = xdata[0] + fx * (xdata[1] - xdata[0])
            dy = (ydata[1] - fy * (ydata[1] - ydata[0])) if invert_y else (
                ydata[0] + fy * (ydata[1] - ydata[0]))
            pts.append((ci, dx, dy, x, y))
        out.append(pts)
    return out, (w, h)


def apply_masks(png, rects):
    """Whiten annotation regions in a temporary copy; returns (path, temp_path)."""
    if not rects:
        return png, None
    fd, out = tempfile.mkstemp(prefix="fgp-masked-", suffix=".png")
    os.close(fd)
    cmd = ["magick", png, "-fill", "white"]
    for x0, y0, x1, y1 in rects:
        cmd += ["-draw", f"rectangle {x0},{y0} {x1},{y1}"]
    cmd += [out]
    run(cmd)
    return out, out


def _cleanup(path):
    if path:
        try:
            os.unlink(path)
        except OSError:
            pass


def cmd_digitize(args):
    png, temp_path = apply_masks(args.png, args.mask)
    try:
        _magic, w, h, px = parse_pnm(magick_to_pnm(png))
        if args.multi:
            traces, _ = _trace_multi(px, w, h, args.box, args.xdata, args.ydata,
                                     args.channel, args.dark, args.invert_y, args.tol,
                                     args.min_points, args.min_range)
            if not traces:
                print("no curves found - check --box/--channel/--dark", file=sys.stderr)
                sys.exit(2)
            with open(args.out, "w", encoding="utf-8") as fh:
                fh.write("curve,x,y\n")
                for tr in traces:
                    for ci, dx, dy, _, _ in tr:
                        fh.write(f"{ci},{dx:.5f},{dy:.5f}\n")
            print(f"digitised {len(traces)} curves ({[len(t) for t in traces]} points) -> {args.out}")
            return
        pts, _ = _trace(px, w, h, args.box, args.xdata, args.ydata, args.channel,
                        args.dark, args.invert_y)
        if not pts:
            print("no curve pixels found - check --box, --channel, --dark", file=sys.stderr)
            sys.exit(2)
        with open(args.out, "w", encoding="utf-8") as fh:
            fh.write("x,y\n")
            for dx, dy, _, _ in pts:
                fh.write(f"{dx:.5f},{dy:.5f}\n")
        xs = [p[0] for p in pts]
        print(f"digitised {len(pts)} points over x=[{min(xs):.3f},{max(xs):.3f}] -> {args.out}")
    finally:
        _cleanup(temp_path)


def cmd_overlay(args):
    colors = ["magenta", "blue", "red", "green", "orange", "purple"]
    png, temp_path = apply_masks(args.png, args.mask)
    try:
        _magic, w, h, px = parse_pnm(magick_to_pnm(png))
        if args.multi:
            traces, _ = _trace_multi(px, w, h, args.box, args.xdata, args.ydata,
                                     args.channel, args.dark, args.invert_y, args.tol,
                                     args.min_points, args.min_range)
            draw = []
            for tr in traces:
                draw.append(f"stroke {colors[tr[0][0] % len(colors)]}")
                for _ci, _dx, _dy, x, y in tr:
                    draw.append(f"circle {x},{y} {x + 1.5},{y}")
            run(["magick", png, "-fill", "none", "-strokewidth", "1",
                 "-draw", " ".join(draw), args.out])
            print(f"wrote overlay with {len(traces)} curves -> {args.out}")
            return
        pts, _ = _trace(px, w, h, args.box, args.xdata, args.ydata, args.channel,
                        args.dark, args.invert_y)
        draws = [f"circle {x},{y} {x + 1.5},{y}" for _dx, _dy, x, y in pts]
        run(["magick", png, "-fill", "none", "-stroke", "magenta", "-strokewidth", "1",
             "-draw", " ".join(draws), args.out])
        print(f"wrote overlay with {len(pts)} points -> {args.out}")
    finally:
        _cleanup(temp_path)


# ---------------------------------------------------------------- CLI


def _add_common_curve_args(parser):
    parser.add_argument("png")
    parser.add_argument("--box", type=int, nargs=4, required=True, metavar=("X0", "Y0", "X1", "Y1"))
    parser.add_argument("--xdata", type=float, nargs=2, required=True, metavar=("XMIN", "XMAX"))
    parser.add_argument("--ydata", type=float, nargs=2, required=True, metavar=("YMIN", "YMAX"))
    parser.add_argument("--channel", choices=["dark", "r", "g", "b"], default="dark")
    parser.add_argument("--dark", type=int, default=128)
    parser.add_argument(
        "--invert-y",
        action=argparse.BooleanOptionalAction,
        default=True,
        help="map the top of the box to YMAX (default: true; use --no-invert-y for downward axes)",
    )
    parser.add_argument("--multi", action="store_true", help="trace several curves at once")
    parser.add_argument("--tol", type=float, default=15.0, help="max y-jump to follow a curve (px)")
    parser.add_argument("--min-points", dest="min_points", type=int, default=30)
    parser.add_argument("--min-range", dest="min_range", type=float, default=0.0,
                        help="min y-extent (data units) to count as a curve")
    parser.add_argument("--mask", type=int, nargs=4, action="append", default=[],
                        metavar=("X0", "Y0", "X1", "Y1"),
                        help="whiten an annotation region before tracing (repeatable)")
    parser.add_argument("--out", required=True)


def main():
    ap = argparse.ArgumentParser(description="Digitise curves from datasheet PDFs")
    sub = ap.add_subparsers(dest="cmd", required=True)

    r = sub.add_parser("render")
    r.set_defaults(func=cmd_render)
    r.add_argument("pdf")
    r.add_argument("page", type=int)
    r.add_argument("dpi", type=int)
    r.add_argument("out")

    d = sub.add_parser("detect")
    d.set_defaults(func=cmd_detect)
    d.add_argument("png")
    d.add_argument("--dark", type=int, default=128)
    d.add_argument("--line-thr", dest="line_thr", type=float, default=0.6)

    g = sub.add_parser("digitize")
    g.set_defaults(func=cmd_digitize)
    _add_common_curve_args(g)

    o = sub.add_parser("overlay")
    o.set_defaults(func=cmd_overlay)
    _add_common_curve_args(o)

    args = ap.parse_args()
    try:
        args.func(args)
    except subprocess.CalledProcessError as exc:
        stderr = exc.stderr.decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else exc.stderr
        print(f"command failed ({exc.returncode}): {' '.join(map(str, exc.cmd))}\n{stderr}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
