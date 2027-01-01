#!/usr/bin/env python3
"""Native walkthrough smoke test for FilmGrainPro (macOS/Linux, stdlib only).

Run from film-grain-generator after building the frontend and debug binary:

    npm run build
    cargo build --locked --offline --manifest-path src-tauri/Cargo.toml
    python3 scripts/native_smoke.py

The script serves dist/ on 127.0.0.1:1420, starts the debug binary with a
temporary HOME (downloads go to an isolated Downloads folder), drives the real
webview through a local injected script, checks the Fit chart circles, loading
bar geometry, catalogue/provenance panels, stock switching, zoom, and saves,
then validates the exported PNG headers. Nothing is written into the repo.
"""
import json
import os
import struct
import sys
import tempfile
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from subprocess import Popen
from threading import Event, Thread
from urllib.parse import unquote

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
BINARY = ROOT / "src-tauri" / "target" / "debug" / "filmgrainpro"
PORT = 1420

SMOKE_JS = r"""
const el = (id) => document.getElementById(id);
const send = (body, url = '/test') => fetch(url, { method: 'POST', body });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (test, ms = 30000, label = '') => {
    const start = performance.now();
    while (performance.now() - start < ms) {
        try { if (test()) return; } catch (e) {}
        await wait(25);
    }
    throw Error('timeout ' + label + ' ' + el('previewInfo').textContent);
};
const idle = () => {
    const save = el('saveCompositeBtn');
    return el('loadingBar').style.display === 'none' &&
        (save.hidden ? !el('saveBtn').disabled : !save.disabled);
};
const settle = async (action) => {
    action();
    await wait(80);
    await until(idle, 30000, 'render');
    await wait(80);
};
const change = (id, value) => settle(() => {
    el(id).value = value;
    el(id).dispatchEvent(new Event('change'));
});
const rect = (node) => {
    const r = node.getBoundingClientRect();
    return { x: r.x, y: r.y, w: r.width, h: r.height };
};
const overlap = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

window.addEventListener('DOMContentLoaded', async () => {
    try {
        await until(() => el('filmStock').options.length > 10, 20000, 'load');
        await wait(100);
        await until(idle, 30000, 'initial render');
        const out = {};
        const labelFor = (select) => select.closest('.csd').querySelector('.csd-label').textContent;
        const checkSelectLabels = (where) => {
            for (const select of document.querySelectorAll('select.csd-native')) {
                const expected = select.options[select.selectedIndex]?.textContent ?? '';
                const actual = labelFor(select);
                if (actual !== expected) {
                    throw Error(`select label desync (${where}) #${select.id}: "${actual}" != "${expected}"`);
                }
            }
        };

        // Two workflows and direct controls (no presets).
        const workflowOptions = [...el('workflow').options].map((o) => o.textContent).join('|');
        if (workflowOptions !== 'Film Simulation|Grain Overlay') throw Error('workflows: ' + workflowOptions);
        if (el('workflow').value !== 'layered') throw Error('default workflow is not Film Simulation');
        if (el('preset')) throw Error('preset selector unexpectedly present');

        // Loading-bar overlay must stay inside the preview viewport and clear of all controls.
        el('loadingBar').style.display = 'flex';
        el('loadingBar').style.opacity = 1;
        el('loadingProgress').style.width = '45%';
        await wait(120);
        const bar = rect(el('loadingBar'));
        const viewport = rect(el('previewViewport'));
        out.loadingBar = bar;
        if (!(bar.x >= viewport.x && bar.y >= viewport.y && bar.x + bar.w <= viewport.x + viewport.w &&
              bar.y + bar.h <= viewport.y + viewport.h)) throw Error('loading bar leaves preview viewport');
        for (const sel of ['.top-bar', '.controls']) {
            if (overlap(bar, rect(document.querySelector(sel)))) throw Error('loading bar overlaps ' + sel);
        }
        for (const node of document.querySelectorAll('button,select,input,textarea,summary')) {
            if (node.offsetParent !== null && node !== el('loadingBar') && overlap(bar, rect(node))) {
                throw Error('loading bar overlaps #' + (node.id || node.className));
            }
        }
        el('loadingBar').style.display = 'none';

        // Programmatic select sync: Black/Alpha force the workflow to Grain
        // Overlay, and returning to Film Simulation resets the preview background.
        for (const isolatedMode of ['black', 'alpha']) {
            await change('previewMode', isolatedMode);
            if (el('workflow').value !== 'plate') throw Error(isolatedMode + ' did not switch workflow to plate');
            if (labelFor(el('workflow')) !== 'Grain Overlay') {
                throw Error(isolatedMode + ': workflow trigger stale: ' + labelFor(el('workflow')));
            }
            await change('workflow', 'layered');
            if (el('previewMode').value !== 'chart') throw Error(isolatedMode + ' exit did not reset previewMode to chart');
            if (labelFor(el('previewMode')) !== 'Photographic test chart') {
                throw Error(isolatedMode + ': previewMode trigger stale: ' + labelFor(el('previewMode')));
            }
        }
        // Reset All must synchronize every enhanced select's visible label.
        await change('filmStock', 'Kodak Portra 400');
        await change('comparison', 'stock');
        await change('compareStock', 'CineStill BwXX');
        await change('format', 'tiff16');
        el('resetAllBtn').click();
        await wait(150);
        await until(idle, 30000, 'label reset');
        checkSelectLabels('reset all');
        await change('format', 'png16');
        checkSelectLabels('after reset');

        // Fit-view chart geometry: the clean source is drawn at Fit through the
        // preview resampler. Check the largest highlight circle's centroid, radii and area.
        await change('previewMode', 'chart');
        await change('previewZoom', 'fit');
        await change('comparison', 'source');
        el('split').value = 100;
        el('split').dispatchEvent(new Event('input'));
        await wait(300);
        await until(() => !el('saveCompositeBtn').disabled || !el('saveBtn').disabled, 20000, 'fit source');
        await wait(200);
        const canvas = el('grainCanvas');
        const ctx = canvas.getContext('2d');
        const img = ctx.getImageData(0, 0, canvas.width, canvas.height);
        const scale = canvas.width / 1536;
        const cx0 = 0.922 * 1536 * scale;
        const cy0 = 0.86 * 1024 * scale;
        const r0 = 0.05 * 1024 * scale;
        const reach = Math.ceil(r0 + 5);
        let mass = 0, mx = 0, my = 0, mxx = 0, myy = 0;
        for (let y = Math.max(0, Math.floor(cy0 - reach)); y < Math.min(canvas.height, Math.ceil(cy0 + reach)); y++) {
            for (let x = Math.max(0, Math.floor(cx0 - reach)); x < Math.min(canvas.width, Math.ceil(cx0 + reach)); x++) {
                const g = img.data[(y * canvas.width + x) * 4 + 1];
                const a = Math.max(0, Math.min(1, (g - 11) / 244));
                mass += a; mx += a * (x + 0.5); my += a * (y + 0.5);
                mxx += a * (x + 0.5) * (x + 0.5); myy += a * (y + 0.5) * (y + 0.5);
            }
        }
        const ox = mx / mass, oy = my / mass;
        const rx = 2 * Math.sqrt(Math.max(0, mxx / mass - ox * ox));
        const ry = 2 * Math.sqrt(Math.max(0, myy / mass - oy * oy));
        out.fitCircle = { offsetX: ox - cx0, offsetY: oy - cy0, rx, ry, r0, areaRatio: mass / (Math.PI * r0 * r0) };
        if (Math.abs(ox - cx0) > 0.12 || Math.abs(oy - cy0) > 0.12) throw Error('fit circle centroid shifted ' + JSON.stringify(out.fitCircle));
        if (Math.abs(rx - r0) > 0.12 || Math.abs(ry - r0) > 0.12 || Math.abs(rx - ry) > 0.1) throw Error('fit circle radii ' + JSON.stringify(out.fitCircle));
        if (Math.abs(mass / (Math.PI * r0 * r0) - 1) > 0.02) throw Error('fit circle area ' + JSON.stringify(out.fitCircle));
        el('split').value = 50;
        el('split').dispatchEvent(new Event('input'));
        await change('comparison', 'off');

        // Catalogue and measured-series panels.
        const stocks = [...el('filmStock').options].map((o) => o.value);
        out.stockCount = stocks.length;
        if (stocks.length !== 57 || !stocks.includes('Kodak Aerocolor IV 2460') || !stocks.includes('Agfacolor Vista 200') || !stocks.includes('Fuji Sensia 400') || !stocks.includes('Kodak Ektachrome E200')) {
            throw Error('catalogue count/entries: ' + stocks.length);
        }
        // Film info popover toggles cleanly via circled (i) icon button.
        await change('filmStock', 'Kodak T-Max P3200');
        el('filmInfoBtn').click();
        await wait(80);
        if (el('filmInfoPopover').hidden) throw Error('film info popover did not open');
        if (!el('filmInfoPush').textContent.includes('EI 800 - 6400') || !el('filmInfoResolving').textContent.startsWith('40 / 125')) {
            throw Error('T-Max P3200 metadata: ' + el('filmInfoPush').textContent + ' / ' + el('filmInfoResolving').textContent);
        }
        el('filmInfoClose').click();
        await wait(60);
        if (!el('filmInfoPopover').hidden) throw Error('film info popover did not close');
        el('resetAllBtn').click();
        await wait(100);
        await until(idle, 30000, 'reset');
        if (el('workflow').value !== 'layered') throw Error('reset did not return to Film Simulation');
        checkSelectLabels('reset after popover');

        // Uploaded 5669 x 920 image exercises oversampled measured-profile and
        // modelled rendering, native zoom, comparison and 16/8-bit saves.
        const ramp = document.createElement('canvas');
        ramp.width = 5669;
        ramp.height = 920;
        const rctx = ramp.getContext('2d');
        for (const [i, colors] of [['#222d49', '#a7c8e6'], ['#593625', '#eab690'], ['#262626', '#dfdfdf']].entries()) {
            const gradient = rctx.createLinearGradient(2450, 0, 3219, 0);
            gradient.addColorStop(0, colors[0]);
            gradient.addColorStop(1, colors[1]);
            rctx.fillStyle = gradient;
            rctx.fillRect(0, i * 307, 5669, 307);
        }
        for (const x of [2680, 2989]) {
            rctx.fillStyle = '#fff';
            rctx.beginPath();
            rctx.arc(x, 745, 24, 0, Math.PI * 2);
            rctx.fill();
        }
        // Keep the uploaded PNG fully opaque (avoid WebKit gradient alpha 254).
        const rampPixels = rctx.getImageData(0, 0, ramp.width, ramp.height);
        for (let i = 3; i < rampPixels.data.length; i += 4) rampPixels.data[i] = 255;
        rctx.putImageData(rampPixels, 0, 0);
        const files = new DataTransfer();
        files.items.add(new File([await new Promise((r) => ramp.toBlob(r))], 'target.png', { type: 'image/png' }));
        el('imageUpload').files = files.files;
        el('imageUpload').dispatchEvent(new Event('change'));
        await wait(250);
        await until(idle, 40000, 'upload render');
        if (!el('previewMode').value || el('previewMode').value !== 'image') throw Error('upload did not switch preview to image');
        await change('filmStock', 'Kodak Vision3 500T');
        await change('previewZoom', 'native');
        await until(() => el('previewInfo').textContent.includes('100%'), 15000, 'native zoom');
        out.nativeZoom = el('previewInfo').textContent;
        await change('previewZoom', 'fit');
        const save = async (id) => {
            el(id).click();
            await until(() => !el('toast').hidden && el('toast').textContent.length > 0, 15000, 'save toast');
            const msg = el('toast').textContent;
            if (!String(msg).startsWith('Saved to Downloads: ')) throw Error('save failed: ' + msg);
        };
        await save('saveCompositeBtn');
        await change('format', 'tiff16');
        await save('saveCompositeBtn');
        await change('format', 'png16');
        await change('comparison', 'stock');
        await change('compareStock', 'CineStill BwXX');
        if (el('leftName').textContent !== 'CineStill BwXX' || el('rightName').textContent !== 'Kodak Vision3 500T') {
            throw Error('comparison labels');
        }
        await settle(() => {
            el('matchStrength').checked = true;
            el('matchStrength').dispatchEvent(new Event('change'));
        });
        await until(() => !el('strengthMatchInfo').hidden && el('strengthMatchInfo').textContent.startsWith('Matched strength at 18% gray'),
            30000, 'match strength');
        out.matchStrength = el('strengthMatchInfo').textContent;
        await change('comparison', 'off');
        if (!el('strengthMatchInfo').hidden || el('strengthMatchInfo').textContent !== '') {
            throw Error('stale strength info after leaving comparison');
        }
        await change('workflow', 'plate');
        if (el('saveBtn').hidden) throw Error('plate workflow save button');
        await save('saveBtn');
        await save('saveCompositeBtn');
        el('resetAllBtn').click();
        await wait(150);
        await until(idle, 30000, 'final reset');
        if (el('workflow').value !== 'layered') throw Error('final reset workflow');
        checkSelectLabels('final reset');

        // Reopen the saved 16-bit RGB PNG and TIFF through the upload path.
        const saved = await (await fetch('/saved')).json();
        const reopenTargets = [
            saved.find((file) => file.png && file.png.depth === 16 && file.png.color === 2),
            saved.find((file) => file.tiff && file.tiff.samples === 3 && file.tiff.photometric === 2 &&
                file.tiff.bits.every((bits) => bits === 16))
        ];
        if (reopenTargets.some((target) => !target)) throw Error('missing RGB16 PNG or TIFF export: ' + JSON.stringify(saved));
        out.reopened = [];
        for (const target of reopenTargets) {
            const bytes = await (await fetch('/saved/' + encodeURIComponent(target.name))).arrayBuffer();
            const files = new DataTransfer();
            files.items.add(new File([bytes], target.name, { type: target.mime }));
            el('imageUpload').files = files.files;
            el('imageUpload').dispatchEvent(new Event('change'));
            await wait(250);
            await until(() => idle() || el('previewInfo').textContent.startsWith('Could not render:'), 40000, 'reopen ' + target.name);
            if (el('previewInfo').textContent.startsWith('Could not render:')) {
                throw Error('reopen failed for ' + target.name + ': ' + el('previewInfo').textContent);
            }
            if (el('previewMode').value !== 'image') throw Error('reopen did not switch preview to image: ' + target.name);
            await until(() => el('previewInfo').textContent.includes('5669 × 920'), 15000, 'reopen dims');
            out.reopened.push(target.name);
            el('resetAllBtn').click();
            await wait(150);
            await until(idle, 30000, 'reopen reset');
        }
        out.finalInfo = el('previewInfo').textContent;
        await send(JSON.stringify(out));
    } catch (e) {
        await send('FAIL ' + (e && e.message ? e.message + '\n' : '') + (e && e.stack ? e.stack : e));
    }
});
""".encode()


def png_header(path: Path):
    data = path.read_bytes()[:26]
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    w, h = struct.unpack(">II", data[16:24])
    depth, color = data[24], data[25]
    return w, h, depth, color


def tiff_info(path: Path):
    data = path.read_bytes()
    if data[:4] == b"II*\x00":
        endian = "<"
    elif data[:4] == b"MM\x00*":
        endian = ">"
    else:
        return None
    if len(data) < 8:
        return None
    offset = struct.unpack(endian + "I", data[4:8])[0]
    if offset + 2 > len(data):
        return None
    count = struct.unpack(endian + "H", data[offset:offset + 2])[0]
    tags = {}
    for index in range(count):
        pos = offset + 2 + index * 12
        if pos + 12 > len(data):
            return None
        tag, kind, n = struct.unpack(endian + "HHI", data[pos:pos + 8])
        field = data[pos + 8:pos + 12]
        if kind == 3:  # SHORT
            if n == 1:
                values = [struct.unpack(endian + "H", field[:2])[0]]
            else:
                start = struct.unpack(endian + "I", field)[0]
                values = list(struct.unpack(endian + f"{n}H", data[start:start + 2 * n]))
        elif kind == 4:  # LONG
            if n == 1:
                values = [struct.unpack(endian + "I", field)[0]]
            else:
                start = struct.unpack(endian + "I", field)[0]
                values = list(struct.unpack(endian + f"{n}I", data[start:start + 4 * n]))
        else:
            continue
        tags[tag] = values
    return {
        "width": tags.get(256, [0])[0],
        "height": tags.get(257, [0])[0],
        "bits": tags.get(258, []),
        "photometric": tags.get(262, [0])[0],
        "samples": tags.get(277, [1])[0],
    }


def main():
    if not DIST.joinpath("index.html").exists():
        sys.exit("dist/index.html missing; run npm run build first")
    if not BINARY.exists():
        sys.exit("debug binary missing; run cargo build --locked --offline --manifest-path src-tauri/Cargo.toml first")
    os.chdir(DIST)
    done = Event()
    result = ["timeout"]
    saved_dir = {"path": None}

    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if self.path == "/saved":
                files = []
                if saved_dir["path"]:
                    for path in sorted(Path(saved_dir["path"]).iterdir()):
                        png = png_header(path) if path.suffix.lower() == ".png" else None
                        tiff = tiff_info(path) if path.suffix.lower() in (".tif", ".tiff") else None
                        if png or tiff:
                            files.append({
                                "name": path.name,
                                "mime": "image/png" if png else "image/tiff",
                                "png": {"width": png[0], "height": png[1], "depth": png[2], "color": png[3]} if png else None,
                                "tiff": tiff,
                            })
                body = json.dumps(files).encode()
                self.send_response(200)
                self.send_header("Cache-Control", "no-store")
                self.send_header("Content-Type", "application/json")
                self.end_headers()
                self.wfile.write(body)
            elif self.path.startswith("/saved/"):
                name = Path(unquote(self.path[len("/saved/"):])).name
                path = Path(saved_dir["path"] or ".") / name
                if not path.is_file():
                    self.send_response(404)
                    self.end_headers()
                    return
                body = path.read_bytes()
                self.send_response(200)
                self.send_header("Cache-Control", "no-store")
                self.send_header("Content-Type", "image/tiff" if path.suffix.lower() in (".tif", ".tiff") else "image/png")
                self.end_headers()
                self.wfile.write(body)
            elif self.path in ("/", "/index.html", "/smoke.js"):
                script = self.path == "/smoke.js"
                if script:
                    body = SMOKE_JS
                else:
                    body = DIST.joinpath("index.html").read_bytes().replace(
                        b"</body>", b'<script src="/smoke.js"></script></body>'
                    )
                self.send_response(200)
                self.send_header("Cache-Control", "no-store")
                self.send_header(
                    "Content-Type",
                    "application/javascript; charset=utf-8" if script else "text/html; charset=utf-8",
                )
                self.end_headers()
                self.wfile.write(body)
            else:
                super().do_GET()

        def do_POST(self):
            body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
            if self.path == "/test":
                result[0] = body.decode()
                done.set()
            self.send_response(200)
            self.end_headers()

    try:
        server = ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    except OSError as e:
        sys.exit(f"cannot bind 127.0.0.1:{PORT} ({e}); close any existing dev server/harness and retry")
    with tempfile.TemporaryDirectory(prefix="filmgrainpro-smoke-") as home:
        home_path = Path(home)
        downloads = home_path / "Downloads"
        downloads.mkdir()
        saved_dir["path"] = downloads
        Thread(target=server.serve_forever, daemon=True).start()
        process = Popen([str(BINARY)], env={**os.environ, "HOME": str(home_path)})
        try:
            done.wait(110)
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except Exception:
                process.kill()
            server.shutdown()
            server.server_close()
        if result[0].startswith("FAIL") or result[0] in ("timeout", None):
            print(result[0])
            sys.exit(1)
        info = json.loads(result[0])
        saved = {f.name: png_header(f) for f in sorted(downloads.glob("*.png"))}
        headers = sorted((h[2], h[3]) for h in saved.values() if h)
        if headers != [(8, 6), (8, 6), (16, 2)]:
            print("unexpected exported PNGs:", saved)
            sys.exit(1)
        for name, h in saved.items():
            if h[0] <= 0 or h[1] <= 0:
                print("bad PNG dimensions:", name, h)
                sys.exit(1)
        tiffs = {f.name: tiff_info(f) for f in sorted(downloads.iterdir()) if f.suffix.lower() in (".tif", ".tiff")}
        if len(tiffs) != 1:
            print("unexpected exported TIFFs:", tiffs)
            sys.exit(1)
        tiff_name, tiff = next(iter(tiffs.items()))
        if (not tiff or tiff["samples"] != 3 or tiff["photometric"] != 2 or len(tiff["bits"]) != 3
                or any(bits != 16 for bits in tiff["bits"]) or tiff["width"] <= 0 or tiff["height"] <= 0):
            print("bad TIFF header:", tiff_name, tiff)
            sys.exit(1)
        print("PASS")
        print(json.dumps({
            "savedPngs": {k: v for k, v in saved.items()},
            "savedTiffs": {tiff_name: tiff},
            "checks": info,
        }, indent=1))


if __name__ == "__main__":
    main()
