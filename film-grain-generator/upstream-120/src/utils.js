// Pure helpers shared by the UI and unit tests.
import study from '../developer_rms.json' with { type: 'json' };

export function proofLabels(comparison, stock, otherStock) {
    return [comparison === 'source' ? 'Original' : otherStock, stock];
}

export function developerOptions(stocks, basis, stops) {
    const supported = [...new Set(stocks)].filter((stock) => Object.hasOwn(study.films, stock));
    const enabled = supported.length > 0 && basis === 'rms' && stops === 0;
    return { supported, enabled };
}

export const DENSITY_STOPS = [
    { pos: 0, value: 0.5 },
    { pos: 25, value: 1.0 },
    { pos: 50, value: 2.0 },
    { pos: 75, value: 3.0 },
    { pos: 100, value: 5.0 }
];

export const LUMINANCE_STOPS = ['#000000', '#404040', '#767676', '#c0c0c0', '#ffffff'];
export const SKIN_STOPS = ['#3b2219', '#6b4433', '#9c6b4e', '#c68b59', '#e0ac69', '#f1d3b6'];

export const CANVAS_MIN = 16;
export const CANVAS_MAX = 4096;
export const CANVAS_MAX_PIXELS = 4096 * 2160;
export const CANVAS_PREFERRED_MIN = 512;
export const DEFAULT_FILM_STOCK = 'Kodak Tri-X 400';
export const FILM_CATEGORY_ORDER = [
    'Black & White Films',
    'Color Negative Films',
    'Color Slide Films',
    'Other Films'
];
export const SUPPORTED_IMAGE_TYPES = ['image/png', 'image/tiff', 'image/jpeg', 'image/webp', 'image/gif', 'image/bmp'];

export const GRAIN_MAGIC = 0x46475031; // "FGP1"
export const GRAIN_HEADER_LEN = 32;

function clampInt(value, min, max) {
    return Math.min(max, Math.max(min, Math.round(value)));
}

export function densityFromSlider(pos) {
    const clamped = Math.min(100, Math.max(0, Number(pos)));
    if (!Number.isFinite(clamped)) return DENSITY_STOPS[0].value;
    for (let i = 0; i < DENSITY_STOPS.length - 1; i++) {
        const a = DENSITY_STOPS[i];
        const b = DENSITY_STOPS[i + 1];
        if (clamped <= b.pos) {
            const t = (clamped - a.pos) / (b.pos - a.pos);
            return a.value + t * (b.value - a.value);
        }
    }
    return DENSITY_STOPS[DENSITY_STOPS.length - 1].value;
}

export function sliderFromDensity(value) {
    const last = DENSITY_STOPS[DENSITY_STOPS.length - 1];
    const clamped = Math.max(DENSITY_STOPS[0].value, Math.min(last.value, Number(value)));
    if (!Number.isFinite(clamped)) return DENSITY_STOPS[0].pos;
    for (let i = 0; i < DENSITY_STOPS.length - 1; i++) {
        const a = DENSITY_STOPS[i];
        const b = DENSITY_STOPS[i + 1];
        if (clamped <= b.value) {
            const t = (clamped - a.value) / (b.value - a.value);
            return a.pos + t * (b.pos - a.pos);
        }
    }
    return last.pos;
}

/**
 * Pick canvas dimensions for an uploaded image while preserving its aspect ratio.
 * Normal images are fitted within 4096 px and the 4K DCI pixel budget and upscaled to at least 512 px on the
 * short side when that keeps the long side <= 4096. Extreme panoramas keep their
 * aspect ratio by allowing the short side down to CANVAS_MIN instead of clamping
 * the long side and distorting the grain.
 */
export function computeCanvasSize(imageWidth, imageHeight) {
    if (!(Number.isFinite(imageWidth) && imageWidth > 0 && Number.isFinite(imageHeight) && imageHeight > 0)) {
        return { width: 1024, height: 1024 };
    }
    const aspect = imageWidth / imageHeight;
    const scale = Math.min(1, CANVAS_MAX / Math.max(imageWidth, imageHeight), Math.sqrt(CANVAS_MAX_PIXELS / (imageWidth * imageHeight)));
    let width = imageWidth * scale;
    let height = imageHeight * scale;

    if (Math.min(width, height) < CANVAS_PREFERRED_MIN) {
        const factor = CANVAS_PREFERRED_MIN / Math.min(width, height);
        if (Math.max(width, height) * factor <= CANVAS_MAX + 1e-9 && width * height * factor * factor <= CANVAS_MAX_PIXELS) {
            width *= factor;
            height *= factor;
        }
    }

    let roundedWidth = clampInt(width, CANVAS_MIN, CANVAS_MAX);
    let roundedHeight = clampInt(height, CANVAS_MIN, CANVAS_MAX);

    // Rounding can push the long side while the short side is clamped to the
    // minimum; recompute the other side from the aspect ratio to stay within bounds.
    if (roundedWidth === CANVAS_MIN && imageWidth <= imageHeight) {
        roundedHeight = clampInt(CANVAS_MIN / aspect, CANVAS_MIN, CANVAS_MAX);
    } else if (roundedHeight === CANVAS_MIN && imageHeight <= imageWidth) {
        roundedWidth = clampInt(CANVAS_MIN * aspect, CANVAS_MIN, CANVAS_MAX);
    }
    if (roundedWidth === CANVAS_MAX && imageWidth >= imageHeight) {
        roundedHeight = clampInt(CANVAS_MAX / aspect, CANVAS_MIN, CANVAS_MAX);
    } else if (roundedHeight === CANVAS_MAX && imageHeight >= imageWidth) {
        roundedWidth = clampInt(CANVAS_MAX * aspect, CANVAS_MIN, CANVAS_MAX);
    }
    if (roundedWidth * roundedHeight > CANVAS_MAX_PIXELS) {
        const factor = Math.sqrt(CANVAS_MAX_PIXELS / (roundedWidth * roundedHeight));
        roundedWidth = Math.floor(roundedWidth * factor);
        roundedHeight = Math.floor(roundedHeight * factor);
    }
    return { width: roundedWidth, height: roundedHeight };
}

export function parseGrainResponse(buffer) {
    if (!(buffer instanceof ArrayBuffer)) {
        throw new Error('Invalid grain response: expected binary data');
    }
    if (buffer.byteLength < GRAIN_HEADER_LEN) {
        throw new Error('Invalid grain response: too short');
    }
    const view = new DataView(buffer);
    if (view.getUint32(0, true) !== GRAIN_MAGIC || view.getUint32(4, true) !== 1) {
        throw new Error('Invalid grain response header');
    }
    const width = view.getUint32(8, true);
    const height = view.getUint32(12, true);
    const generationTimeMs = view.getUint32(16, true);
    const grainCount = view.getUint32(20, true);
    const frameId = view.getUint32(24, true);
    const expectedBytes = width * height * 4;
    if (width === 0 || height === 0 || buffer.byteLength !== GRAIN_HEADER_LEN + expectedBytes) {
        throw new Error('Invalid grain response size');
    }
    return {
        data: new Uint8ClampedArray(buffer, GRAIN_HEADER_LEN, expectedBytes),
        width,
        height,
        generationTimeMs,
        grainCount,
        frameId,
        gpuUsed: view.getUint32(28, true) === 1
    };
}

export function alphaMatteBytes(data, width, height) {
    const out = new Uint8ClampedArray(width * height * 4);
    for (let i = 0; i < width * height; i++) {
        const alpha = data[i * 4 + 3];
        out[i * 4] = alpha;
        out[i * 4 + 1] = alpha;
        out[i * 4 + 2] = alpha;
        out[i * 4 + 3] = 255;
    }
    return out;
}

export function sanitizeFilmName(filmStock) {
    const cleaned = String(filmStock ?? '')
        .trim()
        .replace(/[^A-Za-z0-9._-]+/g, '_')
        .replace(/^_+|_+$/g, '');
    return cleaned || 'film';
}

export function buildSaveFilename(prefix, filmStock, date = new Date()) {
    const timestamp = date.toISOString().replace(/[:.]/g, '-');
    return `${prefix}_${sanitizeFilmName(filmStock)}_${timestamp}.png`;
}

export function isSupportedImageFile(file) {
    if (!file) return false;
    if (!file.type) return true;
    return SUPPORTED_IMAGE_TYPES.includes(String(file.type).toLowerCase());
}

export function orderedCategories(result) {
    const keys = Object.keys(result || {});
    const known = FILM_CATEGORY_ORDER.filter(category => keys.includes(category));
    const extra = keys.filter(category => !FILM_CATEGORY_ORDER.includes(category)).sort();
    return [...known, ...extra];
}

export function chooseDefaultFilm(stockNames) {
    return stockNames.includes(DEFAULT_FILM_STOCK) ? DEFAULT_FILM_STOCK : (stockNames[0] ?? '');
}
