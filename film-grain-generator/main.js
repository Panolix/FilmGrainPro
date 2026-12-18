import { invoke } from '@tauri-apps/api/core';
import {
    CANVAS_MAX,
    CANVAS_MIN,
    DEFAULT_FILM_STOCK,
    LUMINANCE_STOPS,
    SKIN_STOPS,
    alphaMatteBytes,
    buildSaveFilename,
    chooseDefaultFilm,
    computeCanvasSize,
    densityFromSlider,
    isSupportedImageFile,
    orderedCategories,
    parseGrainResponse,
    sliderFromDensity
} from './src/utils.js';

// Horizontal tonal ramp used for the luminance and skin-tone preview references.
function drawRamp(ctx, width, height, stops) {
    const ramp = ctx.createLinearGradient(0, 0, width, 0);
    stops.forEach((colour, index) => ramp.addColorStop(index / (stops.length - 1), colour));
    ctx.fillStyle = ramp;
    ctx.fillRect(0, 0, width, height);
}

class FilmGrainGenerator {
    constructor() {
        this.canvas = document.getElementById('grainCanvas');
        this.ctx = this.canvas.getContext('2d');
        this.currentResult = null;
        this.uploadedImageElement = null;
        this.uploadedImage = false;
        this.uploadedImageBase64 = '';
        this.uploadedImageWidth = 0;
        this.uploadedImageHeight = 0;
        this.uploadToken = 0;
        this.updateTimeout = null;
        this.generationId = 0;
        this.loadingHideTimeout = null;
        this.loadingAnimTimeouts = [];
        this.loadingRaf = null;
        this.regenerateLabel = document.getElementById('regenerateBtn').textContent;
        this.filmInfoToken = 0;
        this.controlDefaults = null;
        this.sliders = [
            'grainIntensity', 'grainSize', 'contrast', 'grainDensity',
            'canvasWidth', 'canvasHeight', 'filmAge'
        ];
        this.sliderDefaults = {
            grainIntensity: 0,
            grainSize: 1.0,
            contrast: 100,
            grainDensity: 25,
            canvasWidth: 1024,
            canvasHeight: 1024,
            filmAge: 0
        };

        this.initializeControls();
    }

    async loadFilmStocks() {
        const filmStockSelect = document.getElementById('filmStock');
        try {
            const result = await invoke('get_categorized_film_stocks');
            const allNames = [];
            filmStockSelect.innerHTML = '';

            orderedCategories(result).forEach(category => {
                const manufacturers = result[category] || {};
                const optgroup = document.createElement('optgroup');
                optgroup.label = category;
                Object.keys(manufacturers).sort().forEach(manufacturer => {
                    const stocks = [...(manufacturers[manufacturer] || [])].sort();
                    stocks.forEach(stockName => {
                        const option = document.createElement('option');
                        option.value = stockName;
                        option.textContent = stockName;
                        optgroup.appendChild(option);
                        allNames.push(stockName);
                    });
                });
                if (optgroup.children.length > 0) {
                    filmStockSelect.appendChild(optgroup);
                }
            });

            if (allNames.length === 0) {
                throw new Error('Film stock list is empty');
            }
            filmStockSelect.value = chooseDefaultFilm(allNames);
        } catch (error) {
            console.error('Failed to load film stocks:', error);
            // Keep the static fallback <select> options if the backend fails.
            if (!filmStockSelect.value) {
                filmStockSelect.value = DEFAULT_FILM_STOCK;
            }
        }
        await this.updateFilmInfo();
        this.captureControlDefaults();
        this.generateInitialGrain();
    }

    // Snapshot the control values once the film list is populated, so "Reset All"
    // restores the same state the app started in.
    captureControlDefaults() {
        this.controlDefaults = {};
        document.querySelectorAll('.controls input, .controls select').forEach(el => {
            if (el.type === 'file' || !el.id) return;
            this.controlDefaults[el.id] = el.value;
        });
    }

    resetAllDefaults() {
        const defaults = this.controlDefaults;
        if (!defaults) return;
        this.clearScheduledRegeneration();

        Object.entries(defaults).forEach(([id, value]) => {
            const el = document.getElementById(id);
            if (el && el.type !== 'file') el.value = value;
        });
        this.sliders.forEach(id => this.updateSliderDisplay(id));
        this.syncCanvasLabels();

        // Reset the uploaded image state as well: "starting values" includes no upload.
        this.uploadToken += 1;
        this.uploadedImageElement = null;
        this.uploadedImage = false;
        this.uploadedImageBase64 = '';
        this.uploadedImageWidth = 0;
        this.uploadedImageHeight = 0;
        document.getElementById('saveCompositeBtn').style.display = 'none';
        document.getElementById('uploadBtn').textContent = '📁 Upload Image';
        document.getElementById('imageUpload').value = '';

        this.applyPreviewMode(document.getElementById('previewMode').value, { redraw: false });
        this.updateFilmInfo();
        this.regenerateGrain();
    }

    async updateFilmInfo() {
        const filmStock = document.getElementById('filmStock').value;
        if (!filmStock) return;
        const token = ++this.filmInfoToken;
        const setText = (id, value) => {
            const el = document.getElementById(id);
            if (el) el.textContent = value ?? '—';
        };
        try {
            const filmInfo = await invoke('get_film_info', { filmName: filmStock });
            if (token !== this.filmInfoToken || document.getElementById('filmStock').value !== filmStock) return;
            setText('filmInfoTitle', filmStock);
            setText('filmInfoDescription', filmInfo.description);
            setText('filmInfoUses', (filmInfo.primary_uses || []).join(', '));
            setText('filmInfoCharacteristics', (filmInfo.characteristics || []).join(', '));
            setText('filmInfoUsers', (filmInfo.famous_users || []).join(', '));
            setText('filmInfoEra', filmInfo.era);
            setText('filmInfoPrice', filmInfo.price_category);
            const source = value => (value === null || value === undefined || value === '') ? '—' : value;
            setText('filmInfoIso', source(filmInfo.iso));
            setText('filmInfoQuality', source(filmInfo.data_quality));
            setText('filmInfoGraininess', source(filmInfo.graininess));
            setText('filmInfoIndex', source(filmInfo.relative_index));
            setText('filmInfoMorphology', source(filmInfo.morphology));
            setText('filmInfoGrainSize', source(filmInfo.grain_size_um));
            setText('filmInfoClustering', source(filmInfo.clustering));
            setText('filmInfoPush', source(filmInfo.push_range));
            setText('filmInfoResolving', source(filmInfo.resolving_power));
            document.getElementById('filmInfoDetails').style.display = 'block';
        } catch (error) {
            if (token !== this.filmInfoToken || document.getElementById('filmStock').value !== filmStock) return;
            console.error('Failed to load film info:', error);
            setText('filmInfoTitle', filmStock);
            setText('filmInfoDescription', 'Film information not available.');
            document.getElementById('filmInfoDetails').style.display = 'none';
        }
    }

    async initializeControls() {
        await this.loadFilmStocks();

        document.getElementById('filmStock').addEventListener('change', () => {
            this.updateFilmInfo();
            this.scheduleRegeneration(0);
        });

        this.sliders.forEach(sliderId => {
            const slider = document.getElementById(sliderId);
            const valueDisplay = document.getElementById(sliderId + 'Value');
            if (!slider || !valueDisplay) return;

            slider.addEventListener('input', () => {
                this.updateSliderDisplay(sliderId);
                this.scheduleRegeneration(300);
            });
            slider.addEventListener('change', () => {
                this.updateSliderDisplay(sliderId);
                this.scheduleRegeneration(0);
            });

            slider.addEventListener('dblclick', () => {
                const defaultValue = this.sliderDefaults[sliderId];
                if (defaultValue === undefined) return;
                slider.value = defaultValue;
                this.updateSliderDisplay(sliderId);
                this.scheduleRegeneration(0);
            });

            // Click the value display to type an exact value.
            valueDisplay.addEventListener('click', () => {
                const isDensity = sliderId === 'grainDensity';
                const sliderValue = parseFloat(slider.value);
                const currentValue = isDensity ? densityFromSlider(sliderValue) : sliderValue;
                const min = isDensity ? 0.5 : parseFloat(slider.min);
                const max = isDensity ? 5.0 : parseFloat(slider.max);
                const step = isDensity ? 0.1 : (parseFloat(slider.step) || 1);

                const input = document.createElement('input');
                input.type = 'number';
                input.value = String(currentValue);
                input.min = String(min);
                input.max = String(max);
                input.step = String(step);
                const rect = valueDisplay.getBoundingClientRect();
                Object.assign(input.style, {
                    width: valueDisplay.offsetWidth + 'px',
                    height: valueDisplay.offsetHeight + 'px',
                    background: '#333',
                    border: '1px solid #555',
                    color: 'white',
                    padding: '2px 4px',
                    borderRadius: '3px',
                    fontSize: '12px',
                    textAlign: 'right',
                    position: 'fixed',
                    left: rect.left + 'px',
                    top: rect.top + 'px',
                    zIndex: '10000'
                });
                document.body.appendChild(input);
                input.focus();
                input.select();

                let finished = false;
                const finishEdit = () => {
                    if (finished) return;
                    finished = true;
                    let newValue = parseFloat(input.value);
                    if (Number.isNaN(newValue)) newValue = currentValue;
                    newValue = Math.max(min, Math.min(max, newValue));
                    slider.value = String(isDensity ? sliderFromDensity(newValue) : newValue);
                    input.remove();
                    this.updateSliderDisplay(sliderId);
                    this.scheduleRegeneration(0);
                };
                input.addEventListener('blur', finishEdit);
                input.addEventListener('keydown', event => {
                    if (event.key === 'Enter') finishEdit();
                    if (event.key === 'Escape') {
                        finished = true;
                        input.remove();
                    }
                });
            });
        });

        document.getElementById('storageType').addEventListener('change', () => this.scheduleRegeneration(0));
        document.getElementById('uploadBtn').addEventListener('click', () => document.getElementById('imageUpload').click());
        document.getElementById('imageUpload').addEventListener('change', event => this.handleImageUpload(event));
        document.getElementById('regenerateBtn').addEventListener('click', () => this.scheduleRegeneration(0));
        document.getElementById('resetAllBtn').addEventListener('click', () => this.resetAllDefaults());
        document.getElementById('saveBtn').addEventListener('click', () => this.saveImage());
        document.getElementById('saveCompositeBtn').addEventListener('click', () => this.saveCompositeImage());

        document.getElementById('previewMode').addEventListener('change', event => {
            this.applyPreviewMode(event.target.value, { redraw: true });
        });
        document.getElementById('previewBlend').addEventListener('change', () => this.redrawCurrentResult());
        document.getElementById('previewZoom').addEventListener('change', () => this.updatePreviewView());
        window.addEventListener('resize', () => this.updatePreviewView());
        this.setupPreviewPanning();
        this.initializeTabs();
    }

    initializeTabs() {
        const tabButtons = document.querySelectorAll('.tab-button');
        const tabPanels = document.querySelectorAll('.tab-panel');
        tabButtons.forEach(button => {
            button.addEventListener('click', () => {
                const targetTab = button.getAttribute('data-tab');
                tabButtons.forEach(btn => btn.classList.remove('active'));
                tabPanels.forEach(panel => panel.classList.remove('active'));
                button.classList.add('active');
                document.getElementById(targetTab + '-tab').classList.add('active');
            });
        });
    }

    applyPreviewMode(mode, { redraw = true } = {}) {
        document.getElementById('previewMode').value = mode;
        // Luminance response only makes sense when there is something visible
        // to respond to; black and the alpha matte default to flat.
        document.getElementById('previewBlend').value = (mode === 'black' || mode === 'alpha') ? 'flat' : 'luminance';
        if (redraw) this.redrawCurrentResult();
    }

    clearScheduledRegeneration() {
        if (this.updateTimeout) {
            clearTimeout(this.updateTimeout);
            this.updateTimeout = null;
        }
    }

    // Single regeneration path: debounced slider input is coalesced, and
    // immediate triggers (change, buttons, upload, reset) cancel the pending timer.
    scheduleRegeneration(delayMs = 300) {
        this.clearScheduledRegeneration();
        if (delayMs <= 0) {
            this.regenerateGrain();
            return;
        }
        this.updateTimeout = setTimeout(() => {
            this.updateTimeout = null;
            this.regenerateGrain();
        }, delayMs);
    }

    updateSliderDisplay(sliderId) {
        const slider = document.getElementById(sliderId);
        const valueDisplay = document.getElementById(sliderId + 'Value');
        if (!slider || !valueDisplay) return;
        const raw = slider.value;
        let text = raw;
        if (sliderId === 'grainIntensity') {
            const numeric = parseFloat(raw);
            text = numeric > 0 ? '+' + raw : raw;
        } else if (sliderId === 'contrast') {
            text = raw + '%';
        } else if (sliderId === 'grainSize') {
            text = parseFloat(raw).toFixed(1) + 'x';
        } else if (sliderId === 'grainDensity') {
            text = densityFromSlider(parseFloat(raw)).toFixed(1) + 'x';
        } else if (sliderId === 'filmAge') {
            text = parseFloat(raw) === 0 ? 'Fresh' : raw + 'y';
        }
        valueDisplay.textContent = text;
    }

    syncCanvasLabels() {
        document.getElementById('canvasWidthValue').textContent = document.getElementById('canvasWidth').value;
        document.getElementById('canvasHeightValue').textContent = document.getElementById('canvasHeight').value;
    }

    autoResizeCanvasToImage(imageWidth, imageHeight) {
        const { width, height } = computeCanvasSize(imageWidth, imageHeight);
        this.setCanvasControls(width, height);
    }

    setCanvasControls(width, height) {
        const clamp = value => Math.min(CANVAS_MAX, Math.max(CANVAS_MIN, Math.round(value)));
        const widthInput = document.getElementById('canvasWidth');
        const heightInput = document.getElementById('canvasHeight');
        widthInput.value = String(clamp(width));
        heightInput.value = String(clamp(height));
        // Read back the sanitised values so labels always match the actual controls.
        this.syncCanvasLabels();
        this.clearScheduledRegeneration();
    }

    readCanvasSize() {
        const width = parseInt(document.getElementById('canvasWidth').value, 10);
        const height = parseInt(document.getElementById('canvasHeight').value, 10);
        const safeWidth = Number.isFinite(width) ? Math.min(CANVAS_MAX, Math.max(CANVAS_MIN, width)) : 1024;
        const safeHeight = Number.isFinite(height) ? Math.min(CANVAS_MAX, Math.max(CANVAS_MIN, height)) : 1024;
        return { width: safeWidth, height: safeHeight };
    }

    async generateInitialGrain() {
        await this.regenerateGrain();
    }

    async regenerateGrain() {
        this.clearScheduledRegeneration();
        const params = this.getGrainParameters();
        const regenerateBtn = document.getElementById('regenerateBtn');
        const requestId = ++this.generationId;

        try {
            regenerateBtn.textContent = 'Generating...';
            regenerateBtn.disabled = true;
            this.showLoadingBar('Generating grain...');
            // Let the browser paint the loading state before invoking the backend.
            await new Promise(resolve => setTimeout(resolve, 50));
            if (requestId !== this.generationId) return;

            const buffer = await invoke('generate_grain', { params });
            // Ignore results from superseded requests so stale grain never wins.
            if (requestId !== this.generationId) return;

            const result = parseGrainResponse(buffer);
            result.filmStock = params.film_stock;
            this.displayGrainResult(result);
            this.updatePerformanceInfo(result);
            this.hideLoadingBar();
            regenerateBtn.textContent = this.regenerateLabel;
            regenerateBtn.disabled = false;
        } catch (error) {
            if (requestId !== this.generationId) return;
            console.error('Error generating grain:', error);
            this.hideLoadingBar();
            regenerateBtn.textContent = this.regenerateLabel;
            regenerateBtn.disabled = false;
            alert('Error generating grain: ' + error);
        }
    }

    showLoadingBar(text = 'Loading...') {
        const loadingBar = document.getElementById('loadingBar');
        const loadingText = document.getElementById('loadingText');
        const loadingProgress = document.getElementById('loadingProgress');
        if (this.loadingHideTimeout) {
            clearTimeout(this.loadingHideTimeout);
            this.loadingHideTimeout = null;
        }
        this.loadingAnimTimeouts.forEach(clearTimeout);
        this.loadingAnimTimeouts = [];
        if (this.loadingRaf !== null) {
            cancelAnimationFrame(this.loadingRaf);
            this.loadingRaf = null;
        }

        loadingText.textContent = text;
        loadingProgress.style.width = '0%';
        loadingBar.style.display = 'block';
        loadingBar.style.opacity = '1';

        this.loadingRaf = requestAnimationFrame(() => {
            this.loadingRaf = null;
            loadingProgress.style.width = '20%';
            this.loadingAnimTimeouts.push(setTimeout(() => { loadingProgress.style.width = '40%'; }, 100));
            this.loadingAnimTimeouts.push(setTimeout(() => { loadingProgress.style.width = '70%'; }, 200));
            this.loadingAnimTimeouts.push(setTimeout(() => { loadingProgress.style.width = '85%'; }, 300));
        });
    }

    hideLoadingBar() {
        const loadingBar = document.getElementById('loadingBar');
        const loadingProgress = document.getElementById('loadingProgress');
        if (this.loadingRaf !== null) {
            cancelAnimationFrame(this.loadingRaf);
            this.loadingRaf = null;
        }
        this.loadingAnimTimeouts.forEach(clearTimeout);
        this.loadingAnimTimeouts = [];
        loadingProgress.style.width = '100%';
        if (this.loadingHideTimeout) clearTimeout(this.loadingHideTimeout);
        this.loadingHideTimeout = setTimeout(() => {
            loadingBar.style.display = 'none';
            this.loadingHideTimeout = null;
        }, 200);
    }

    getGrainParameters() {
        const numberValue = (id, fallback) => {
            const value = parseFloat(document.getElementById(id).value);
            return Number.isFinite(value) ? value : fallback;
        };
        const { width, height } = this.readCanvasSize();
        return {
            film_stock: document.getElementById('filmStock').value,
            exposure_compensation: numberValue('grainIntensity', 0),
            size_multiplier: numberValue('grainSize', 1.0),
            contrast: numberValue('contrast', 100),
            grain_density: Math.round(densityFromSlider(numberValue('grainDensity', 25)) * 1000),
            width,
            height,
            film_age_years: numberValue('filmAge', 0),
            storage_temp: numberValue('storageType', 20)
        };
    }

    redrawCurrentResult() {
        if (!this.currentResult) return;
        try {
            this.displayGrainResult({ ...this.currentResult });
        } catch (error) {
            console.error('Failed to redraw preview:', error);
        }
    }

    displayGrainResult(result) {
        const { data, width, height } = result;
        if (data.length !== width * height * 4) {
            console.warn('Ignoring grain result whose size does not match its dimensions');
            return;
        }
        this.canvas.width = width;
        this.canvas.height = height;

        const ctx = this.ctx;
        const mode = document.getElementById('previewMode').value;
        const respond = document.getElementById('previewBlend').value === 'luminance';

        ctx.globalAlpha = 1;
        ctx.globalCompositeOperation = 'source-over';

        if (mode === 'alpha') {
            ctx.putImageData(new ImageData(alphaMatteBytes(data, width, height), width, height), 0, 0);
        } else {
            if (mode === 'image' && this.uploadedImage && this.uploadedImageElement) {
                ctx.drawImage(this.uploadedImageElement, 0, 0, width, height);
            } else if (mode === 'image') {
                ctx.fillStyle = '#000000';
                ctx.fillRect(0, 0, width, height);
            } else if (mode === 'ramp') {
                drawRamp(ctx, width, height, LUMINANCE_STOPS);
            } else if (mode === 'skin') {
                drawRamp(ctx, width, height, SKIN_STOPS);
            } else if (mode === 'gray18') {
                ctx.fillStyle = '#767676';
                ctx.fillRect(0, 0, width, height);
            } else {
                ctx.fillStyle = '#000000';
                ctx.fillRect(0, 0, width, height);
            }

            // putImageData ignores blend modes, so stage the grain on a scratch canvas.
            const grainLayer = document.createElement('canvas');
            grainLayer.width = width;
            grainLayer.height = height;
            grainLayer.getContext('2d').putImageData(new ImageData(data, width, height), 0, 0);

            ctx.globalCompositeOperation = respond ? 'overlay' : 'source-over';
            ctx.drawImage(grainLayer, 0, 0);
            ctx.globalCompositeOperation = 'source-over';
        }

        this.currentResult = result;
        this.updatePreviewView();
    }

    updatePreviewView() {
        const viewport = document.getElementById('previewViewport');
        const native = document.getElementById('previewZoom').value === 'native';
        const ratio = window.devicePixelRatio || 1;
        // The canvas uses content-box with a 1px border, so reserve 2px of the viewport.
        const fitScale = Math.min(
            Math.max(0.01, (viewport.clientWidth - 2) / this.canvas.width),
            Math.max(0.01, (viewport.clientHeight - 2) / this.canvas.height),
            1 / ratio
        );
        const scale = native ? 1 / ratio : fitScale;
        this.canvas.style.width = `${this.canvas.width * scale}px`;
        this.canvas.style.height = `${this.canvas.height * scale}px`;
        viewport.classList.toggle('native', native);
        document.getElementById('previewInfo').textContent =
            `${this.canvas.width} × ${this.canvas.height} | ${Math.round(scale * ratio * 100)}% | ` +
            (native ? 'One Image Pixel Per Display Pixel' : 'Fit — Fine Grain May Be Smoothed');
    }

    setupPreviewPanning() {
        const viewport = document.getElementById('previewViewport');
        let drag = null;
        const stop = event => {
            if (!drag || event.pointerId !== drag.id) return;
            drag = null;
            viewport.classList.remove('dragging');
            if (viewport.hasPointerCapture(event.pointerId)) viewport.releasePointerCapture(event.pointerId);
        };
        viewport.addEventListener('pointerdown', event => {
            if (drag || event.button !== 0 || document.getElementById('previewZoom').value !== 'native') return;
            drag = {
                id: event.pointerId,
                x: event.clientX,
                y: event.clientY,
                left: viewport.scrollLeft,
                top: viewport.scrollTop
            };
            viewport.setPointerCapture(event.pointerId);
            viewport.classList.add('dragging');
            event.preventDefault();
        });
        viewport.addEventListener('pointermove', event => {
            if (!drag || event.pointerId !== drag.id) return;
            if (document.getElementById('previewZoom').value !== 'native') {
                stop(event);
                return;
            }
            viewport.scrollLeft = drag.left - (event.clientX - drag.x);
            viewport.scrollTop = drag.top - (event.clientY - drag.y);
        });
        viewport.addEventListener('pointerup', stop);
        viewport.addEventListener('pointercancel', stop);
        viewport.addEventListener('lostpointercapture', stop);
    }

    updatePerformanceInfo(result) {
        const info = document.getElementById('performanceInfo');
        const time = result.generationTimeMs;
        const indicator = time < 100 ? '🚀 Instant' : time < 500 ? '⚡ Fast' : time < 2000 ? '🔄 Normal' : '🐌 Slow';
        info.textContent = `Generation time: ${time}ms | Grains: ${result.grainCount.toLocaleString()} | ${indicator}`;
    }

    handleImageUpload(event) {
        const file = event.target.files[0];
        event.target.value = '';
        if (!file) return;
        if (!isSupportedImageFile(file)) {
            alert('Unsupported image type. Please choose a PNG, JPEG, WebP, GIF or BMP image.');
            return;
        }
        const token = ++this.uploadToken;
        this.showLoadingBar('Loading image...');

        try {
            const reader = new FileReader();
            reader.onerror = () => {
                if (token !== this.uploadToken) return;
                this.hideLoadingBar();
                alert('Failed to read image file');
            };
            reader.onload = loadEvent => {
                if (token !== this.uploadToken) return;
                const dataUrl = String(loadEvent.target.result);
                const commaIndex = dataUrl.indexOf(',');
                const base64 = commaIndex >= 0 ? dataUrl.slice(commaIndex + 1) : dataUrl;
                const img = new Image();
                img.onload = () => {
                    if (token !== this.uploadToken) return;
                    if (!img.naturalWidth || !img.naturalHeight) {
                        this.hideLoadingBar();
                        alert('Failed to load image');
                        return;
                    }
                    this.uploadedImageElement = img;
                    this.uploadedImage = true;
                    this.uploadedImageBase64 = base64;
                    this.uploadedImageWidth = img.naturalWidth;
                    this.uploadedImageHeight = img.naturalHeight;

                    this.autoResizeCanvasToImage(img.naturalWidth, img.naturalHeight);
                    // Show the uploaded image immediately instead of leaving the black preview.
                    this.applyPreviewMode('image', { redraw: false });
                    document.getElementById('saveCompositeBtn').style.display = 'inline-block';
                    document.getElementById('uploadBtn').textContent = `📁 ${file.name}`;
                    this.regenerateGrain();
                };
                img.onerror = () => {
                    if (token !== this.uploadToken) return;
                    this.hideLoadingBar();
                    alert('Failed to load image. Use a PNG, JPEG, WebP, GIF or BMP file.');
                };
                img.src = dataUrl;
            };
            reader.readAsDataURL(file);
        } catch (error) {
            this.hideLoadingBar();
            alert('Error loading image: ' + error);
        }
    }

    async saveImage() {
        const result = this.currentResult;
        if (!result) {
            alert('No grain image to save');
            return;
        }
        try {
            const filename = buildSaveFilename('grain', result.filmStock);
            const saved = await invoke('save_grain_image', {
                frameId: result.frameId,
                path: filename
            });
            alert(`Grain image saved as ${saved}!`);
        } catch (error) {
            console.error('Error saving image:', error);
            alert('Error saving image: ' + error);
        }
    }

    async saveCompositeImage() {
        const result = this.currentResult;
        if (!result || !this.uploadedImage || !this.uploadedImageBase64) {
            alert('Please upload an image and generate grain first');
            return;
        }
        try {
            const filename = buildSaveFilename('composite', result.filmStock);
            const backgroundResponse = document.getElementById('previewBlend').value === 'luminance';
            const saved = await invoke('save_composite_image', {
                frameId: result.frameId,
                baseImageData: this.uploadedImageBase64,
                backgroundResponse,
                path: filename
            });
            alert(`Composite image saved as ${saved}!`);
        } catch (error) {
            console.error('Error saving composite image:', error);
            alert('Error saving composite image: ' + error);
        }
    }
}

// Initialize the application when the DOM is loaded.
document.addEventListener('DOMContentLoaded', () => {
    new FilmGrainGenerator();
});

export { FilmGrainGenerator };
