// Run with Node 24+. Generate an AMI with a native Zstd encoder independent of the WebView decoder.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {zstdCompressSync} = require('node:zlib');
const assets = path.join(__dirname,'../android/assets');
const zip = require(path.join(assets,'vendor/zip-core-2.25.1.min.js'));
const fzstd = require(path.join(assets,'vendor/fzstd-0.1.1.js'));
const flac = new Function(fs.readFileSync(path.join(assets,'ami-flac.js'),'utf8')+'\nreturn AmiFlac;')();
const bankModule = new Function('zip','fzstd','AmiFlac',fs.readFileSync(path.join(assets,'instrument-bank.js'),'utf8')+'\nreturn InstrumentBank;');
const bank = bankModule(zip,fzstd,flac);
// The writer and reader use the same method identifier, but different implementations.
const codec = zip.getRegisteredCodecs().find(item => item.compressionMethod === 93);
zip.registerCodec({...codec, CompressionStream:class extends TransformStream {
  constructor() {
    const chunks = [];
    super({transform(chunk) { chunks.push(chunk); },
      flush(controller) { controller.enqueue(zstdCompressSync(Buffer.concat(chunks))); }});
  }
}});

async function archive(badMap = false, version = 1, shared = false, refs = {}) {
  const writer = new zip.ZipWriter(new zip.BlobWriter(),{compressionMethod:93});
  const patches = ['Solo','Section','Layer'].map((name,sample) => ({
    name,sample,family:'Strings',root:60,mode:'Gate',points:[0,0,8,8],gain:1,attack:0,release:.1
  }));
  patches[1].keymap = {61:badMap ? 99 : 2};
  if (shared) patches[1].keymap[62]=0;
  patches[1].note_map = {61:72};
  const manifest = {version,roots:[0,1],patches,samples:patches.map(() => ({rate:44100,channels:1,format:"I16",codec:"zstd",frames:8}))};
  for (const [id, fields] of Object.entries(refs)) Object.assign(manifest.samples[id], fields);
  await writer.add('instruments.json',new zip.TextReader(JSON.stringify(manifest)));
  for (let i=0;i<3;i++) {
    if (manifest.samples[i].pcm_ref != null) continue;
    await writer.add('samples/'+i+'.pcm',new zip.Uint8ArrayReader(new Uint8Array(16).fill(i)));
  }
  return writer.close();
}

test('a selected alias keeps its own source and shares one decoded payload',async () => {
  const file = await bank.read(await archive(false,1,false,{1:{pcm_ref:0,source:'snare'},2:{pcm_ref:0}}));
  try {
    for (const {sounds} of [await file.extract(1),await file.pack([1])]) {
      assert.equal(sounds[0],undefined);
      assert.equal(sounds[1].source,'snare');
      assert.equal(sounds[1].blob,sounds[2].blob);
      assert.equal(sounds[1].blob.size,16);
    }
  } finally { await file.close(); }
  for (const bad of [{1:{pcm_ref:1}},{1:{pcm_ref:2}},{1:{pcm_ref:0,rate:22050}},
                     {1:{pcm_ref:0},2:{pcm_ref:1}}]) {
    await assert.rejects(bank.read(await archive(false,1,false,bad)), /잘못된 샘플/);
  }
});

test('rejects other AMI versions', async () => {
  for (const version of [2,3,4,5]) await assert.rejects(bank.read(await archive(false, version)), /업데이트/);
  for (const version of [0,-1,'2',2.5,null]) await assert.rejects(bank.read(await archive(false, version)), /지원하지 않는 악기 모음 버전/);
});

test('choosing a root keeps its mapped PCM and excludes other instruments',async() => {
  const file = await bank.read(await archive());
  try {
    assert.deepEqual(file.choices.map(c=>c.name),['Solo','Section']);
    const selected = await file.extract(1);
    assert.deepEqual(Object.keys(selected.sounds),['1','2']);
    assert.equal(selected.voices[1].note_map[61],72);
    assert.equal(selected.sounds[2].rate,44100);
    assert.deepEqual(new Uint8Array(await selected.sounds[2].blob.arrayBuffer()),new Uint8Array(16).fill(2));
    await assert.rejects(file.extract(2));
  } finally { await file.close(); }
});
test('rejects an invalid keymap before offering an instrument',async() => {
  await assert.rejects(bank.read(await archive(true)),/건반 매핑/);
});

test('packing a selection reads shared samples once and keeps stored FLAC compressed', async () => {
  const file = await bank.read(await archive(false,1,true));
  try {
    const progress=[];
    const selected=await file.pack([0,1],(n,total)=>progress.push([n,total]));
    assert.deepEqual(Object.keys(selected.voices),['0','1','2']);
    assert.deepEqual(progress,[[1,3],[2,3],[3,3]]);
    assert.deepEqual(Object.keys((await file.pack([0])).sounds),['0']);
    await assert.rejects(file.pack([2]));
  } finally { await file.close(); }
  const mixed = await bank.read(await fs.openAsBlob(path.join(__dirname,'fixtures/mixed-pcm-v4.ami')));
  try {
    const {sounds} = await mixed.pack([0,1,3]);
    assert.equal(await sounds[0].blob.slice(0,4).text(),'fLaC');
    assert.equal(sounds[1].packedFlac,true);
    assert.equal(sounds[3].packedFlac,false);
    assert.equal(sounds[2],undefined);
  } finally { await mixed.close(); }
});

test('imported surfaces play the default articulation in sparse and high registers', () => {
  const fit=new Function(fs.readFileSync(path.join(assets,'bank-picker.js'),'utf8')+'\nreturn fitImportedZones;')();
  const note=key=>({role:'note',key});
  const patch={family:'Strings',root:60,regions:[{keys:[56,82],trigger:'Attack',technique:0}],switches:{60:1}};
  const strings=[28,33,38,43,50].map(note);
  fit(strings,patch);
  assert.ok(strings.every(z=>z.key>=56 && z.key<=82 && z.key!==60));
  const drums=[36,38,42,45].map(note);
  fit(drums,{family:'Drums',root:42,keymap:{42:0,65:1,72:2,80:3}});
  assert.equal(drums[2].key,42);
  assert.deepEqual(drums.map(z=>z.key).sort((a,b)=>a-b),[42,65,72,80]);
  const breath={role:'breath',key:72};
  fit([breath,{role:'hole'},{role:'hole'}],{...patch,family:'Wind',regions:[
    {keys:[83,83],trigger:'Attack',technique:0},{keys:[88,88],trigger:'Attack',technique:0}]});
  assert.ok(breath.fingering.every(offset=>[83,88].includes(breath.key+offset)));
});

test('the bundled cello exposes both strengths and the two alternating short bows', async () => {
  const file = await bank.read(new Blob([fs.readFileSync(path.join(__dirname,'../examples/cello-study.ami'))]));
  try {
    const choice = file.choices[0];
    const instrument = await file.extract(choice.id);
    const root = instrument.voices[choice.id];
    assert.equal(file.choices.length,1);
    assert.equal(Object.keys(instrument.sounds).length,10);
    const triggered = [];
    const audio = {
      currentTime:0, destination:{},
      createGain() { return { gain:{cancelScheduledValues(){},setValueAtTime(){},linearRampToValueAtTime(){},setTargetAtTime(){}},connect(node){return node;},disconnect(){} }; },
      createBufferSource() { return {playbackRate:{},connect(){},start(){triggered.push(this.buffer.tag);},stop(){}}; }
    };
    for(const [id,sound] of Object.entries(instrument.sounds)){
      assert.equal(sound.channels,2);
      sound.buffer={sampleRate:48000,tag:id};
    }
    const hit=(velocity)=>{bank.play(audio,instrument,60,velocity,()=>{}).release();return triggered.at(-1);};
    const low=hit(.49),high=hit(.5);
    assert.notEqual(low,high);
    bank.play(audio,instrument,37,.8,()=>{}).release();
    assert.equal(instrument.performance.technique,root.switches[37]);
    const first=hit(.8),second=hit(.8);assert.notEqual(first,second);assert.equal(hit(.8),first);
    bank.control(instrument,11,.34);assert.equal(instrument.performance.expression,.34);
  } finally { await file.close(); }
});

test('an imported crossfaded loop binds a single buffer per Web Audio source', () => {
  const makeBuffer=(_,length,sampleRate)=>{
    const data=new Float32Array(length);
    return {length,sampleRate,numberOfChannels:1,getChannelData:()=>data};
  };
  const original=makeBuffer(1,12,44100), buffers=[];
  const audio={currentTime:0,destination:{},createBuffer:makeBuffer,
    createGain:()=>({gain:{setValueAtTime(){}},connect:node=>node}),
    createBufferSource:()=>({playbackRate:{},connect(){},start(){},
      set buffer(value){assert.ok(!this.bound,'Web Audio only permits one binding');this.bound=value;buffers.push(value);}})};
  const patch={sample:0,mode:'Loop',root:60,points:[0,2,10,12],crossfade:2,gain:1,attack:0};
  const prepared={root:0,voices:{0:patch},sounds:{0:{rate:44100,buffer:original}}};
  for(const key of [60,64]) bank.play(audio,prepared,key,.8,()=>{});
  assert.equal(buffers.length,2);assert.equal(buffers[0],buffers[1]);assert.notEqual(buffers[0],original);
});

test('native AMI export restores exact stereo PCM at every precision', async () => {
  const pcm = [[-32768,32767,1,0],[-1,0,2**-23,1-2**-23],[-1,0,2**-31,.5],[-0,1e-30,1,0]];
  const file = await bank.read(await fs.openAsBlob(path.join(__dirname,'fixtures/mixed-pcm-v4.ami')));
  try {
    for (const {id} of file.choices) {
      const s = (await file.extract(id)).sounds[id];
      assert.equal(s.codec, id===3 ? 'zstd' : 'flac');
      const bytes = new DataView(await s.blob.arrayBuffer());
      for(let i=0;i<2800;i++) assert.equal(id===0 ? bytes.getInt16(i*2,true) : bytes.getFloat32(i*4,true),Math.fround(pcm[id][i%4]));
    }
  } finally { await file.close(); }
});

test('bundled tones play offline across editable pad mappings and reopen with fresh controls', async t => {
  const fetched = [];
  t.mock.method(globalThis, 'fetch', async url => {
    assert.match(url, /^sounds\/(keys|drums|strings|wind)\.ami$/);
    fetched.push(url);
    return new Response(await fs.openAsBlob(path.join(assets, url)));
  });
  const audio = {sampleRate:48000, createBuffer(channels, frames, rate) {
    const pcm = Array.from({length:channels}, () => new Float32Array(frames));
    return {sampleRate:rate, length:frames, numberOfChannels:channels, getChannelData:i=>pcm[i]};
  }};
  for (const kind of ['keys','drums','strings','wind']) {
    const selected = await bank.prepareStock(audio, kind);
    const root = selected.voices[selected.root];
    const layers = (key, strength) => root.regions.filter(r => key >= r.keys[0] && key <= r.keys[1] &&
      Math.fround(strength) >= r.strength[0] && Math.fround(strength) <= r.strength[1]);
    for (let key=0; key<128; key++)
      for (const strength of [.01,.45,.5,.74,.8,1])
        assert.ok(layers(key,strength).length, `${kind} missing ${key}/${strength}`);
    const leaf = (key, strength=.8) => selected.voices[layers(key,strength)[0].target];
    if (kind === 'keys') assert.notEqual(leaf(60,.2).sample, leaf(60,.9).sample);
    if (kind === 'strings') assert.notEqual(leaf(28).sample, leaf(43).sample);
    if (kind === 'wind') assert.ok(leaf(72).mode === 'Loop' && leaf(72).points[2]>leaf(72).points[1]);
    if (kind === 'drums') {
      assert.equal(new Set([36,38,42,45].map(k=>leaf(k).sample)).size,4);
      assert.equal(leaf(46).soundfont.exclusive_class,leaf(42).soundfont.exclusive_class);
      assert.equal(leaf(46).mode,'OneShot');
      assert.equal(root.note_map[120],38);
    }
    for (const sample of Object.values(selected.sounds)) {
      assert.equal(sample.buffer.length,sample.frames);
      assert.equal(sample.buffer.numberOfChannels,sample.channels);
    }
    bank.control(selected,64,1);
    const reopened = await bank.prepareStock(audio,kind);
    assert.strictEqual(reopened.sounds,selected.sounds);
    assert.equal(reopened.performance,undefined);
  }
  assert.equal(fetched.length,4);
});

test('FLAC header, CRC, length and truncation failures are rejected', async () => {
  const reader = new zip.ZipReader(new zip.BlobReader(await fs.openAsBlob(path.join(__dirname,'fixtures/mixed-pcm-v4.ami'))));
  try {
    const files = await reader.getEntries();
    const entry = files.find(x=>x.filename.endsWith('.flac'));
    const data = await entry.getData(new zip.Uint8ArrayWriter());
    const info = new DataView(data.buffer, data.byteOffset);
    const sample = {channels:2, rate:info.getUint32(18)>>>12, format:'F32'};
    const frames = info.getUint32(22);
    await flac.decode(data,sample,frames);
    await assert.rejects(flac.decode(data,sample,frames+1), /길이/);
    await assert.rejects(flac.decode(data.subarray(0,-1),sample,frames), /FLAC/);
    const corrupt = data.slice();
    corrupt[corrupt.length-1] ^= 1;
    await assert.rejects(flac.decode(corrupt,sample,frames), /CRC/);
    data[0] ^= 1;
    await assert.rejects(flac.decode(data,sample,frames), /헤더/);
  } finally { await reader.close(); }
});

// 외부 도구는 교차 시험용이다. 앱의 재생 경로에서는 사용하지 않는다.
test('reference FLAC streams reconstruct every PCM sample across stereo modes', {
  skip: !process.env.AMIGO_TEST_FFMPEG
}, async t => {
  const {execFileSync} = require('node:child_process');
  const frames = 15971;
  const temp = fs.mkdtempSync(path.join(require('node:os').tmpdir(),'amigo-flac-'));
  t.after(()=>fs.rmSync(temp, {recursive:true,force:true}));
  const file = path.join(temp,'input.pcm');
  for (const bits of [16,24]) {
    const raw = Buffer.alloc(frames*2*bits/8);
    const scale = 2 ** (bits-1);
    for (let i=0; i<frames; ++i) {
      const left = Math.floor(scale*.9*Math.sin(i*.09));
      const right = i%32 === 0 ? -left : left + i%17;
      raw.writeIntLE(left,i*2*bits/8,bits/8);
      raw.writeIntLE(right,(i*2+1)*bits/8,bits/8);
    }
    fs.writeFileSync(file,raw);
    for (const mode of ['indep','left_side','right_side','mid_side']) {
      const stream = execFileSync('ffmpeg', ['-v','error','-f','s'+bits+'le','-ar','44100','-ac','2',
        '-i',file,'-c:a','flac','-ch_mode',mode,'-f','flac','pipe:1'],{timeout:10000});
      const sample = {channels:2,rate:44100,format:bits === 16 ? 'I16' : 'F32'};
      const result = new DataView(await (await flac.decode(stream,sample,frames)).arrayBuffer());
      for (let i=0; i<frames*2; i++) {
        const n = raw.readIntLE(i*bits/8,bits/8);
        if (bits === 16) assert.equal(result.getInt16(i*2,true),n);
        else assert.equal(result.getFloat32(i*4,true),n/scale);
      }
    }
  }
});
