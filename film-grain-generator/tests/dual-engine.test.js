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
