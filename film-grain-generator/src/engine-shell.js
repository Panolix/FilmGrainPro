// Fork-owned infrastructure; keep upstream grain and rendering code independent.
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow, availableMonitors, PhysicalPosition, LogicalSize } from '@tauri-apps/api/window';

export function bindEngineSwitch(target, before = async () => {}) {
    const button = document.querySelector('[data-open-engine]');
    button.onclick = async () => {
        button.disabled = true;
        try { await before(); await invoke('open_engine', { engine: target }); }
        catch (error) { alert('Cannot open engine: ' + error); }
        finally { button.disabled = false; }
    };
}

// A stale snapshot from one engine must not overwrite a path edited in the other.
export class SharedPaths {
    constructor() {
        this.ids = { ffmpeg_directory:'ffmpegDirectory', output_directory:'outputDirectory' };
        this.baseline = {};
        this.pending = {};
    }
    node(key) { return document.getElementById(this.ids[key]); }
    load(settings) {
        for (const key of Object.keys(this.ids)) {
            const value = settings[key] || '';
            this.node(key).value = value;
            this.baseline[key] = value;
        }
    }
    snapshot() { return Object.fromEntries(Object.keys(this.ids).map(k => [k,this.node(k).value])); }
    begin(snapshot) {
        const patch=Object.fromEntries(Object.entries(snapshot).filter(([k,v])=>v!==this.baseline[k]||this.pending[k]));
        for (const k of Object.keys(patch)) this.pending[k]=(this.pending[k]||0)+1;
        return patch;
    }
    finish(patch,success) {
        for (const k of Object.keys(patch)) {
            this.pending[k]=Math.max(0,(this.pending[k]||0)-1);
            if(success) this.baseline[k]=patch[k];
        }
    }
    async refresh() {
        const settings = await invoke('get_app_settings');
        for (const key of Object.keys(this.ids)) {
            // Leave an in-progress local edit untouched.
            if (!this.pending[key] && this.node(key).value === this.baseline[key]) {
                this.node(key).value = settings[key] || '';
                this.baseline[key] = this.node(key).value;
            }
        }
    }
}

export function fitWindowState(state, monitors) {
    if (!state || ![state.x,state.y,state.width,state.height].every(Number.isFinite)
        || state.width < 320 || state.height < 240 || !monitors.length) return null;
    let monitor = monitors[0], best = 0;
    for (const candidate of monitors) {
        const {position:p,size:s,scaleFactor:scale} = candidate;
        const overlap = Math.max(0,Math.min(state.x+state.width*scale,p.x+s.width)-Math.max(state.x,p.x)) *
            Math.max(0,Math.min(state.y+state.height*scale,p.y+s.height)-Math.max(state.y,p.y));
        if (overlap>best) { best=overlap; monitor=candidate; }
    }
    const {position:p,size:s,scaleFactor:scale}=monitor;
    const width=Math.min(state.width,Math.max(320,(s.width-32)/scale));
    const height=Math.min(state.height,Math.max(240,(s.height-100)/scale));
    return {x:Math.round(Math.max(p.x,Math.min(state.x,p.x+s.width-width*scale-16))),
        y:Math.round(Math.max(p.y,Math.min(state.y,p.y+s.height-height*scale-80))),
        width,height,maximized:state.maximized===true};
}
export async function restoreWindow(state) {
    state=fitWindowState(state,await availableMonitors());
    if (!state) return null;
    const win=getCurrentWindow();
    await win.setPosition(new PhysicalPosition(state.x,state.y));
    await win.setSize(new LogicalSize(state.width,state.height));
    if (state.maximized) await win.maximize();
    return state;
}
export async function captureWindow(previous) {
    const win=getCurrentWindow();
    if (await win.isMinimized()) return previous;
    const maximized=await win.isMaximized();
    if (maximized && previous) return {...previous,maximized:true};
    const [position,size,scale]=await Promise.all([win.outerPosition(),win.innerSize(),win.scaleFactor()]);
    return {x:position.x,y:position.y,width:size.width/scale,height:size.height/scale,maximized};
}
export function captureFields(fields) {
    return Object.fromEntries(fields.map(field => [field.id,field.type==='checkbox'?String(field.checked):field.value]));
}
export function restoreFields(fields, values) {
    for (const field of fields) {
        const value=values?.[field.id];
        if (typeof value !== 'string') continue;
        if (field.type==='checkbox') {
            if (value==='true'||value==='false') field.checked=value==='true';
        } else if (field.tagName==='SELECT') {
            if ([...field.options].some(o=>o.value===value&&!o.disabled)) field.value=value;
        } else if (field.type==='number'||field.type==='range') {
            const n=Number(value), min=field.min===''?-Infinity:Number(field.min), max=field.max===''?Infinity:Number(field.max);
            const step=field.step==='any'?0:Number(field.step||1);
            if (value.trim()!=='' && Number.isFinite(n) && n>=min && n<=max &&
                (!step||Math.abs((n-(Number(field.min)||0))/step-Math.round((n-(Number(field.min)||0))/step))<1e-6)) field.value=value;
        }
    }
}
