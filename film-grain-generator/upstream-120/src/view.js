import { invoke } from '@tauri-apps/api/core';

export function viewRect(w, h, viewportWidth, viewportHeight, zoom, center) {
    const fit = zoom === 'fit';
    const scale = zoom === 'double' ? 2 : 1;
    const ratio = Math.min(1, 2048 / Math.max(w, h), viewportWidth / w, viewportHeight / h);
    const width = Math.max(
        1,
        fit ? Math.round(w * ratio) : Math.min(w, 2048, Math.floor(viewportWidth / scale))
    );
    const height = Math.max(
        1,
        fit ? Math.round(h * ratio) : Math.min(h, 2048, Math.floor(viewportHeight / scale))
    );
    const origin = (pos, max, size) =>
        fit ? 0 : Math.max(0, Math.min(max - size, Math.round(pos * max - size / 2)));
    return { x: origin(center.x, w, width), y: origin(center.y, h, height), width, height, fit };
}

export class ProofView {
    constructor(canvas) {
        this.canvas = canvas;
        this.viewport = canvas.parentElement;
        this.split = document.getElementById('split');
        this.zoom = document.getElementById('previewZoom');
        this.center = { x: 0.5, y: 0.5 };
        this.revision = 0;
        this.split.oninput = () => this.draw();
        this.zoom.onchange = () => this.refresh();
        new ResizeObserver(() => this.refresh()).observe(this.viewport);
        this.viewport.onpointerdown = (e) => {
            if (!this.proof || !this.rect || e.button !== 0) return;
            const bounds = canvas.getBoundingClientRect();
            const divider =
                this.left && Math.abs(e.clientX - bounds.left - (bounds.width * this.split.value) / 100) < 15;
            if (!divider && this.rect.fit) return;
            this.drag = { divider, x: e.clientX, y: e.clientY, bounds, rect: this.rect };
            this.viewport.setPointerCapture(e.pointerId);
            this.viewport.classList.add('dragging');
            e.preventDefault();
        };
        this.viewport.onpointermove = (e) => {
            if (!this.drag || !this.proof) return;
            const { divider, bounds, x, y, rect } = this.drag;
            if (divider) {
                this.split.value = (100 * (e.clientX - bounds.left)) / bounds.width;
                this.draw();
            } else {
                this.center = {
                    x: (rect.x + rect.width * (0.5 + (x - e.clientX) / bounds.width)) / this.proof.width,
                    y: (rect.y + rect.height * (0.5 + (y - e.clientY) / bounds.height)) / this.proof.height
                };
                this.refresh();
            }
        };
        this.viewport.onlostpointercapture = () => {
            this.drag = null;
            this.viewport.classList.remove('dragging');
        };
    }
    invalidate() {
        this.revision++;
        this.proof = null;
        this.right = this.left = null;
        this.drag = null;
    }
    async show(proof) {
        this.proof = proof;
        await this.refresh();
        if (proof === this.proof && !this.right) throw this.previewError ?? new Error('No preview');
    }
    async refresh() {
        if (!this.proof) return;
        this.revision++;
        if (this.pending) return this.pending;
        this.pending = this.paintLatest();
        return this.pending;
    }
    async paintLatest() {
        let revision;
        do {
            revision = this.revision;
            await this.paint(revision);
        } while (this.proof && revision !== this.revision);
        this.pending = null;
    }
    async paint(revision) {
        try {
            const { width: w, height: h, id, left, local } = this.proof;
            const ratio = window.devicePixelRatio || 1;
            const rect = viewRect(
                w,
                h,
                (this.viewport.clientWidth - 2) * ratio,
                (this.viewport.clientHeight - 2) * ratio,
                this.zoom.value,
                this.center
            );
            const { width, height, fit } = rect;
            const get = async (layer) => {
                if (local) {
                    const canvas = document.createElement('canvas');
                    canvas.width = width;
                    canvas.height = height;
                    const ctx = canvas.getContext('2d');
                    ctx.drawImage(
                        local,
                        rect.x,
                        rect.y,
                        fit ? w : width,
                        fit ? h : height,
                        0,
                        0,
                        width,
                        height
                    );
                    return ctx.getImageData(0, 0, width, height);
                }
                const buffer = await invoke('upstream_preview_tile', { id, view: { ...rect, layer } });
                return new ImageData(new Uint8ClampedArray(buffer), width, height);
            };
            const [a, b] = await Promise.all([get('primary'), left ? get(left) : null]);
            if (revision !== this.revision) return;
            this.rect = rect;
            this.right = a;
            this.left = b;
            const scale = this.zoom.value === 'double' ? 2 : 1;
            this.canvas.width = width;
            this.canvas.height = height;
            this.canvas.style.width = `${(width * scale) / ratio}px`;
            this.canvas.style.height = `${(height * scale) / ratio}px`;
            this.canvas.style.imageRendering = scale === 2 ? 'pixelated' : 'auto';
            this.viewport.classList.toggle('native', !fit);
            document.getElementById('previewInfo').textContent =
                `${w} × ${h} · ${fit ? `${Math.round((width / w) * 100)}% · Fit` : `${scale * 100}% · Drag to pan`}`;
            this.draw();
        } catch (err) {
            if (revision === this.revision) {
                document.getElementById('previewInfo').textContent = `Preview failed: ${err}`;
                this.previewError = err;
            }
        }
    }
    draw() {
        if (!this.proof || !this.right) return;
        const ctx = this.canvas.getContext('2d');
        ctx.putImageData(this.right, 0, 0);
        if (!this.left) return;
        const x = Math.round((this.canvas.width * this.split.value) / 100);
        if (x > 0) ctx.putImageData(this.left, 0, 0, 0, 0, x, this.canvas.height);
        if (x > 0 && x < this.canvas.width) {
            ctx.fillStyle = '#fff';
            ctx.fillRect(x, 0, 1, this.canvas.height);
            ctx.fillStyle = '#111';
            ctx.fillRect(x + 1, 0, 1, this.canvas.height);
        }
    }
}
