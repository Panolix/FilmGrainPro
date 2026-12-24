import { describe, it, expect } from './node-expect.js';
import { viewRect } from '../src/view.js';
import { drawTarget, WEDGE } from '../src/chart.js';
import { developerOptions, isSupportedImageFile, proofLabels } from '../src/utils.js';

describe('35 mm proof workspace', () => {
    it('always labels the exported stock on the right', () => {
        expect(proofLabels('stock', 'A', 'B')).toEqual(['B', 'A']);
        expect(proofLabels('source', 'A', 'B')).toEqual(['Original', 'A']);
    });
    it('limits developer references to eligible films on either side at zero development', () => {
        const stock = 'Ilford Delta 400';
        const mixed = ['Kodak Vision3 500T', stock];
        expect(developerOptions(mixed, 'rms', 0)).toEqual({ supported: [stock], enabled: true });
        expect(developerOptions([stock, stock], 'rms', 0).supported).toEqual([stock]);
        expect(developerOptions([stock, 'Kodak Tri-X 400'], 'rms', 0).supported).toHaveLength(2);
        expect(developerOptions(['Ilford HP5 Plus'], 'rms', 0).enabled).toBe(false);
        expect(developerOptions(mixed, 'relative', 0).enabled).toBe(false);
        for (const push of [-1, 0.5, 2]) expect(developerOptions(mixed, 'rms', push).enabled).toBe(false);
    });
    it('requests native source crops with one center for both films', () => {
        const center = { x: 0.5, y: 0.5 };
        expect(viewRect(6000, 4000, 1200, 900, 'native', center)).toEqual({
            x: 2400, y: 1550, width: 1200, height: 900, fit: false
        });
        expect(viewRect(6000, 4000, 1200, 900, 'double', center)).toEqual({
            x: 2700, y: 1775, width: 600, height: 450, fit: false
        });
        expect(viewRect(6000, 4000, 1200, 900, 'fit', center)).toEqual({
            x: 0, y: 0, width: 1200, height: 800, fit: true
        });
    });
    it('keeps tiny, extreme and offscreen crops inside the frame', () => {
        for (const zoom of ['fit', 'native', 'double']) {
            for (const [w, h] of [[1, 1], [16384, 12], [2400, 6000]]) {
                const r = viewRect(w, h, 3400, 1800, zoom, { x: -2, y: 3 });
                expect(r.x).toBeGreaterThanOrEqual(0);
                expect(r.y).toBeGreaterThanOrEqual(0);
                expect(r.x + r.width).toBeLessThanOrEqual(w);
                expect(r.y + r.height).toBeLessThanOrEqual(h);
                expect(r.width).toBeLessThanOrEqual(2048);
            }
        }
    });
    it('draws a continuous eleven-step wedge with 18% gray at V', () => {
        const cells = [];
        const ctx = {fillRect: (x,y,w,h) => cells.push([x,y,w,h]), fillText() {}};
        drawTarget({width: 1371, height: 100, getContext: () => ctx}, 'wedge');
        expect(cells).toHaveLength(11);
        expect(WEDGE[5]).toBe(118);
        expect(cells.reduce((sum, c) => sum+c[2], 0)).toBe(1371);
    });
    it('accepts TIFF sources', () => expect(isSupportedImageFile({ type:'image/tiff' })).toBe(true));
});
