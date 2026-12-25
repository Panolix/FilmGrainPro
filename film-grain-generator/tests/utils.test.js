import { describe, expect, it } from 'vitest';
import {
    GRAIN_HEADER_LEN,
    GRAIN_MAGIC,
    alphaMatteBytes,
    buildSaveFilename,
    chooseDefaultFilm,
    computeCanvasSize,
    densityFromSlider,
    isSupportedImageFile,
    orderedCategories,
    parseGrainResponse,
    sanitizeFilmName,
    sliderFromDensity,
    strengthParamsFromGain,
    STRENGTH_GAIN_CEILING,
    STRENGTH_GAIN_FLOOR,
    STRENGTH_GAIN_MAX,
    STRENGTH_GAIN_MIN,
    proofLabels
} from '../src/utils.js';

describe('density slider mapping', () => {
    it('maps every printed stop to its exact value and back', () => {
        const stops = [[0, 0.5], [25, 1.0], [50, 2.0], [75, 3.0], [100, 5.0]];
        for (const [pos, value] of stops) {
            expect(densityFromSlider(pos)).toBeCloseTo(value, 6);
            expect(sliderFromDensity(value)).toBeCloseTo(pos, 6);
        }
    });

    it('interpolates piecewise-linearly and clamps out-of-range input', () => {
        expect(densityFromSlider(12.5)).toBeCloseTo(0.75, 6);
        expect(densityFromSlider(37.5)).toBeCloseTo(1.5, 6);
        expect(densityFromSlider(-50)).toBe(0.5);
        expect(densityFromSlider(250)).toBe(5.0);
        expect(sliderFromDensity(0.1)).toBe(0);
        expect(sliderFromDensity(99)).toBe(100);
    });
});

describe('single strength control for Film Simulation', () => {
    it('starts at the calibrated default and stays inside backend limits', () => {
        expect(strengthParamsFromGain(100)).toEqual({ contrast: 100, grain_density: 1000 });
        for (let percent = STRENGTH_GAIN_MIN; percent <= STRENGTH_GAIN_MAX + 1e-9; percent += 0.1) {
            const { contrast, grain_density } = strengthParamsFromGain(percent);
            expect(contrast).toBeGreaterThanOrEqual(20);
            expect(contrast).toBeLessThanOrEqual(100);
            expect(Number.isInteger(grain_density)).toBe(true);
            expect(grain_density).toBeGreaterThanOrEqual(500);
            expect(grain_density).toBeLessThanOrEqual(5000);
            const gain = (contrast / 100) * Math.sqrt(grain_density / 1000);
            const requested = Math.min(STRENGTH_GAIN_CEILING, Math.max(STRENGTH_GAIN_FLOOR, percent / 100));
            expect(Math.abs(gain - requested)).toBeLessThan(1e-9);
        }
        expect(strengthParamsFromGain(1)).toEqual(strengthParamsFromGain(0));
        expect(strengthParamsFromGain(999)).toEqual(strengthParamsFromGain(1000));
    });

    it('reproduces the gain of every legacy contrast x density pair', () => {
        for (const contrast of [20, 35, 50, 67, 80, 100]) {
            for (const density of [500, 750, 1000, 1500, 2000, 3000, 4000, 5000]) {
                const legacy = (contrast / 100) * Math.sqrt(density / 1000);
                const { contrast: c, grain_density: d } = strengthParamsFromGain(legacy * 100);
                const gain = (c / 100) * Math.sqrt(d / 1000);
                expect(gain).toBeCloseTo(legacy, 9);
            }
        }
    });

    it('labels development comparisons as normal vs current push/pull', () => {
        expect(proofLabels('development', 'Ilford HP5 Plus', 'X', 0)).toEqual([
            'Ilford HP5 Plus · normal',
            'Ilford HP5 Plus · 0 stops'
        ]);
        expect(proofLabels('development', 'Ilford HP5 Plus', 'X', 2)).toEqual([
            'Ilford HP5 Plus · normal',
            'Ilford HP5 Plus · +2 stops'
        ]);
        expect(proofLabels('development', 'Kodak Tri-X 400', 'X', -1)).toEqual([
            'Kodak Tri-X 400 · normal',
            'Kodak Tri-X 400 · -1 stop'
        ]);
    });
});

describe('computeCanvasSize', () => {
    it('keeps square and standard aspect ratios without slider snapping', () => {
        expect(computeCanvasSize(1024, 1024)).toEqual({ width: 1024, height: 1024 });
        expect(computeCanvasSize(3000, 3000)).toEqual({ width: 2048, height: 2048 });
        expect(computeCanvasSize(6000, 4000)).toEqual({ width: 2048, height: 1365 });
        expect(computeCanvasSize(1920, 1080)).toEqual({ width: 1920, height: 1080 });
    });

    it('upscales small images toward a 512 px short side when the long side fits', () => {
        expect(computeCanvasSize(500, 200)).toEqual({ width: 1280, height: 512 });
        expect(computeCanvasSize(100, 100)).toEqual({ width: 512, height: 512 });
    });

    it('preserves extreme panorama aspect ratios instead of clamping the long side', () => {
        const wide = computeCanvasSize(6000, 1000);
        expect(wide).toEqual({ width: 2048, height: 341 });
        expect(wide.width / wide.height).toBeCloseTo(6, 1);

        const panorama = computeCanvasSize(10000, 100);
        expect(panorama).toEqual({ width: 2048, height: 20 });
        expect(panorama.width / panorama.height).toBeGreaterThan(95);

        const tall = computeCanvasSize(500, 4000);
        expect(tall).toEqual({ width: 256, height: 2048 });
        expect(tall.width / tall.height).toBeCloseTo(0.125, 3);
    });

    it('clamps impossible aspect ratios to the slider bounds', () => {
        const extreme = computeCanvasSize(10000, 50);
        expect(extreme).toEqual({ width: 2048, height: 16 });
        const tallExtreme = computeCanvasSize(50, 10000);
        expect(tallExtreme).toEqual({ width: 16, height: 2048 });
    });

    it('falls back to 1024x1024 for invalid dimensions', () => {
        expect(computeCanvasSize(0, 100)).toEqual({ width: 1024, height: 1024 });
        expect(computeCanvasSize(NaN, 100)).toEqual({ width: 1024, height: 1024 });
        expect(computeCanvasSize(-5, -5)).toEqual({ width: 1024, height: 1024 });
    });
});

function makeGrainBuffer({ width = 2, height = 2, time = 42, count = 7, frameId = 3, fill = 9 } = {}) {
    const bytes = new Uint8Array(GRAIN_HEADER_LEN + width * height * 4);
    const view = new DataView(bytes.buffer);
    view.setUint32(0, GRAIN_MAGIC, true);
    view.setUint32(4, 1, true);
    view.setUint32(8, width, true);
    view.setUint32(12, height, true);
    view.setUint32(16, time, true);
    view.setUint32(20, count, true);
    view.setUint32(24, frameId, true);
    bytes.fill(fill, GRAIN_HEADER_LEN);
    return bytes.buffer;
}

describe('parseGrainResponse', () => {
    it('decodes header metadata and the RGBA byte view', () => {
        const parsed = parseGrainResponse(makeGrainBuffer());
        expect(parsed.width).toBe(2);
        expect(parsed.height).toBe(2);
        expect(parsed.generationTimeMs).toBe(42);
        expect(parsed.grainCount).toBe(7);
        expect(parsed.frameId).toBe(3);
        expect(parsed.data).toBeInstanceOf(Uint8ClampedArray);
        expect(parsed.data.length).toBe(16);
        expect(parsed.data[0]).toBe(9);
        expect(parsed.data.buffer).toBeInstanceOf(ArrayBuffer);
    });

    it('rejects malformed or truncated payloads', () => {
        expect(() => parseGrainResponse(null)).toThrow();
        expect(() => parseGrainResponse(new ArrayBuffer(8))).toThrow();
        const badMagic = makeGrainBuffer();
        new DataView(badMagic).setUint32(0, 0, true);
        expect(() => parseGrainResponse(badMagic)).toThrow(/header/i);
        const truncated = makeGrainBuffer().slice(0, -4);
        expect(() => parseGrainResponse(truncated)).toThrow(/size/i);
    });
});

describe('alphaMatteBytes', () => {
    it('expands alpha to greyscale RGB and forces opaque alpha', () => {
        const input = new Uint8ClampedArray([
            10, 20, 30, 0,
            40, 50, 60, 128,
            70, 80, 90, 255,
            1, 2, 3, 5
        ]);
        const out = alphaMatteBytes(input, 2, 2);
        expect([...out.slice(0, 4)]).toEqual([0, 0, 0, 255]);
        expect([...out.slice(4, 8)]).toEqual([128, 128, 128, 255]);
        expect([...out.slice(8, 12)]).toEqual([255, 255, 255, 255]);
        expect([...out.slice(12, 16)]).toEqual([5, 5, 5, 255]);
    });
});

describe('save filenames', () => {
    it('sanitises film names and timestamps', () => {
        expect(sanitizeFilmName('Kodak Tri-X 400')).toBe('Kodak_Tri-X_400');
        expect(sanitizeFilmName('  ../bad/name  ')).toBe('.._bad_name');
        expect(sanitizeFilmName('')).toBe('film');
        const date = new Date('2026-12-18T01:02:03.456Z');
        expect(buildSaveFilename('grain', 'CineStill 800T', date)).toBe('grain_CineStill_800T_2026-12-18T01-02-03-456Z.png');
        expect(buildSaveFilename('composite', 'Kodak Portra 400', date)).toBe('composite_Kodak_Portra_400_2026-12-18T01-02-03-456Z.png');
    });
});

describe('upload helpers', () => {
    it('accepts only supported image MIME types', () => {
        expect(isSupportedImageFile({ type: 'image/png' })).toBe(true);
        expect(isSupportedImageFile({ type: 'image/jpeg' })).toBe(true);
        expect(isSupportedImageFile({ type: 'image/webp' })).toBe(true);
        expect(isSupportedImageFile({ type: 'image/gif' })).toBe(true);
        expect(isSupportedImageFile({ type: 'image/bmp' })).toBe(true);
        expect(isSupportedImageFile({ type: '' })).toBe(true);
        expect(isSupportedImageFile({ type: 'image/heic' })).toBe(false);
        expect(isSupportedImageFile({ type: 'image/svg+xml' })).toBe(false);
        expect(isSupportedImageFile(null)).toBe(false);
    });
});

describe('film ordering helpers', () => {
    it('orders known categories and keeps unknown ones sorted at the end', () => {
        const result = {
            'Color Slide Films': {},
            'Zeta Films': {},
            'Black & White Films': {},
            'Color Negative Films': {},
            'Alpha Films': {}
        };
        expect(orderedCategories(result)).toEqual([
            'Black & White Films',
            'Color Negative Films',
            'Color Slide Films',
            'Alpha Films',
            'Zeta Films'
        ]);
    });

    it('selects Kodak Tri-X 400 when present, otherwise the first film', () => {
        expect(chooseDefaultFilm(['Agfa Vista 200', 'Kodak Tri-X 400'])).toBe('Kodak Tri-X 400');
        expect(chooseDefaultFilm(['Agfa Vista 200'])).toBe('Agfa Vista 200');
        expect(chooseDefaultFilm([])).toBe('');
    });
});
