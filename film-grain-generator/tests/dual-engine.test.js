import {test} from 'node:test';
import assert from 'node:assert/strict';
import {SharedPaths, captureFields, restoreFields, fitWindowState} from '../src/engine-shell.js';

test('shared paths: only changed fields, preserve queued revert and retry', () => {
    const state=new SharedPaths();
    state.baseline={ffmpeg_directory:'D:/ffmpeg',output_directory:'D:/grain'};
    const first=state.begin({ffmpeg_directory:'D:/ffmpeg',output_directory:'E:/grain'});
    assert.deepEqual(first,{output_directory:'E:/grain'});
    const revert=state.begin({ffmpeg_directory:'D:/ffmpeg',output_directory:'D:/grain'});
    assert.deepEqual(revert,{output_directory:'D:/grain'});
    state.finish(first,true);state.finish(revert,true);
    assert.equal(state.baseline.output_directory,'D:/grain');
    assert.deepEqual(state.begin(state.baseline),{});
    const fail=state.begin({ffmpeg_directory:'E:/ffmpeg',output_directory:'D:/grain'});
    state.finish(fail,false);
    assert.deepEqual(state.begin({ffmpeg_directory:'E:/ffmpeg',output_directory:'D:/grain'}),{ffmpeg_directory:'E:/ffmpeg'});
});
test('simulation controls restore only supported validated values',()=>{
    const fields=[
        {id:'grainGain',type:'range',min:'1',max:'4',step:'0.1',value:'1'},
        {id:'lockSeed',type:'checkbox',checked:true},
        {id:'previewMode',tagName:'SELECT',value:'chart',options:[{value:'chart'},{value:'image',disabled:true}]}
    ];
    restoreFields(fields,{grainGain:'2.2',lockSeed:'false',previewMode:'image'});
    assert.deepEqual(captureFields(fields),{grainGain:'2.2',lockSeed:'false',previewMode:'chart'});
    restoreFields(fields,{grainGain:'4.1',lockSeed:'maybe'});
    assert.equal(fields[0].value,'2.2');
    assert.equal(fields[1].checked,false);
});
test('simulation window restore handles disconnected displays',()=>{
    const result=fitWindowState({x:-1600,y:0,width:1400,height:900,maximized:true},[{position:{x:0,y:0},size:{width:1920,height:1080},scaleFactor:1}]);
    assert.equal(result.x,0);assert.equal(result.maximized,true);
});

test('Simulation Output: independent groups and persistent save actions', async () => {
    const {readFileSync} = await import('node:fs');
    const html = readFileSync(new URL('../upstream-120/index.html', import.meta.url), 'utf8');
    const output = html.split('<!-- Output Tab -->')[1].split('<div class="controls-footer">')[0];
    for (const id of ['format','movResolution','movMode','grainGain','movFps','movSeconds']) {
        const group = output.match(new RegExp('<div class="control-group"[^>]*>\\s*<label for="' + id + '">[\\s\\S]*?</div>'));
        assert.ok(group, id + ' must begin its own control group');
        assert.equal((group[0].match(/<label /g) || []).length, 1);
        assert.equal((group[0].match(/class="control-group"/g) || []).length, 1);
    }
    assert.match(html, /\.control-group:has\(> input\[type=range\]\)/);
    assert.match(output, /<button class="save-btn" id="saveBtn" disabled>Save Grain Only<\/button>/);
    assert.match(output, /<button class="save-btn" id="saveCompositeBtn" disabled>Save Photo<\/button>/);
    assert.doesNotMatch(output, /previewMovBtn/);
    const js = readFileSync(new URL('../upstream-120/main.js', import.meta.url), 'utf8');
    assert.doesNotMatch(js, /el\('saveCompositeBtn'\)\.hidden|previewMovBtn/);
    assert.match(js, /invoke\('upstream_save_grain_only'/);
    assert.match(js, /input\.id === 'grainGain'\) \{\s*el\('previewMode'\)\.value = 'gray50';\s*this\.schedule\(delay\)/);
});

test('both engines use the same resolution ordering without changing defaults', async () => {
    const {readFileSync} = await import('node:fs');
    for (const [path, expectedDefault] of [['../index.html', '3840x2160'], ['../upstream-120/index.html', 'canvas']]) {
        const html = readFileSync(new URL(path, import.meta.url), 'utf8');
        const options = html.match(/<select id="movResolution">([\s\S]*?)<\/select>/)[1];
        assert.deepEqual([...options.matchAll(/<option value="([^"]+)"/g)].map(m => m[1]),
            ['1920x1080', '3840x2160', '4096x2160', 'canvas']);
        assert.equal(options.match(/<option value="([^"]+)" selected>/)[1], expectedDefault);
    }
});

test('wgpu-hal and gpu-allocator use identical Windows bindings', async () => {
    const {readFileSync} = await import('node:fs');
    const lock = readFileSync(new URL('../src-tauri/Cargo.lock', import.meta.url), 'utf8');
    const windows = name => {
        const section = lock.split('[[package]]').find(p => p.includes('name = "' + name + '"'));
        assert.ok(section, name);
        const edge = section.match(/^ "windows(?: ([\d.]+))?",$/m);
        assert.ok(edge, name + ' Windows dependency');
        return edge[1] ?? '';
    };
    assert.equal(windows('wgpu-hal'), windows('gpu-allocator'));
});

test('GPU acceleration defaults on, persists, and switching preserves seed', async () => {
    const {readFileSync} = await import('node:fs');
    const html = readFileSync(new URL('../upstream-120/index.html', import.meta.url), 'utf8');
    const js = readFileSync(new URL('../upstream-120/main.js', import.meta.url), 'utf8');
    assert.match(html, /<select id="gpuAcceleration"><option value="on" selected>/);
    assert.match(js, /gpu_acceleration: value\('gpuAcceleration'\) === 'on'/);
    assert.match(js, /\['comparison', 'compareStock', 'previewMode', 'gpuAcceleration'\]\)\s*el\(id\)\.onchange = \(\) => this\.schedule\(\)/);
    const field = {id:'gpuAcceleration',tagName:'SELECT',value:'on',options:[{value:'on'},{value:'off'}]};
    restoreFields([field], {gpuAcceleration:'off'});
    assert.equal(captureFields([field]).gpuAcceleration, 'off');
});

test('shared MOV timing reports throughput and elapsed time, including finalization', async () => {
    const {movTimingText, MovTiming} = await import('../src/mov-timing.js');
    assert.equal(movTimingText(240, 100000), 'Elapsed 100.00 s · Avg 2.40 fps');
    assert.equal(movTimingText(0, 0), 'Elapsed 0.00 s · Avg 0.00 fps');
    const node = {textContent:''};
    const timing = new MovTiming(node);
    timing.start();
    timing.frame(5);
    timing.frame(3);
    assert.equal(timing.frames, 5);
    timing.stop(24);
    assert.equal(timing.frames, 24);
    assert.equal(timing.running, false);
    const value = node.textContent;
    timing.frame(25);
    timing.stop();
    assert.equal(node.textContent, value);
});

test('chromatic MOV is opt-in Simulation-only and previews the same output type', async () => {
    const {readFileSync} = await import('node:fs');
    const html = readFileSync(new URL('../upstream-120/index.html', import.meta.url), 'utf8');
    const classic = readFileSync(new URL('../index.html', import.meta.url), 'utf8');
    const js = readFileSync(new URL('../upstream-120/main.js', import.meta.url), 'utf8');
    assert.match(html, /<option value="neutral_gray" selected>/);
    assert.match(html, /<option value="chromatic_4444">Chromatic Grain/);
    assert.doesNotMatch(classic, /chromatic_4444/);
    assert.match(js, /querySelector\('\[value=chromatic_4444\]'\)\.disabled = plate/);
    assert.match(js, /plate && value\('movMode'\) === 'chromatic_4444'\)\) el\('movMode'\)\.value = 'neutral_gray'/);
    assert.match(js, /invoke\('upstream_neutral_preview', \{[^}]*chromatic \}/);
    assert.match(js, /mode: chromatic \? 'neutral_gray_4444' : value\('movMode'\)/);
});
