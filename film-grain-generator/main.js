import { invoke } from '@tauri-apps/api/core';
import {
    alphaMatteBytes,
    buildSaveFilename,
    chooseDefaultFilm,
    computeCanvasSize,
    densityFromSlider,
    developerOptions,
    isSupportedImageFile,
    orderedCategories,
    parseGrainResponse,
    proofLabels,
    sliderFromDensity,
    strengthParamsFromGain
} from './src/utils.js';
import { targetBytes } from './src/chart.js';
import { ProofView } from './src/view.js';

const el = (id) => document.getElementById(id);
const value = (id) => el(id).value;
const number = (id) => Number(value(id));
const text = (id, content) => {
    el(id).textContent = content;
};

function randomize() {
    // Keep random seeds short and readable while still allowing full u32 manual input.
    el('seed').value = 1 + (crypto.getRandomValues(new Uint32Array(1))[0] % 99999);
}

function settings() {
    const plate = value('workflow') === 'plate';
    // Film Simulation exposes one strength control; Grain Overlay keeps its
    // particle density/opacity controls. Both map to the same backend fields.
    const strength = plate
        ? {
              contrast: number('contrast'),
              grain_density: Math.round(densityFromSlider(number('grainDensity')) * 1000)
          }
        : strengthParamsFromGain(number('strengthGain'));
    return {
        film_stock: value('filmStock'),
        seed: number('seed'),
        exposure_compensation: number('grainIntensity'),
        size_multiplier: number('grainSize'),
        contrast: strength.contrast,
        grain_density: strength.grain_density,
        width: number('canvasWidth'),
        height: number('canvasHeight'),
        film_age_years: number('filmAge'),
        storage_temp: number('storageType')
    };
}

function updateSliderTrack(input) {
    const min = Number(input.min);
    const max = Number(input.max);
    const val = Number(input.value);
    const span = max - min;
    const pct = span > 0 ? Math.max(0, Math.min(100, ((val - min) / span) * 100)) : 0;
    if (input.classList.contains('is-bipolar')) {
        const zeroPct = span > 0 ? Math.max(0, Math.min(100, ((0 - min) / span) * 100)) : 50;
        input.style.setProperty('--bi-lo', `${Math.min(zeroPct, pct)}%`);
        input.style.setProperty('--bi-hi', `${Math.max(zeroPct, pct)}%`);
    } else {
        input.style.setProperty('--pct', `${pct}%`);
    }
}

function sliderText(input) {
    const n = Number(input.value);
    switch (input.id) {
        case 'grainDensity':
            return `${densityFromSlider(n).toFixed(2)}×`;
        case 'grainIntensity':
        case 'exposure':
            return `${n > 0 ? '+' : ''}${n}`;
        case 'contrast':
            return `${n}%`;
        case 'strengthGain':
            return `${Number.isInteger(n) ? n : n.toFixed(1)}%`;
        case 'grainSize':
        case 'halo':
            return `${n.toFixed(1)}×`;
        case 'softness':
            return `${n.toFixed(1)} µm`;
        case 'canvasWidth':
        case 'canvasHeight':
            return `${Math.round(n)} px`;
        case 'filmAge':
            return n ? `${n}y` : 'Fresh';
        default:
            return input.value;
    }
}

function configureSlider(input, changed) {
    const label = el(`${input.id}Value`);
    const update = () => {
        label.textContent = sliderText(input);
        updateSliderTrack(input);
    };
    update();
    input.oninput = () => {
        update();
        changed(240);
    };
    input.onchange = () => {
        update();
        changed(0);
    };
    input.ondblclick = () => {
        input.value = input.defaultValue;
        input.onchange();
    };
    label.tabIndex = 0;
    label.setAttribute('role', 'button');
    label.setAttribute('aria-label', `Edit ${input.labels[0].textContent}`);
    label.onkeydown = (event) => {
        if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault();
            label.click();
        }
    };
    label.onclick = () => {
        if (input.disabled || label.firstElementChild) return;
        const density = input.id === 'grainDensity';
        const field = document.createElement('input');
        field.type = 'number';
        field.min = density ? 0.5 : input.min;
        field.max = density ? 5 : input.max;
        field.step = density ? 0.01 : input.step;
        field.value = density ? densityFromSlider(input.value) : input.value;
        field.setAttribute('aria-label', input.labels[0].textContent);
        field.onkeydown = (e) => {
            if (e.key === 'Escape') field.value = '';
            if (['Enter', 'Escape'].includes(e.key)) {
                e.stopPropagation();
                field.blur();
            }
        };
        field.onblur = () => {
            if (field.value !== '') {
                input.value = density ? sliderFromDensity(field.value) : field.value;
                input.onchange();
            } else update();
        };
        label.replaceChildren(field);
        field.focus();
        field.select();
    };
}

function isolatedPlate(result, mode) {
    const { width, height, data } = result;
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d');
    ctx.putImageData(
        new ImageData(mode === 'alpha' ? alphaMatteBytes(data, width, height) : data, width, height),
        0,
        0
    );
    ctx.globalCompositeOperation = 'destination-over';
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, width, height);
    return canvas;
}

export class FilmGrainGenerator {
    constructor() {
        this.view = new ProofView(el('grainCanvas'));
        this.sliders = [...document.querySelectorAll('.controls input[type=range]')];
        this.request = 0;
        this.provenance = null;
        this.strengthMatch = null;
        this.comparisonMode = 'off';
        this.initialize().catch((error) => this.fail(error));
    }

    async loadStocks() {
        const catalog = await invoke('get_categorized_film_stocks');
        const names = [];
        const groups = [];
        for (const category of orderedCategories(catalog)) {
            const group = document.createElement('optgroup');
            group.label = category;
            for (const manufacturer of Object.keys(catalog[category]).sort()) {
                for (const name of [...catalog[category][manufacturer]].sort()) {
                    group.append(new Option(name, name));
                    names.push(name);
                }
            }
            if (group.children.length) groups.push(group);
        }
        if (!names.length) throw new Error('Film stock list is empty');
        el('filmStock').replaceChildren(...groups);
        el('compareStock').replaceChildren(...groups.map((group) => group.cloneNode(true)));
        this.defaultStock = chooseDefaultFilm(names);
        el('filmStock').value = this.defaultStock;
        el('compareStock').value = 'CineStill BwXX';
    }

    showToast(message, isError = false) {
        const toast = el('toast');
        clearTimeout(this.toastTimer);
        toast.textContent = message;
        toast.classList.toggle('is-error', isError);
        toast.hidden = false;
        this.toastTimer = setTimeout(() => {
            toast.hidden = true;
        }, isError ? 4200 : 2800);
    }

    setInfoOpen(open) {
        const popover = el('filmInfoPopover');
        const active = document.activeElement;
        const wasOpen = !popover.hidden;
        popover.hidden = !open;
        el('filmInfoBtn').setAttribute('aria-expanded', String(open));
        if (open) {
            popover.scrollTop = 0;
            el('filmInfoClose')?.focus();
        } else if (wasOpen && active && popover.contains(active)) {
            el('filmInfoBtn').focus();
        }
    }

    async updateFilmInfo() {
        const stock = value('filmStock');
        const category = el('filmStock').selectedOptions[0]?.parentElement?.label || '';
        text('filmInfoTitle', stock);
        text('filmInfoMeta', category);
        el('filmInfoDetails').hidden = true;
        el('filmInfoPopover').scrollTop = 0;
        try {
            const info = await invoke('get_film_info', { filmName: stock });
            if (value('filmStock') !== stock) return;
            const metaParts = [info.iso ? `ISO ${info.iso}` : null, category].filter(Boolean);
            text('filmInfoMeta', metaParts.join(' · '));
            text('filmInfoDescription', info.description || '');
            el('filmInfoDescription').hidden = !info.description;
            const cards = {
                Graininess: 'graininess',
                Push: 'push_range',
                Era: 'era',
                Price: 'price_category'
            };
            for (const [suffix, key] of Object.entries(cards)) {
                text(`filmInfo${suffix}`, info[key] || '—');
            }
            const sections = {
                Characteristics: 'characteristics',
                Users: 'famous_users',
                Morphology: 'morphology',
                GrainSize: 'grain_size_um',
                Resolving: 'resolving_power',
                MeasuredProfile: 'measured_profile'
            };
            for (const [suffix, key] of Object.entries(sections)) {
                const field = el(`filmInfo${suffix}`);
                const item = Array.isArray(info[key]) ? info[key].join(', ') : info[key];
                field.textContent = item || '';
                field.parentElement.hidden = !item;
            }
            const uses = Array.isArray(info.primary_uses) ? info.primary_uses.filter(Boolean) : [];
            const usesWrap = el('filmInfoUses');
            usesWrap.replaceChildren(
                ...uses.map((use) => {
                    const chip = document.createElement('span');
                    chip.className = 'film-use-chip';
                    chip.textContent = use;
                    return chip;
                })
            );
            usesWrap.hidden = uses.length === 0;
            el('filmInfoDetails').hidden = false;
        } catch (error) {
            if (stock === value('filmStock')) {
                text('filmInfoDescription', `Film information unavailable: ${error}`);
                el('filmInfoDescription').hidden = false;
            }
        }
    }

    async initialize() {
        await this.loadStocks();
        this.sliders.forEach((input) => configureSlider(input, (delay) => this.edit(delay)));
        const tabs = [...document.querySelectorAll('.tab-button')];
        const activateTab = (button) => {
            tabs.forEach((node) => {
                const active = node === button;
                node.classList.toggle('active', active);
                node.setAttribute('aria-selected', String(active));
                node.tabIndex = active ? 0 : -1;
            });
            document.querySelectorAll('.tab-panel').forEach((panel) => {
                panel.classList.toggle('active', panel.id === `${button.dataset.tab}-tab`);
            });
        };
        const initialTab = tabs.find((node) => node.classList.contains('active')) || tabs[0];
        if (initialTab) activateTab(initialTab);
        tabs.forEach((button, index) => {
            button.onclick = () => activateTab(button);
            button.onkeydown = (event) => {
                let nextIndex = -1;
                if (event.key === 'ArrowRight') nextIndex = (index + 1) % tabs.length;
                else if (event.key === 'ArrowLeft') nextIndex = (index - 1 + tabs.length) % tabs.length;
                else if (event.key === 'Home') nextIndex = 0;
                else if (event.key === 'End') nextIndex = tabs.length - 1;
                if (nextIndex === -1) return;
                event.preventDefault();
                const next = tabs[nextIndex];
                activateTab(next);
                next.focus();
            };
        });
        el('filmInfoBtn').onclick = (event) => {
            event.stopPropagation();
            this.setInfoOpen(el('filmInfoPopover').hidden);
        };
        el('filmInfoClose').onclick = () => this.setInfoOpen(false);
        document.addEventListener('click', (event) => {
            const pop = el('filmInfoPopover');
            if (!pop.hidden && !pop.contains(event.target) && !el('filmInfoBtn').contains(event.target)) {
                this.setInfoOpen(false);
            }
        });
        document.addEventListener('keydown', (event) => {
            if (event.key === 'Escape' && !el('filmInfoPopover').hidden) {
                this.setInfoOpen(false);
            }
        });
        el('filmStock').onchange = () => {
            this.updateFilmInfo();
            this.edit();
        };
        for (const id of ['storageType', 'dpi', 'previewBlend', 'grainBasis', 'colorTexture', 'developer']) {
            el(id).onchange = () => this.edit();
        }
        for (const id of ['comparison', 'compareStock', 'previewMode', 'matchStrength'])
            el(id).onchange = () => this.schedule();
        el('workflow').onchange = () => {
            if (value('workflow') !== 'plate' && this.isolated())
                el('previewMode').value = this.file ? 'image' : 'chart';
            if (value('workflow') === 'plate' && value('comparison') === 'development')
                el('comparison').value = 'off';
            this.schedule();
        };
        el('seed').onchange = () => {
            el('seed').value = Math.min(4294967295, Math.max(0, Math.round(number('seed'))));
            this.schedule();
        };
        el('uploadBtn').onclick = () => el('imageUpload').click();
        el('imageUpload').onchange = (event) => this.open(event.target);
        el('resetAllBtn').onclick = () => this.reset();
        el('regenerateBtn').onclick = () => {
            randomize();
            this.schedule();
        };
        el('saveBtn').onclick = () => this.save(true);
        el('saveCompositeBtn').onclick = () => this.save(false);
        this.updateFilmInfo();
        this.schedule();
    }

    open(input) {
        const file = input.files[0];
        input.value = '';
        if (!file) return;
        if (!isSupportedImageFile(file) || file.size > 192 * 1024 * 1024) {
            this.showToast('Choose a PNG, TIFF, JPEG, WebP, GIF or BMP up to 192 MiB.', true);
            return;
        }
        this.file = file;
        el('previewMode').querySelector('[value=image]').disabled = false;
        el('previewMode').value = 'image';
        text('uploadBtn', file.name);
        el('uploadBtn').title = file.name;
        this.schedule();
    }

    reset() {
        this.file = this.source = this.lastSized = null;
        this.view.center = { x: 0.5, y: 0.5 };
        for (const input of document.querySelectorAll('input')) {
            if (input.type === 'checkbox') input.checked = input.defaultChecked;
            else input.value = input.defaultValue;
        }
        for (const select of document.querySelectorAll('select')) {
            select.value =
                Array.from(select.options).find((o) => o.defaultSelected)?.value ?? select.options[0].value;
        }
        el('filmStock').value = this.defaultStock;
        el('compareStock').value = 'CineStill BwXX';
        el('previewMode').querySelector('[value=image]').disabled = true;
        text('uploadBtn', 'Open photograph…');
        el('uploadBtn').title = '';
        el('split').style.setProperty('--pct', '50%');
        this.strengthMatch = null;
        this.updateFilmInfo();
        this.schedule();
    }

    isolated() {
        return ['black', 'alpha'].includes(value('previewMode'));
    }

    sync() {
        if (this.isolated()) el('workflow').value = 'plate';
        const plate = value('workflow') === 'plate';
        const compare = el('comparison');
        const developmentOption = compare.querySelector('[value=development]');
        const stockOption = compare.querySelector('[value=stock]');
        if (developmentOption) developmentOption.disabled = plate || this.isolated();
        if (this.isolated() || (plate && ['stock', 'development'].includes(compare.value))) {
            compare.value = 'off';
        }
        compare.disabled = this.isolated();
        stockOption.disabled = plate;
        const mode = compare.value;
        const strengthComparison = ['stock', 'development'].includes(mode);
        el('compareStockWrap').hidden = mode !== 'stock';
        el('matchStrengthWrap').hidden = !strengthComparison;
        if (plate || !strengthComparison || !el('matchStrength').checked) {
            this.strengthMatch = null;
            el('strengthMatchInfo').hidden = true;
            el('strengthMatchInfo').textContent = '';
        }
        const stocks = mode === 'stock' ? ['filmStock', 'compareStock'] : ['filmStock'];
        const { supported, enabled } = developerOptions(stocks.map(value), value('grainBasis'), number('grainIntensity'));
        el('developerControl').hidden = plate || !supported.length;
        el('developer').disabled = plate || !enabled;
        text('developerHint', enabled
            ? `Optional grain strength from Schmidt’s microscope study. Applies to ${supported.join(' and ')}.`
            : 'Choose 48 µm RMS and set development to 0 to compare developers. The stock reference is active.');
        const hasColorNegative = stocks.some(
            (id) => el(id).selectedOptions[0]?.parentElement.label === 'Color Negative Films'
        );
        el('cloudControl').hidden = plate || !hasColorNegative;
        el('textureDetails').hidden = plate || !hasColorNegative;
        el('compareBar').hidden = mode === 'off';
        const [left, right] = proofLabels(mode, value('filmStock'), value('compareStock'), number('grainIntensity'));
        text('leftName', left);
        text('rightName', right);
        text(
            'developmentHint',
            mode === 'development'
                ? 'Compare development: the left side stays at normal development (0 stops) and the right side follows this slider. Every other control stays linked.'
                : '0 is normal development. Push (+) or pull (−) in stops to change grain without changing exposure.'
        );
        document.querySelectorAll('[data-plate]').forEach((node) => {
            node.hidden = !plate;
        });
        document.querySelectorAll('[data-film]').forEach((node) => {
            node.hidden = plate;
        });
        text(
            'workflowHint',
            plate
                ? 'Create a transparent PNG for use in an editor. Black shows the grain and Alpha shows its opacity.'
                : 'Explore 35 mm grain on the chart or compare stocks at 100%. Choose 18% Gray to isolate the texture.'
        );
        el('previewBlend').disabled = this.isolated();
        const image = ['image', 'reference'].includes(value('previewMode'));
        el('canvasWidth').disabled = el('canvasHeight').disabled = image && !plate;
        el('halo').disabled = ![value('filmStock'), mode === 'stock' && value('compareStock')].some(
            (name) => /^CineStill (50D|400D|800T)$/.test(name)
        );
        el('saveCompositeBtn').hidden = this.isolated();
        text('saveCompositeBtn', image ? 'Save photograph + grain' : 'Save test target + grain');
        this.sliders.forEach((input) => {
            text(`${input.id}Value`, sliderText(input));
            updateSliderTrack(input);
        });
    }

    renderStrengthMatch() {
        const info = el('strengthMatchInfo');
        const match = this.strengthMatch;
        if (!match || !this.provenance?.comparison) {
            info.hidden = true;
            info.textContent = '';
            return;
        }
        if (!match.enabled) {
            info.textContent = `Strength matching unavailable: ${match.reason || 'the reference patch could not be matched.'}`;
            info.hidden = false;
            return;
        }
        const [leftName, rightName] = proofLabels(
            this.comparisonMode,
            value('filmStock'),
            value('compareStock'),
            number('grainIntensity')
        );
        const leftFactor = Number(match.comparison_factor ?? 1).toFixed(2);
        const rightFactor = Number(match.primary_factor ?? 1).toFixed(2);
        const target = Number(match.target_sd ?? 0).toFixed(2);
        const leftChroma = Number(match.comparison_chroma_sd ?? 0).toFixed(2);
        const rightChroma = Number(match.primary_chroma_sd ?? 0).toFixed(2);
        info.textContent =
            `Matched strength at 18% gray (sRGB ${match.tone_srgb}): ${leftName} ×${leftFactor} · ` +
            `${rightName} ×${rightFactor} · target luminance σ ${target} codes · chroma σ ${leftChroma} / ${rightChroma} codes. ` +
            'One factor per side, applied across the whole image.';
        info.hidden = false;
    }

    edit(delay = 0) {
        if (!el('lockSeed').checked) randomize();
        this.schedule(delay);
    }

    schedule(delay = 0) {
        const id = ++this.request;
        clearTimeout(this.timer);
        this.view.invalidate();
        this.result = null;
        this.previewReady = false;
        this.buttons();
        this.sync();
        this.timer = setTimeout(() => this.render(id), delay);
    }

    buttons() {
        el('saveBtn').disabled = this.saving || !this.previewReady || !this.result?.plate;
        el('saveCompositeBtn').disabled = this.saving || !this.previewReady || !this.result?.id;
    }

    async prepare(mode, id) {
        const { width, height } = settings();
        const key = mode === 'image' ? this.file : mode === 'reference' ? mode : `${mode}:${width}:${height}`;
        if (this.source?.key === key) return this.source;
        let bytes;
        if (mode === 'image') bytes = await this.file.arrayBuffer();
        else if (mode === 'reference') {
            const response = await fetch('/rocket.jpg');
            if (!response.ok) throw new Error(`Reference photograph unavailable (${response.status})`);
            bytes = await response.arrayBuffer();
        } else bytes = await targetBytes(mode, width, height);
        if (id !== this.request) return;
        this.source = null;
        const [sourceId, w, h] = await invoke('load_source', new Uint8Array(bytes));
        if (id !== this.request) return;
        if (mode === 'image' && this.lastSized !== key) {
            this.lastSized = key;
            const size = computeCanvasSize(w, h);
            el('canvasWidth').value = size.width;
            el('canvasHeight').value = size.height;
            this.sync();
        }
        this.view.center = { x: 0.5, y: 0.5 };
        this.source = { key, sourceId, width: w, height: h };
        return this.source;
    }

    async render(id) {
        el('loadingBar').style.display = 'flex';
        el('loadingBar').style.opacity = 1;
        el('loadingProgress').style.width = '45%';
        const mode = value('previewMode');
        const workflow = value('workflow');
        const isolated = this.isolated();
        try {
            const source = isolated ? null : await this.prepare(mode, id);
            if (isolated && this.source) {
                const expectedSourceId = this.source.sourceId;
                this.source = null;
                await invoke('clear_studio', { expectedSourceId });
            }
            if (id !== this.request) return;
            const params = settings();
            const plate =
                workflow === 'plate' ? parseGrainResponse(await invoke('generate_grain', { params })) : null;
            if (id !== this.request) return;
            const stock = params.film_stock;
            if (isolated) {
                this.result = { plate, stock };
                await this.view.show({
                    width: plate.width,
                    height: plate.height,
                    local: isolatedPlate(plate, mode)
                });
                if (id !== this.request) return;
                text(
                    'performanceInfo',
                    `· ${plate.grainCount.toLocaleString()} grains · ${plate.generationTimeMs} ms`
                );
            } else {
                const compare = value('comparison');
                const recipe = {
                    source_id: source.sourceId,
                    params,
                    overlay_id: plate?.frameId ?? null,
                    compare: compare === 'stock' ? value('compareStock') : null,
                    compare_development: compare === 'development',
                    match_strength:
                        el('matchStrength').checked && ['stock', 'development'].includes(compare),
                    respond: value('previewBlend') === 'luminance',
                    scan: {
                        layered: workflow === 'layered',
                        rms_reference: value('grainBasis') === 'rms',
                        developer: el('developer').disabled ? null : value('developer') || null,
                        dye_clouds: value('colorTexture') === 'clouds',
                        exposure: number('exposure'),
                        softness: number('softness'),
                        dpi: number('dpi'),
                        halo: number('halo')
                    }
                };
                const proof = await invoke('render_photo', { recipe });
                if (id !== this.request) return;
                this.result = { plate, stock, id: proof.id };
                this.comparisonMode = compare;
                if (proof.provenance) {
                    this.provenance = { primary: proof.provenance, comparison: proof.comparison };
                    this.strengthMatch = proof.strength_match;
                } else {
                    this.provenance = null;
                    this.strengthMatch = null;
                }
                this.renderStrengthMatch();
                const left = proof.comparison ? 'comparison' : compare === 'source' ? 'source' : null;
                await this.view.show({ ...source, id: proof.id, left });
                if (id !== this.request) return;
                text('performanceInfo', `· ${stock} · ${proof.ms} ms · Seed ${params.seed}`);
            }
            this.previewReady = true;
            this.buttons();
        } catch (error) {
            if (id === this.request) this.fail(error);
        } finally {
            if (id === this.request) el('loadingBar').style.display = 'none';
        }
    }

    fail(error) {
        this.result = null;
        this.provenance = null;
        this.strengthMatch = null;
        this.view.clear();
        el('strengthMatchInfo').hidden = true;
        el('strengthMatchInfo').textContent = '';
        this.buttons();
        text('previewInfo', `Could not render: ${error}`);
        text('performanceInfo', '');
        console.error(error);
    }

    async save(grainOnly) {
        const result = this.result;
        if (!result || this.saving) return;
        this.saving = true;
        this.buttons();
        try {
            const path = buildSaveFilename(grainOnly ? 'grain' : 'composite', result.stock);
            const saved = grainOnly
                ? await invoke('save_grain_image', { frameId: result.plate.frameId, path })
                : await invoke('save_photo', {
                      id: result.id,
                      path,
                      format: result.plate ? 'png8' : value('format')
                  });
            this.showToast(`Saved to Downloads: ${saved}`);
        } catch (error) {
            this.showToast(`Save failed: ${error}`, true);
        } finally {
            this.saving = false;
            this.buttons();
        }
    }
}

document.addEventListener('DOMContentLoaded', () => new FilmGrainGenerator());
