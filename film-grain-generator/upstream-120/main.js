import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { bindEngineSwitch, SharedPaths, restoreWindow, captureWindow, captureFields, restoreFields } from '../src/engine-shell.js';
import {
    alphaMatteBytes,
    CANVAS_MAX_PIXELS,
    buildSaveFilename,
    chooseDefaultFilm,
    computeCanvasSize,
    densityFromSlider,
    developerOptions,
    isSupportedImageFile,
    orderedCategories,
    parseGrainResponse,
    proofLabels,
    sliderFromDensity
} from './src/utils.js';
import { MovTiming } from '../src/mov-timing.js';
import { targetBytes } from './src/chart.js';
import { ProofView } from './src/view.js';

const el = (id) => document.getElementById(id);
const value = (id) => el(id).value;
const number = (id) => Number(value(id));
const text = (id, content) => {
    el(id).textContent = content;
};

function randomize() {
    el('seed').value = crypto.getRandomValues(new Uint32Array(1))[0];
}

function modelSection(title, info) {
    const section = document.createElement('section');
    const heading = document.createElement('strong');
    heading.textContent = title;
    section.append(heading);
    for (const [key, label] of [['strength', 'Strength'], ['texture', 'Texture'], ['colour', 'Color']]) {
        const line = document.createElement('div');
        const field = document.createElement('span');
        field.textContent = `${label}: `;
        line.append(field, info[key]);
        section.append(line);
    }
    const note = document.createElement('small');
    note.textContent = info.conditions;
    section.append(note);
    return section;
}

function settings() {
    return {
        film_stock: value('filmStock'),
        seed: number('seed'),
        exposure_compensation: number('grainIntensity'),
        size_multiplier: number('grainSize'),
        contrast: number('contrast'),
        grain_density: Math.round(densityFromSlider(number('grainDensity')) * 1000),
        width: number('canvasWidth'),
        height: number('canvasHeight'),
        film_age_years: number('filmAge'),
        storage_temp: number('storageType')
    };
}

function scanSettings() {
    return {
        layered: value('workflow') === 'layered',
        gpu_acceleration: value('gpuAcceleration') === 'on',
        rms_reference: value('grainBasis') === 'rms',
        developer: el('developer').disabled ? null : value('developer') || null,
        dye_clouds: value('colorTexture') === 'clouds',
        exposure: number('exposure'),
        softness: number('softness'),
        dpi: number('dpi'),
        halo: number('halo')
    };
}
function engine() { return value('workflow') === 'plate' ? 'overlay' : 'simulation'; }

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
        case 'grainGain':
        case 'grainSize':
        case 'halo':
            return `${n}×`;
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
        if (event.key === 'Enter') label.click();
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
        field.style.width = '68px';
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
        this.initialize().catch((error) => { this.fail(error); getCurrentWindow().show().catch(console.error); });
    }

    async loadStocks() {
        const catalog = await invoke('upstream_get_categorized_film_stocks');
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

    async updateFilmInfo() {
        const stock = value('filmStock');
        text('filmInfoTitle', stock);
        el('filmInfoDetails').style.display = 'none';
        try {
            const info = await invoke('upstream_get_film_info', { filmName: stock });
            if (value('filmStock') !== stock) return;
            el('filmCoverage').replaceChildren(...info.coverage.flatMap(([name, detail]) => {
                const term = document.createElement('dt');
                const description = document.createElement('dd');
                term.textContent = name;
                description.textContent = detail;
                return [term, description];
            }));
            const fields = {
                Description: 'description',
                Uses: 'primary_uses',
                Characteristics: 'characteristics',
                Users: 'famous_users',
                Era: 'era',
                Price: 'price_category',
                Iso: 'iso',
                Quality: 'data_quality',
                Graininess: 'graininess',
                Index: 'relative_index',
                Morphology: 'morphology',
                GrainSize: 'grain_size_um',
                Clustering: 'clustering',
                Push: 'push_range',
                Resolving: 'resolving_power',
                MeasuredProfile: 'measured_profile',
                MeasuredCurves: 'measured_curves',
                MeasuredDevelopment: 'measured_development'
            };
            for (const [suffix, key] of Object.entries(fields)) {
                const field = el(`filmInfo${suffix}`);
                const item = Array.isArray(info[key]) ? info[key].join(', ') : info[key];
                field.textContent = item || '—';
                if (field.parentElement.classList.contains('info-section'))
                    field.parentElement.hidden = !item;
            }
            el('filmInfoDetails').style.display = 'block';
        } catch (error) {
            if (stock === value('filmStock'))
                text('filmInfoDescription', `Film information unavailable: ${error}`);
        }
    }

    async initialize() {
        await this.loadStocks();
        this.sharedPaths = new SharedPaths();
        this.saveQueue = Promise.resolve();
        this.fields = [...document.querySelectorAll('.controls input[id]:not([type=file]):not([type=text]), .controls select[id], .hero-container select[id], #split')];
        this.defaults = captureFields(this.fields);
        try {
            const saved = await invoke('get_app_settings');
            this.sharedPaths.load(saved);
            restoreFields(this.fields,saved.simulation?.ui_values);
            this.windowState = await restoreWindow(saved.simulation?.window_state);
        } catch (error) { text('settingsStatus',String(error)); }
        await getCurrentWindow().show();
        this.sliders.forEach((input) => configureSlider(input, (delay) => {
            if (input.id === 'grainGain') {
                el('previewMode').value = 'gray50';
                this.schedule(delay);
            } else this.edit(delay);
        }));
        document.querySelectorAll('.tab-button').forEach((button) => {
            button.onclick = () => {
                document
                    .querySelectorAll('.tab-button, .tab-panel')
                    .forEach((node) => node.classList.remove('active'));
                button.classList.add('active');
                el(`${button.dataset.tab}-tab`).classList.add('active');
            };
        });
        el('filmStock').onchange = () => {
            this.updateFilmInfo();
            this.edit();
        };
        for (const id of ['storageType', 'dpi', 'previewBlend', 'grainBasis', 'colorTexture', 'developer']) {
            el(id).onchange = () => this.edit();
        }
        for (const id of ['comparison', 'compareStock', 'previewMode', 'gpuAcceleration'])
            el(id).onchange = () => this.schedule();
        el('workflow').onchange = () => {
            if (value('workflow') !== 'plate' && ['black','alpha'].includes(value('previewMode')))
                el('previewMode').value = this.file ? 'image' : 'chart';
            this.schedule();
        };
        el('seed').onchange = () => {
            el('seed').value = Math.min(4294967295, Math.max(0, Math.round(number('seed'))));
            this.schedule();
        };
        el('uploadBtn').onclick = el('openOutput').onclick = () => el('imageUpload').click();
        el('imageUpload').onchange = (event) => this.open(event.target);
        el('resetAllBtn').onclick = () => this.reset();
        el('regenerateBtn').onclick = () => {
            randomize();
            this.schedule();
        };
        el('saveBtn').onclick = () => this.save(true);
        el('saveCompositeBtn').onclick = () => this.save(false);
        el('movResolution').onchange = () => {
            if (value('movResolution') !== 'canvas') {
                const [w,h] = value('movResolution').split('x').map(Number);
                el('canvasWidth').value = w; el('canvasHeight').value = h;
                this.schedule();
            }
        };
        for (const id of ['canvasWidth','canvasHeight']) {
            el(id).addEventListener('input', () => { el('movResolution').value = 'canvas'; });
            el(id).addEventListener('change', () => { el('movResolution').value = 'canvas'; });
        }
        el('movMode').onchange = () => {
            if (value('movMode') === 'chromatic_4444') el('previewMode').value = 'gray50';
            if (value('previewMode') === 'gray50') this.schedule();
            else { this.sync(); this.scheduleSettingsSave(); }
        };
        el('saveMovBtn').onclick = () => this.saveMov();
        el('cancelMovBtn').onclick = async () => {
            try { await invoke('upstream_cancel_mov'); text('movStatus','Cancelling…'); }
            catch (e) { text('movStatus',String(e)); }
        };
        listen('upstream-mov-progress', ({payload}) => {
            if (!this.exporting) return;
            el('movProgress').max = payload.total; el('movProgress').value = payload.frame;
            this.movTiming?.frame(payload.frame);
            text('movStatus', payload.frame === payload.total ? 'Finalizing MOV…' : `${payload.frame} / ${payload.total} frames`);
        }).catch(error => console.error('MOV progress listener:',error));
        bindEngineSwitch('classic', () => this.persistSettings());
        for (const [field,button] of [['ffmpegDirectory','browseFfmpegBtn'],['outputDirectory','browseOutputBtn']]) {
            el(button).onclick = async () => {
                el(button).disabled=true;
                try {
                    const chosen=await invoke('choose_settings_directory',{initial:value(field)});
                    if (chosen!==null) { el(field).value=chosen; this.scheduleSettingsSave(); }
                } catch (error) {text('settingsStatus',String(error));}
                finally {el(button).disabled=false;}
            };
        }
        el('saveSettingsBtn').onclick = () => this.persistSettings().then(()=>text('settingsStatus','Settings saved.')).catch(e=>text('settingsStatus',String(e)));
        document.addEventListener('change', () => this.scheduleSettingsSave());
        document.addEventListener('input', () => this.scheduleSettingsSave());
        window.addEventListener('focus', () => this.sharedPaths.refresh().catch(e=>text('settingsStatus',String(e))));
        const win=getCurrentWindow();
        const moved=()=>{clearTimeout(this.windowTimer);this.windowTimer=setTimeout(async()=>{
            if (this.closing) return;
            try { this.windowState=await captureWindow(this.windowState); this.scheduleSettingsSave(); }
            catch(e){text('settingsStatus',String(e));}
        },200);};
        try {
            this.windowState=await captureWindow(this.windowState);
            await win.onMoved(moved); await win.onResized(moved);
            await win.onCloseRequested(async event=>{
                event.preventDefault();
                if(this.closing) return;
                if(this.exporting){alert('Finish or cancel MOV export before closing.');return;}
                this.closing=true;
                try {
                    document.activeElement?.blur();
                    clearTimeout(this.windowTimer); clearTimeout(this.settingsTimer);
                    this.windowState=await captureWindow(this.windowState);
                    await this.persistSettings(); await win.destroy();
                } catch(e){this.closing=false;alert('Cannot save settings: '+e);}
            });
        } catch(e){text('settingsStatus',String(e));}
        this.ready=true;
        this.updateFilmInfo();
        this.schedule();
    }

    scheduleSettingsSave() {
        if (!this.ready || this.closing) return;
        clearTimeout(this.settingsTimer);
        this.settingsTimer=setTimeout(()=>this.persistSettings().catch(e=>text('settingsStatus',String(e))),400);
    }

    persistSettings() {
        const ui_values=captureFields(this.fields);
        // Uploaded images are session-local; the next launch uses a test target.
        if(ui_values.previewMode==='image') ui_values.previewMode='chart';
        const settings={ui_values,window_state:this.windowState||null};
        const shared=this.sharedPaths.begin(this.sharedPaths.snapshot());
        this.saveQueue=this.saveQueue.catch(()=>{}).then(async()=>{
            let success=false;
            try { await invoke('save_simulation_settings',{settings,shared}); success=true; }
            finally { this.sharedPaths.finish(shared,success); }
        });
        return this.saveQueue;
    }

    open(input) {
        const file = input.files[0];
        input.value = '';
        if (!file) return;
        if (!isSupportedImageFile(file) || file.size > 192 * 1024 * 1024) {
            alert('Choose a PNG, TIFF, JPEG, WebP, GIF or BMP up to 192 MiB.');
            return;
        }
        this.file = file;
        el('previewMode').querySelector('[value=image]').disabled = false;
        el('previewMode').value = 'image';
        text('uploadBtn', file.name);
        this.schedule();
    }

    reset() {
        this.file = this.source = this.lastSized = null;
        this.view.center = { x: 0.5, y: 0.5 };
        restoreFields(this.fields,this.defaults);
        el('filmStock').value = this.defaultStock;
        el('compareStock').value = 'CineStill BwXX';
        el('previewMode').querySelector('[value=image]').disabled = true;
        text('uploadBtn', 'Open photograph…');
        this.updateFilmInfo();
        this.schedule();
    }

    isolated() {
        return ['black', 'alpha', 'gray50'].includes(value('previewMode'));
    }

    sync() {
        if (['black','alpha'].includes(value('previewMode'))) el('workflow').value = 'plate';
        if (value('movResolution') !== 'canvas' && value('movResolution') !== `${number('canvasWidth')}x${number('canvasHeight')}`) el('movResolution').value = 'canvas';
        if (number('canvasWidth') * number('canvasHeight') > CANVAS_MAX_PIXELS) {
            el('movResolution').value = 'canvas';
            el('canvasHeight').value = Math.floor(CANVAS_MAX_PIXELS / number('canvasWidth'));
        }
        const plate = value('workflow') === 'plate';
        el('movMode').querySelector('[value=transparent]').disabled = !plate;
        el('movMode').querySelector('[value=chromatic_4444]').disabled = plate;
        if ((!plate && value('movMode') === 'transparent') || (plate && value('movMode') === 'chromatic_4444')) el('movMode').value = 'neutral_gray';
        text('movHint', plate ? 'Uses the original overlay RGBA or its mean-centred dark luma. FFmpeg and destination follow shared Settings.' :
            value('movMode') === 'chromatic_4444'
                ? 'Retains the simulated color residuals (B&W stocks remain neutral). MOV only; Save Grain Only still exports neutral-gray PNG.'
                : 'Extracts signed luma residuals from a uniform 18% gray simulation (no scene content or halation). FFmpeg and destination follow shared Settings.');
        const compare = el('comparison');
        if (this.isolated() || (plate && compare.value === 'stock')) compare.value = 'off';
        compare.disabled = this.isolated();
        compare.querySelector('[value=stock]').disabled = plate;
        el('compareStock').hidden = compare.value !== 'stock';
        const stocks = compare.value === 'stock' ? ['filmStock', 'compareStock'] : ['filmStock'];
        const { supported, enabled } = developerOptions(stocks.map(value), value('grainBasis'), number('grainIntensity'));
        el('developerControl').hidden = plate || !supported.length;
        el('developer').disabled = plate || !enabled;
        text('developerHint', enabled
            ? `Optional grain strength from Schmidt’s microscope study. Applies to ${supported.join(' and ')}.`
            : 'Choose 48 µm RMS and set development to 0 to compare developers. The stock reference is active.');
        el('cloudControl').hidden = plate || !stocks.some(
            (id) => el(id).selectedOptions[0]?.parentElement.label === 'Color Negative Films'
        );
        el('compareBar').hidden = compare.value === 'off';
        const [left, right] = proofLabels(compare.value, value('filmStock'), value('compareStock'));
        text('leftName', left);
        text('rightName', right);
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
        el('halo').disabled = ![value('filmStock'), compare.value === 'stock' && value('compareStock')].some(
            (name) => /^CineStill (50D|400D|800T)$/.test(name)
        );
        el('saveCompositeBtn').title = this.isolated()
            ? 'Choose a photograph or test target in Basic to save a composite.'
            : 'Save the finished photograph or test target.';
        el('saveBtn').title = plate ? 'Export transparent grain PNG.' : 'Export the neutral-gray residual PNG at the selected gain.';
        this.sliders.forEach((input) => text(`${input.id}Value`, sliderText(input)));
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
        this.scheduleSettingsSave();
        text('activeModel', '');
        this.timer = setTimeout(() => this.render(id), delay);
    }

    buttons() {
        el('saveBtn').disabled = this.saving || !this.previewReady || !this.result;
        el('saveCompositeBtn').disabled = this.saving || !this.previewReady || !this.result?.id;
        el('saveMovBtn').disabled = !!this.exporting;
        el('cancelMovBtn').hidden = !this.exporting;
    }

    async prepare(mode, id) {
        const { width, height } = settings();
        const key = mode === 'image' ? this.file : mode === 'reference' ? mode : `${mode}:${width}:${height}`;
        if (this.source?.key === key) return this.source;
        let bytes;
        if (mode === 'image') bytes = await this.file.arrayBuffer();
        else if (mode === 'reference') bytes = await (await fetch('/upstream-120-reference.jpg')).arrayBuffer();
        else bytes = await targetBytes(mode, width, height);
        if (id !== this.request) return;
        this.source = null;
        const [sourceId, w, h] = await invoke('upstream_load_source', new Uint8Array(bytes));
        if (id !== this.request) return;
        if (['image', 'reference'].includes(mode) && this.lastSized !== key) {
            this.lastSized = key;
            const size = computeCanvasSize(w, h);
            el('movResolution').value = 'canvas';
            el('canvasWidth').value = size.width;
            el('canvasHeight').value = size.height;
            this.sync();
        }
        this.view.center = { x: 0.5, y: 0.5 };
        this.source = { key, sourceId, width: w, height: h };
        return this.source;
    }

    async render(id) {
        el('loadingBar').style.display = 'block';
        el('loadingBar').style.opacity = 1;
        el('loadingProgress').style.width = '45%';
        const mode = value('previewMode');
        const workflow = value('workflow');
        const isolated = this.isolated();
        try {
            const source = isolated ? null : await this.prepare(mode, id);
            if (isolated && this.source) {
                this.source = null;
                await invoke('upstream_clear_studio');
            }
            if (id !== this.request) return;
            const params = settings();
            if (mode === 'gray50') {
                const chromatic = workflow !== 'plate' && value('movMode') === 'chromatic_4444';
                const gray = parseGrainResponse(await invoke('upstream_neutral_preview', { params, scan: scanSettings(), engine: engine(), gain: number('grainGain'), chromatic }));
                if (id !== this.request) return;
                this.result = { stock: params.film_stock };
                await this.view.show({width:gray.width,height:gray.height,local:isolatedPlate(gray,mode)});
                if (id !== this.request) return;
                text('performanceInfo', `${gray.gpuUsed ? "GPU + CPU" : "CPU"} · ${gray.generationTimeMs} ms · Seed ${params.seed}`);
                text('activeModel', workflow === 'plate' ? '50% Gray + Dark Grain · MOV luma reference' : chromatic ? 'Film Simulation · chromatic residual · MOV reference' : 'Film Simulation · 18% gray signed residual · MOV luma reference');
                this.previewReady = true; this.buttons(); return;
            }
            const plate =
                workflow === 'plate' ? parseGrainResponse(await invoke('upstream_generate_grain', { params })) : null;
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
                    `${plate.grainCount.toLocaleString()} grains · ${plate.generationTimeMs} ms`
                );
                text('activeModel', 'Grain Overlay · 8-bit transparent PNG');
            } else {
                const compare = value('comparison');
                const recipe = {
                    source_id: source.sourceId,
                    params,
                    overlay_id: plate?.frameId ?? null,
                    compare: compare === 'stock' ? value('compareStock') : null,
                    respond: value('previewBlend') === 'luminance',
                    scan: scanSettings()
                };
                const proof = await invoke('upstream_render_photo', { recipe });
                if (id !== this.request) return;
                this.result = { plate, stock, id: proof.id };
                const left = proof.comparison ? 'comparison' : compare === 'source' ? 'source' : null;
                await this.view.show({ ...source, id: proof.id, left });
                if (id !== this.request) return;
                text('performanceInfo', `${stock} · ${proof.provenance?.compute_backend ?? "CPU"} · ${proof.ms} ms · Seed ${params.seed}`);
                const panel = el('activeModel');
                if (proof.provenance) {
                    panel.replaceChildren(modelSection(proof.comparison ? `Right · ${el('rightName').textContent}` : 'Active model', proof.provenance));
                    if (proof.comparison) panel.append(modelSection(`Left · ${el('leftName').textContent}`, proof.comparison));
                } else {
                    panel.textContent = 'Grain Overlay · 8-bit composite';
                }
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
        this.buttons();
        text('previewInfo', `Could not render: ${error}`);
        text('performanceInfo', '');
        console.error(error);
    }

    async saveMov() {
        if (this.exporting) return;
        const params = settings();
        const chromatic = value('movMode') === 'chromatic_4444';
        const options = { fps: number('movFps'), seconds: number('movSeconds'), mode: chromatic ? 'neutral_gray_4444' : value('movMode'), gain: number('grainGain'), chromatic };
        if (!Number.isInteger(options.seconds) || options.seconds < 1 || options.seconds > 60 ||
            params.width < 512 || params.height < 512 || params.width % 2 || params.height % 2) {
            text('movStatus', 'Choose even canvas dimensions ≥512 and whole seconds from 1–60.'); return;
        }
        const scan = scanSettings();
        const exportEngine = engine();
        this.exporting = true; this.buttons();
        this.movTiming = new MovTiming(el('movTiming'));
        text('movTiming', '');
        el('movProgress').hidden = false;
        el('movProgress').max = options.fps * options.seconds; el('movProgress').value = 0;
        text('movStatus','Starting FFmpeg…');
        try {
            await this.persistSettings();
            this.movTiming.start();
            const saved = await invoke('upstream_save_mov',{params,scan,engine:exportEngine,options});
            this.movTiming.stop(options.fps * options.seconds);
            text('movStatus', `Saved: ${saved}`);
        } catch (e) { text('movStatus', String(e)); }
        finally { this.movTiming.stop(); this.exporting = false; this.buttons(); }
    }

    async save(grainOnly) {
        const result = this.result;
        if (!result || !this.previewReady || this.saving || (!grainOnly && !result.id)) return;
        const recipe = { params: settings(), scan: scanSettings(), engine: engine(), gain: number('grainGain') };
        const format = result.plate ? 'png8' : value('format');
        this.saving = true;
        this.buttons();
        try {
            await this.persistSettings();
            const path = buildSaveFilename(grainOnly ? 'grain' : 'composite', result.stock);
            const saved = grainOnly
                ? (result.plate
                    ? await invoke('upstream_save_grain_image', { frameId: result.plate.frameId, path })
                    : await invoke('upstream_save_grain_only', { ...recipe, path }))
                : await invoke('upstream_save_photo', {
                      id: result.id,
                      path,
                      format
                  });
            alert(`Saved: ${saved}`);
        } catch (error) {
            alert(`Save failed: ${error}`);
        } finally {
            this.saving = false;
            this.buttons();
        }
    }
}

document.addEventListener('DOMContentLoaded', () => new FilmGrainGenerator());
