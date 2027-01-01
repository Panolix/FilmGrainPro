import { LUMINANCE_STOPS, SKIN_STOPS } from './utils.js';

// Display reference, not a densitometer calibration target. Zone V is sRGB 118.
export const WEDGE = [0, 16, 34, 58, 86, 118, 153, 188, 218, 241, 255];
const ZONES = ['0', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX', 'X'];

export function drawTarget(canvas, mode) {
    const c = canvas.getContext('2d', { alpha: false });
    const { width: w, height: h } = canvas;
    const rect = (x, y, width, height, color) => {
        c.fillStyle = color;
        c.fillRect(
            Math.round(w * x),
            Math.round(h * y),
            Math.round(w * (x + width)) - Math.round(w * x),
            Math.round(h * (y + height)) - Math.round(h * y)
        );
    };
    const ramp = (x, y, width, height, stops, vertical = false) => {
        const g = c.createLinearGradient(
            x * w,
            y * h,
            (x + (vertical ? 0 : width)) * w,
            (y + (vertical ? height : 0)) * h
        );
        stops.forEach((color, i) => g.addColorStop(i / (stops.length - 1), color));
        rect(x, y, width, height, g);
    };
    const text = (x, y, value, ink = '#fafafa') => {
        c.font = `500 ${Math.min(w / 57, h / 38)}px Inter, sans-serif`;
        c.fillStyle = ink;
        c.fillText(value, w * x, h * y);
    };
    if (mode === 'gray18') return rect(0, 0, 1, 1, '#767676');
    if (mode === 'skin') return ramp(0, 0, 1, 1, SKIN_STOPS);
    if (mode === 'ramp') return ramp(0, 0, 1, 1, LUMINANCE_STOPS);
    const full = mode === 'wedge';
    WEDGE.forEach((value, i) => {
        rect(i / 11, 0, 1 / 11, full ? 1 : 0.21, `rgb(${value},${value},${value})`);
        text((i + 0.15) / 11, 0.045, ZONES[i], i > 5 ? '#222' : '#eee');
    });
    if (full) return;
    ramp(0, 0.21, 1, 0.13, ['#000', '#fff']);
    rect(0, 0.34, 0.42, 0.35, '#767676');
    text(0.014, 0.386, '18% GRAY');
    ramp(0.42, 0.34, 0.58, 0.35, SKIN_STOPS);
    text(0.436, 0.386, 'SKIN TONES');
    ramp(0, 0.69, 0.63, 0.31, ['#456383', '#92b3cf', '#e8dbcf'], true);
    text(0.014, 0.737, 'SKY / DETAIL');
    // Fine window lines and a hard skyline make detail loss easy to see.
    for (let i = 0; i < 12; i++) {
        const top = 0.8 + ((i * 7) % 9) * 0.017;
        const x = i * 0.0525;
        rect(x, top, 0.0525, 1 - top, i % 2 ? '#3b4652' : '#263445');
        for (let j = 0; j < 6; j++) rect(x + 0.004 + j * 0.008, top + 0.008, 0.002, 1 - top, '#87919c');
    }
    rect(0.63, 0.69, 0.37, 0.31, '#0b0b0d');
    text(0.646, 0.737, 'HIGHLIGHTS');
    [0.012, 0.024, 0.05].forEach((radius, i) => {
        c.beginPath();
        c.arc((0.696 + i * 0.113) * w, 0.86 * h, Math.min(h, w) * radius, 0, Math.PI * 2);
        c.fillStyle = '#fff';
        c.fill();
    });
}

export function targetBytes(mode, width, height) {
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    drawTarget(canvas, mode);
    return new Promise((resolve, reject) =>
        canvas.toBlob((blob) =>
            blob ? resolve(blob.arrayBuffer()) : reject(new Error('Cannot encode target'))
        )
    );
}
