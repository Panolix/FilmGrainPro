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
    throw Error('timeout ' + label + ' ' + el('previewInfo').textContent + ' | ' + el('activeModel').textContent);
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

        // Two workflows and direct controls (no presets).
        const workflowOptions = [...el('workflow').options].map((o) => o.textContent).join('|');
        if (workflowOptions !== 'Film Simulation|Grain Overlay') throw Error('workflows: ' + workflowOptions);
        if (el('workflow').value !== 'layered') throw Error('default workflow is not Film Simulation');
        if (el('preset')) throw Error('preset selector unexpectedly present');

        // Loading-bar overlay must stay inside the preview viewport and clear of all controls.
        el('loadingBar').style.display = 'block';
        el('loadingBar').style.opacity = 1;
        el('loadingProgress').style.width = '45%';
        await wait(120);
        const bar = rect(el('loadingBar'));
        const viewport = rect(el('previewViewport'));
        out.loadingBar = bar;
        if (!(bar.x >= viewport.x && bar.y >= viewport.y && bar.x + bar.w <= viewport.x + viewport.w &&
              bar.y + bar.h <= viewport.y + viewport.h)) throw Error('loading bar leaves preview viewport');
        for (const sel of ['.hero-container > .proof-bar:not(#compareBar)', '.controls', '#filmInfoPanel']) {
            if (overlap(bar, rect(document.querySelector(sel)))) throw Error('loading bar overlaps ' + sel);
        }
        for (const node of document.querySelectorAll('button,select,input,textarea,summary')) {
            if (node.offsetParent !== null && node !== el('loadingBar') && overlap(bar, rect(node))) {
                throw Error('loading bar overlaps #' + (node.id || node.className));
            }
        }
        el('loadingBar').style.display = 'none';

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
        await change('filmStock', 'Kodak Aerocolor IV 2460');
        const devText = el('filmInfoMeasuredDevelopment').textContent;
        if (!devText.includes('8.5 at normal') || !devText.includes('13.0 at +0.32 stops') || !devText.includes('15.5 at +0.64 stops')) {
            throw Error('Aerocolor film panel series: ' + devText);
        }
        await change('grainIntensity', '0.5');
        if (!el('activeModel').textContent.includes('measured extended-development series')) {
            throw Error('Aerocolor push provenance: ' + el('activeModel').textContent);
        }
        out.aerocolor = { dev: devText.slice(0, 120), push: el('activeModel').textContent.slice(0, 180) };
        el('grainIntensity').dispatchEvent(new Event('dblclick'));
        await change('filmStock', 'Kodak T-Max P3200');
        if (!el('filmInfoPush').textContent.includes('EI 800 - 6400') || !el('filmInfoResolving').textContent.startsWith('40 / 125')) {
            throw Error('T-Max P3200 metadata: ' + el('filmInfoPush').textContent + ' / ' + el('filmInfoResolving').textContent);
        }

        // BwXX/HP5 reference switches are explained in the active-model panel.
        await change('filmStock', 'CineStill BwXX');
        await change('grainIntensity', '0.5');
        if (!el('activeModel').textContent.includes('No scan profile at this setting; estimated response.')) {
            throw Error('BwXX estimated provenance: ' + el('activeModel').textContent);
        }
        await change('grainIntensity', '0');
        if (!el('activeModel').textContent.includes('Measured · Double-X EI 250')) throw Error('BwXX measured provenance');
        await change('grainIntensity', '-2');
        if (!el('activeModel').textContent.includes('No scan profile at this setting; estimated response.')) {
            throw Error('BwXX pull provenance: ' + el('activeModel').textContent);
        }
        el('grainIntensity').dispatchEvent(new Event('dblclick'));
        await change('filmStock', 'Ilford HP5 Plus');
        await change('grainIntensity', '1.5');
        if (!el('activeModel').textContent.includes('No scan profile at this setting; estimated response.')) throw Error('HP5 estimated provenance');
        await change('grainIntensity', '2');
        if (!el('activeModel').textContent.includes('Measured · HP5 Plus EI 1600 (+2)')) throw Error('HP5 measured provenance');
        el('resetAllBtn').click();
        await wait(100);
        await until(idle, 30000, 'reset');
        if (el('workflow').value !== 'layered') throw Error('reset did not return to Film Simulation');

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
            const msg = await new Promise((resolve) => {
                window.alert = resolve;
                el(id).click();
            });
            if (!String(msg).startsWith('Saved to Downloads: ')) throw Error('save failed: ' + msg);
        };
        await save('saveCompositeBtn');
        await change('comparison', 'stock');
        await change('compareStock', 'CineStill BwXX');
        if (!el('activeModel').textContent.includes('Right · Kodak Vision3 500T') || !el('activeModel').textContent.includes('Left · CineStill BwXX')) {
            throw Error('comparison labels');
        }
        await change('comparison', 'off');
        await change('workflow', 'plate');
        if (!el('activeModel').textContent.includes('Grain Overlay')) throw Error('plate workflow');
        await save('saveBtn');
        await save('saveCompositeBtn');
        el('resetAllBtn').click();
        await wait(150);
        await until(idle, 30000, 'final reset');
        if (el('workflow').value !== 'layered') throw Error('final reset workflow');
        out.finalInfo = el('previewInfo').textContent;
        await send(JSON.stringify(out));
    } catch (e) {
        await send('FAIL ' + (e && e.stack ? e.stack : e));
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


def main():
    if not DIST.joinpath("index.html").exists():
        sys.exit("dist/index.html missing; run npm run build first")
    if not BINARY.exists():
        sys.exit("debug binary missing; run cargo build --locked --offline --manifest-path src-tauri/Cargo.toml first")
    os.chdir(DIST)
    done = Event()
    result = ["timeout"]

    class Handler(SimpleHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_GET(self):
            if self.path in ("/", "/index.html", "/smoke.js"):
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
        if headers != [(8, 6), (8, 6), (16, 6)]:
            print("unexpected exported PNGs:", saved)
            sys.exit(1)
        for name, h in saved.items():
            if h[0] <= 0 or h[1] <= 0:
                print("bad PNG dimensions:", name, h)
                sys.exit(1)
        print("PASS")
        print(json.dumps({"savedPngs": {k: v for k, v in saved.items()}, "checks": info}, indent=1))


if __name__ == "__main__":
    main()
