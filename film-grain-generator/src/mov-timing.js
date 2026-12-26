// Monotonic, end-to-end MOV timing: IPC invocation through completed file
// rename. The running average counts frames delivered to FFmpeg; the final
// average includes encoder drain and container finalization.
export function movTimingText(frames, elapsedMs) {
    const seconds = Math.max(0, elapsedMs) / 1000;
    const fps = seconds > 0 ? frames / seconds : 0;
    return `Elapsed ${seconds.toFixed(2)} s · Avg ${fps.toFixed(2)} fps`;
}

export class MovTiming {
    constructor(node) {
        this.node = node;
        this.frames = 0;
        this.running = false;
    }
    start() {
        this.stop();
        this.frames = 0;
        this.started = performance.now();
        this.running = true;
        this.render();
        this.interval = setInterval(() => this.render(), 250);
    }
    frame(frame) {
        if (!this.running) return;
        this.frames = Math.max(this.frames, frame);
        this.render();
    }
    render() {
        this.node.textContent = movTimingText(this.frames, performance.now() - this.started);
    }
    stop(completedFrames) {
        if (!this.running) return;
        clearInterval(this.interval);
        if (completedFrames !== undefined) this.frames = completedFrames;
        this.render();
        this.running = false;
    }
}
