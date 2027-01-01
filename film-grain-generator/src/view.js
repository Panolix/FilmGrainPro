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

function clampCenter(value, extent, viewExtent) {
    const half = Math.min(0.5, viewExtent / (2 * Math.max(1, extent)));
    return Math.max(half, Math.min(1 - half, value));
}

export class ProofView {
    constructor(canvas) {
        this.canvas = canvas;
        this.viewport = canvas.parentElement;
        this.split = document.getElementById('split');
        this.compareBar = document.getElementById('compareBar');
        this.zoom = document.getElementById('previewZoom');
        this.center = { x: 0.5, y: 0.5 };
        this.revision = 0;
        this.panQueued = false;
        this.lastViewportKey = null;
        const updateSplitTrack = () => {
            if (!this.split) return;
            const lo = Number(this.split.min || 0);
            const hi = Number(this.split.max || 100);
            const pct = ((Number(this.split.value) - lo) / (hi - lo)) * 100;
            this.split.style.setProperty('--pct', `${Math.max(0, Math.min(100, pct))}%`);
        };
        updateSplitTrack();
        this.split.oninput = () => {
            updateSplitTrack();
            this.draw();
        };
        this.zoom.onchange = () => this.refresh();
        new ResizeObserver(() => {
            if (this.viewportKey() === this.lastViewportKey) return;
            this.refresh();
        }).observe(this.viewport);
        const nearDivider = (e) => {
            if (!this.left) return false;
            const bounds = canvas.getBoundingClientRect();
            return Math.abs(e.clientX - bounds.left - (bounds.width * this.split.value) / 100) < 15 &&
                e.clientY >= bounds.top && e.clientY <= bounds.bottom;
        };
        this.viewport.onpointerdown = (e) => {
            if (!this.rect || e.button !== 0) return;
            const bounds = canvas.getBoundingClientRect();
            const divider = nearDivider(e);
            if (!divider && (!this.proof || !this.canPan)) return;
            this.drag = { divider, x: e.clientX, y: e.clientY, bounds, rect: this.rect };
            this.viewport.setPointerCapture(e.pointerId);
            this.viewport.classList.add('dragging');
            e.preventDefault();
        };
        this.viewport.onpointermove = (e) => {
            if (!this.drag) {
                this.viewport.classList.toggle('divider-hover', nearDivider(e));
                return;
            }
            const { divider, bounds, x, y, rect } = this.drag;
            if (divider) {
                this.split.value = (100 * (e.clientX - bounds.left)) / bounds.width;
                updateSplitTrack();
                this.draw();
                return;
            }
            if (!this.proof) return;
            const nextX =
                (rect.x + rect.width * (0.5 + (x - e.clientX) / bounds.width)) / this.proof.width;
            const nextY =
                (rect.y + rect.height * (0.5 + (y - e.clientY) / bounds.height)) / this.proof.height;
            this.center = {
                x: clampCenter(nextX, this.proof.width, rect.width),
                y: clampCenter(nextY, this.proof.height, rect.height)
            };
            if (!this.panQueued) {
                this.panQueued = true;
                requestAnimationFrame(() => {
                    this.panQueued = false;
                    this.refresh();
                });
            }
        };
        this.viewport.onpointerleave = () => {
            if (!this.drag) this.viewport.classList.remove('divider-hover');
        };
        this.viewport.onlostpointercapture = () => {
            this.drag = null;
            this.viewport.classList.remove('dragging');
        };
    }
    viewportInner() {
        const styles = getComputedStyle(this.viewport);
        const padX = (parseFloat(styles.paddingLeft) || 0) + (parseFloat(styles.paddingRight) || 0);
        const padY = (parseFloat(styles.paddingTop) || 0) + (parseFloat(styles.paddingBottom) || 0);
        return {
            width: Math.max(1, this.viewport.clientWidth - padX - 2),
            height: Math.max(1, this.viewport.clientHeight - padY - 2)
        };
    }
    viewportKey() {
        const { width, height } = this.viewportInner();
        return `${width}x${height}@${window.devicePixelRatio || 1}`;
    }
    invalidate() {
        this.revision++;
        this.proof = null;
        this.drag = null;
        this.viewport.classList.remove('dragging');
    }
    clear() {
        this.revision++;
        this.proof = null;
        this.right = this.left = this.rect = null;
        this.drag = null;
        this.viewport.classList.remove('dragging');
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
            const { width: innerW, height: innerH } = this.viewportInner();
            this.lastViewportKey = `${innerW}x${innerH}@${ratio}`;
            const rect = viewRect(
                w,
                h,
                innerW * ratio,
                innerH * ratio,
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
                const buffer = await invoke('preview_tile', { id, view: { ...rect, layer } });
                return new ImageData(new Uint8ClampedArray(buffer), width, height);
            };
            const [a, b] = await Promise.all([get('primary'), left ? get(left) : null]);
            if (revision !== this.revision) return;
            this.rect = rect;
            this.right = a;
            this.left = b;
            const scale = this.zoom.value === 'double' ? 2 : 1;
            const fitScale = fit ? Math.min(innerW / width, innerH / height) : scale / ratio;
            const cssWidth = Math.max(1, Math.round(width * fitScale));
            const cssHeight = Math.max(1, Math.round(height * fitScale));
            const canPan = !fit && (width < w || height < h);
            this.canPan = canPan;
            this.canvas.width = width;
            this.canvas.height = height;
            this.canvas.style.width = `${cssWidth}px`;
            this.canvas.style.height = `${cssHeight}px`;
            this.canvas.style.imageRendering = scale === 2 ? 'pixelated' : 'auto';
            if (this.compareBar) {
                this.compareBar.style.maxWidth = `${Math.max(180, cssWidth)}px`;
            }
            this.viewport.classList.toggle('native', canPan);
            const fitPct = Math.round(((cssWidth * ratio) / w) * 100);
            document.getElementById('previewInfo').textContent =
                `${w} × ${h} · ${fit ? `${fitPct}% · Fit` : `${scale * 100}%${canPan ? ' · Drag to pan' : ''}`}`;
            this.draw();
        } catch (err) {
            if (revision === this.revision) {
                this.right = this.left = null;
                document.getElementById('previewInfo').textContent = `Preview failed: ${err}`;
                this.previewError = err;
            }
        }
    }
    draw() {
        if (!this.right) return;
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
