'use strict';

// Both the installed WebView and the desktop companion read the editor's ZIP/Zstd banks offline.
const InstrumentBank = (() => {
  const kinds = new Map([['Keys','keys'], ['Drums','drums'], ['Strings','strings'], ['Wind','wind']]);
  const check = (ok, message) => { if (!ok) throw new Error(message); };
  const frameBytes = sample => sample.channels * (sample.format === "F32" ? 4 : 2);
  const index = (value, length) => Number.isSafeInteger(value) && value >= 0 && value < length;

  zip.configure({useWebWorkers: false});
  zip.registerCodec({
    compressionMethod: 93, format: 'zstd',
    DecompressionStream: class extends TransformStream {
      constructor(_format, options) {
        let decoder, size = 0;
        super({
          start(controller) {
            decoder = new fzstd.Decompress(chunk => {
              size += chunk.length;
              check(size <= options.uncompressedSize, '압축을 푼 데이터가 너무 큽니다');
              controller.enqueue(chunk.slice());
            });
          },
          transform(chunk) { decoder.push(chunk, false); },
          flush() { decoder.push(new Uint8Array(), true); }
        });
      }
    }
  });

  const {info: flacBits, decode: decodeFlac} = AmiFlac;

  function references(patches, roots) {
    const pending = new Set(roots), voices = {}, sampleIds = new Set();
    for (const id of pending) {
      const patch = patches[id];
      voices[id] = patch;
      sampleIds.add(patch.sample);
      for (const r of patch.regions ?? []) pending.add(r.target);
      for (const child of Object.values(patch.keymap ?? {})) pending.add(child);
    }
    return {voices, sampleIds};
  }

  async function read(file) {
    const reader = new zip.ZipReader(new zip.BlobReader(file));
    try {
      const entries = new Map();
      for await (const item of reader.getEntriesGenerator()) {
        if (item.directory) continue;
        check(!entries.has(item.filename), '중복된 파일 이름입니다');
        entries.set(item.filename, item);
      }
      const manifest = entries.get('instruments.json');
      check(manifest && manifest.compressionMethod === 93, '악기 목록을 읽을 수 없습니다');
      const bank = JSON.parse(await manifest.getData(new zip.TextWriter(), {checkSignature:true}));
      const supportedVersion = 1;
      check(!Number.isSafeInteger(bank?.version) || bank.version <= supportedVersion,
        '새 버전의 파일입니다. 앱을 업데이트해 주세요.');
      check(bank?.version === supportedVersion, '지원하지 않는 악기 모음 버전입니다');
      const {roots, patches, samples} = bank;
      check(Array.isArray(patches) && Array.isArray(samples) && Array.isArray(roots) &&
        roots.length && roots.every(i => index(i, patches.length)) && new Set(roots).size === roots.length,
        '잘못된 악기 목록입니다');
      const pcm = samples.map((s,i) => {
        const codec = s.codec;
        const flac = codec === 'flac';
        check(flac || codec === 'zstd', '지원하지 않는 샘플 코덱입니다');
        // 원본 악기를 선택하지 않아도 참조한 음원을 직접 찾는다. 다단 참조는 허용하지 않는다.
        const owner = s.pcm_ref ?? i;
        if (s.pcm_ref != null) {
          const first = samples[owner];
          check(index(owner,i) && first.pcm_ref == null &&
            ['codec','format','frames','channels','rate'].every(k => first[k] === s[k]), '잘못된 샘플입니다');
        }
        const item = entries.get('samples/'+owner+(flac?'.flac':'.pcm'));
        check(item && item.compressionMethod === (flac ? 0 : 93) && ["I16","F32"].includes(s.format) &&
          Number.isInteger(s.channels) && index(s.channels - 1, 32) &&
          (s.source === undefined || typeof s.source === 'string') &&
          Number.isInteger(s.rate) && s.rate > 0 && s.rate <= 0xffffffff, '잘못된 샘플입니다');
        const frames = s.frames;
        check(Number.isSafeInteger(frames) && frames >= 0 &&
          (flac ? s.channels <= 8 && frames > 0 : frames * frameBytes(s) === item.uncompressedSize), '잘못된 샘플 길이입니다');
        check(Number.isSafeInteger(frames * frameBytes(s)), '잘못된 샘플 크기입니다');
        return {item,frames,flac,owner};
      });
      for (const p of patches) {
        if (p.tone != null) {
          const t=p.tone;
          const sources=['Wheel','Brightness','Dynamics','Expression','Pressure','Velocity'];
          check([t.brightness_source,t.vibrato_source].every(s=>s===undefined || sources.includes(s)),'잘못된 변조 입력입니다');
          check(typeof t==='object' && !Array.isArray(t) &&
            Object.entries({delay:[0,60],hold:[0,60],decay:[0,60],sustain:[0,1],q:[.1,12],
              sweep_octaves:[-8,8],sweep_seconds:[0,60],brightness_octaves:[0,8],
              vibrato_hz:[0,20],vibrato_cents:[0,200],cutoff_hz:[0,24000]}).every(
              ([k,[lo,hi]])=>t[k]===undefined || (Number.isFinite(t[k]) && t[k]>=lo && t[k]<=hi)) &&
            (!t.cutoff_hz || t.cutoff_hz>=20),'잘못된 음색 설정입니다');
        }
        const points = p.points;
        check(kinds.has(p.family) && typeof p.name === 'string' && index(p.root,128) &&
          index(p.sample,samples.length) && ['OneShot','Gate','Loop'].includes(p.mode) &&
          Array.isArray(points) && points.length === 4 && points.every((v,i) => Number.isSafeInteger(v) &&
            v >= 0 && (!i || v >= points[i-1])) && points[0] < points[3] &&
          points[3] <= pcm[p.sample].frames &&
          [p.attack,p.release,p.gain].every(Number.isFinite) && p.attack >= 0 && p.release >= 0 &&
          (p.default_level === undefined || (Number.isFinite(p.default_level) && p.default_level >= 0 && p.default_level <= 1)) &&
          (p.fade_on_release == null || typeof p.fade_on_release === 'boolean'), '잘못된 악기 설정입니다');
        check((p.techniques === undefined || (Array.isArray(p.techniques) && p.techniques.length <= 101 &&
          p.techniques.every(t => typeof t === 'string'))) &&
          (p.crossfade === undefined || (Number.isSafeInteger(p.crossfade) && p.crossfade >= 0)) &&
          (p.auxiliary === undefined || typeof p.auxiliary === 'boolean'), '잘못된 악기 설정입니다');
        check(Array.isArray(p.regions??[]) && (p.regions??[]).every(r =>
          index(r.target,patches.length) && r.keys?.length===2 && r.keys.every(v=>index(v,128)) && r.keys[0]<=r.keys[1] &&
          r.strength?.length===2 && r.strength.every(Number.isFinite) && r.strength[0]>=0 && r.strength[1]<=1 && r.strength[0]<=r.strength[1] &&
          r.sequence?.length===2 && r.sequence.every(Number.isInteger) && r.sequence[0]>0 && r.sequence[0]<=r.sequence[1] && r.sequence[1]<=65535 &&
          index(r.technique,Math.max(1,p.techniques?.length??0)) && Number.isFinite(r.gain) && r.gain >= 0 &&
          (r.interval == null || (Number.isInteger(r.interval) && r.interval >= -32768 && r.interval <= 32767)) &&
          ['Attack','First','Legato','Release'].includes(r.trigger) && (r.dynamic == null || (Array.isArray(r.dynamic) && r.dynamic.length===3 && r.dynamic.every(Number.isFinite) &&
          r.dynamic[0]>=0 && r.dynamic[0]<=r.dynamic[1] && r.dynamic[1]<=r.dynamic[2] && r.dynamic[2]<=1))), '잘못된 샘플 영역입니다');
        for (const [map, limit] of [[p.keymap, patches.length], [p.note_map, 128], [p.switches, Math.max(1,p.techniques?.length??0)]]) {
          check(Object.entries(map ?? {}).every(([k,v]) => String(Number(k)) === k && index(Number(k),128) && index(v,limit)),
            '잘못된 건반 매핑입니다');
        }
      }
      return {
        choices: roots.map(id => ({id, name:patches[id].name, kind:kinds.get(patches[id].family)})),
        close: () => reader.close(),
        async pack(selected, progress) {
          const valid = new Set(roots);
          check(selected.length && selected.every(id => valid.has(id)), '악기를 선택하세요');
          const {voices, sampleIds} = references(patches,selected), sounds = {};
          let done = 0;
          const blobs = new Map();
          for (const id of sampleIds) {
            const {item,frames,flac,owner} = pcm[id];
            if (!blobs.has(owner)) {
              const blob = await item.getData(new zip.BlobWriter(), {checkSignature:true});
              if (flac) flacBits(new Uint8Array(await blob.slice(0,42).arrayBuffer()),samples[id],frames);
              blobs.set(owner, blob);
            }
            const blob = blobs.get(owner);
            sounds[id] = {...samples[id], frames, packedFlac:flac, blob};
            progress?.(++done,sampleIds.size);
          }
          return {voices,sounds};
        },
        async extract(root, audio) {
          check(roots.includes(root), '악기를 선택하세요');
          const {voices,sampleIds} = references(patches,[root]), sounds = {};
          const decoders = new Map(), decoded = new Map();
          async function loadSample(id) {
            const {owner} = pcm[id];
            if (!decoded.has(owner)) decoded.set(owner, loadPcm(owner));
            sounds[id] = {...samples[id], ...await decoded.get(owner)};
          }
          async function loadPcm(id) {
            const {item, frames, flac} = pcm[id], sample = samples[id];
            let encoded;
            if (flac) encoded = await item.getData(new zip.Uint8ArrayWriter(), {checkSignature:true});
            if (audio && flac) {
              const buffer = await nativeFlac(audio, decoders, sample, frames, encoded);
              if (buffer) return {buffer};
            }
            const blob = flac ? await decodeFlac(encoded, sample, frames) :
              await item.getData(new zip.BlobWriter(), {checkSignature:true});
            return audio ? {buffer:await pcmBuffer(audio, sample, blob)} : {blob};
          }
          const ids = [...sampleIds], batch = audio ? 4 : 1;
          for (let i = 0; i < ids.length; i += batch) {
            const results = await Promise.allSettled(ids.slice(i, i + batch).map(loadSample));
            const failure = results.find(result => result.status === 'rejected');
            if (failure) throw failure.reason;
          }
          return {root, voices, sounds};
        }
      };
    } catch (e) {
      await reader.close();
      throw e;
    }
  }

  let database;
  function db() {
    if (!database) database = new Promise((resolve,reject) => {
      const request = indexedDB.open('amigo-instrument-banks',2);
      let blocked = false;
      request.onblocked = () => {
        blocked=true;
        reject(new Error('이전 인스트루먼트 탭을 닫은 뒤 다시 시도하세요'));
      };
      request.onupgradeneeded = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains('instruments')) db.createObjectStore('instruments');
        db.createObjectStore('samples');
        db.createObjectStore('profiles',{keyPath:'id'});
      };
      request.onsuccess = () => {
        const db = request.result;
        if (blocked) { db.close(); return; }
        db.onversionchange = () => { db.close(); database=null; };
        resolve(db);
      };
      request.onerror = () => reject(request.error);
    }).catch(error => { database = null; throw error; });
    return database;
  }
  async function storage(store, mode, action) {
    const tx = (await db()).transaction(store,mode);
    const request = action(tx.objectStore(store));
    return new Promise((resolve,reject) => {
      tx.oncomplete = () => resolve(request.result);
      tx.onabort = () => reject(tx.error ?? new Error('악기 저장소 작업이 취소됐습니다'));
    });
  }

  async function saveSelection(bundle, items, signal) {
    const database = await db();
    if (signal.aborted) throw new DOMException('가져오기 취소','AbortError');
    const group = items[0].profile.id;
    const tx = database.transaction(['instruments','profiles','samples'],'readwrite');
    return new Promise((resolve,reject) => {
      const abort = () => { try { tx.abort(); } catch { /* Already committed. */ } };
      const cleanup = () => signal.removeEventListener('abort',abort);
      tx.oncomplete = () => { cleanup(); resolve(); };
      tx.onabort = () => { cleanup(); reject(tx.error ?? new DOMException('가져오기 취소','AbortError')); };
      signal.addEventListener('abort',abort,{once:true});
      try {
        for (const [id,sample] of Object.entries(bundle.sounds))
          tx.objectStore('samples').add(sample,[group,Number(id)]);
        for (const {root,profile} of items) {
          const {voices,sampleIds} = references(bundle.voices,[root]);
          tx.objectStore('instruments').add({root,voices,group,sampleIds:[...sampleIds]},profile.bankId);
          tx.objectStore('profiles').add(profile);
        }
      } catch (error) { abort(); reject(error); }
    });
  }

  async function prepare(audio, id) {
    const bank = await storage('instruments','readonly', store => store.get(id));
    check(bank, '저장된 악기 샘플을 찾을 수 없습니다');
    if (bank.sampleIds) {
      const store = (await db()).transaction('samples').objectStore('samples');
      bank.sounds = {};
      await Promise.all(bank.sampleIds.map(id => new Promise((resolve,reject) => {
        const req = store.get([bank.group,id]);
        req.onsuccess = () => {
          if (!req.result) { reject(new Error('저장된 악기 샘플을 찾을 수 없습니다')); return; }
          bank.sounds[id]=req.result; resolve();
        };
        req.onerror = () => reject(req.error);
      })));
    }
    const decoders = new Map();
    for (const s of Object.values(bank.sounds)) {
      if (s.packedFlac) {
        const bytes = new Uint8Array(await s.blob.arrayBuffer());
        s.buffer = await nativeFlac(audio,decoders,s,s.frames,bytes);
        if (!s.buffer) s.buffer = await pcmBuffer(audio,s,await decodeFlac(bytes,s,s.frames));
      } else s.buffer = await pcmBuffer(audio,s,s.blob);
      delete s.blob;
    }
    return bank;
  }

  async function pcmBuffer(audio, sample, blob) {
    const pcm = new DataView(await blob.arrayBuffer());
    // Preserve authored frame indices even when the device cannot represent the source rate.
    const channels = sample.channels ?? 1, stride = sample.format === 'F32' ? 4 : 2;
    const buffer = audio.createBuffer(channels, pcm.byteLength / (stride * channels), audio.sampleRate);
    for (let c = 0; c < channels; c++) {
      const out = buffer.getChannelData(c);
      for (let i = 0; i < out.length; i++) {
        const at = (i * channels + c) * stride;
        const value = stride === 4 ? pcm.getFloat32(at, true) : pcm.getInt16(at, true) / 32768;
        check(Number.isFinite(value), '잘못된 샘플 값');
        out[i] = value;
      }
    }
    return buffer;
  }

  async function nativeFlac(audio, decoders, sample, frames, encoded) {
    // Decode at the source rate so loop points remain exact on 44.1 and 48 kHz devices.
    try {
      let decoder = audio;
      if (audio.sampleRate !== sample.rate) {
        if (!decoders.has(sample.rate)) decoders.set(sample.rate, new OfflineAudioContext(1, 1, sample.rate));
        decoder = decoders.get(sample.rate);
      }
      const buffer = await decoder.decodeAudioData(encoded.slice().buffer);
      if (buffer.length === frames && buffer.numberOfChannels === sample.channels && buffer.sampleRate === sample.rate)
        return buffer;
    } catch { /* Some WebViews need the bundled lossless decoder. */ }
    return null;
  }

  const stockCache = new WeakMap();
  const stockBuses = new WeakMap();
  function stockOutput(audio) {
    if (stockBuses.has(audio)) return stockBuses.get(audio);
    // A zero-lookahead peak guard for simultaneous touches. Pass single notes through linearly.
    const bus = audio.createGain(), guard = audio.createWaveShaper();
    bus.gain.value = .25;
    const curve = new Float32Array(4097);
    for (let i = 0; i < curve.length; i++) {
      const input = 4 * (2 * i / (curve.length - 1) - 1), level = Math.abs(input);
      const output = level <= .85 ? level : .85 + .13 * (1 - Math.exp(-((level - .85) / .13)));
      curve[i] = Math.sign(input) * output;
    }
    guard.curve = curve;
    bus.connect(guard).connect(audio.destination);
    stockBuses.set(audio, bus);
    return bus;
  }

  async function prepareStock(audio, kind) {
    check([...kinds.values()].includes(kind), '알 수 없는 기본 악기');
    // Cache decoded samples for the last two tones. Each open gets independent pedal and voice state.
    if (!stockCache.has(audio)) stockCache.set(audio, new Map());
    const cache = stockCache.get(audio);
    let samples = cache.get(kind);
    if (samples) cache.delete(kind);
    else samples = (async () => {
      const response = await fetch('sounds/' + kind + '.ami');
      check(response.ok, '내장 악기 파일을 열 수 없습니다');
      const archive = await read(await response.blob());
      try {
        check(archive.choices.length === 1 && archive.choices[0].kind === kind, '내장 악기 종류가 일치하지 않습니다');
        return await archive.extract(archive.choices[0].id, audio);
      } finally { await archive.close(); }
    })();
    cache.set(kind, samples);
    if (cache.size > 2) cache.delete(cache.keys().next().value);
    try { return {...await samples, stockTone:kind}; }
    catch (error) { if (cache.get(kind) === samples) cache.delete(kind); throw error; }
  }

  function play(audio,bank,key,velocity,done,sampleKey=key) {
    const root=bank.voices[bank.root];
    bank.performance??={held:new Set(),repeats:new Map(),active:new Set(),technique:0,dynamics:.8,expression:1,pedal:false};
    const state=bank.performance;
    if(root.switches?.[key]!=null){state.technique=root.switches[key];return {release(){done()}};}
    const previous=[...state.held].at(-1)?.key;
    const technique=state.technique<(root.techniques?.length??0)?state.technique:0;
    const group=technique+'-'+key, count=state.repeats.get(group)??0;
    state.repeats.set(group,count+1);
    const strength = bank.stockTone ? Math.fround(velocity) : velocity;
    const regions=root.regions?.length?root.regions.filter(r=>r.technique===technique &&
      sampleKey>=r.keys[0] && sampleKey<=r.keys[1] && strength>=r.strength[0] && strength<=r.strength[1] &&
      count%r.sequence[1]+1===r.sequence[0] && (r.trigger!=='First'||previous===undefined) &&
      (r.trigger!=='Legato'||(previous!==undefined && (r.interval==null||key-previous===r.interval)))) :
      [{target:root.keymap?.[sampleKey]??bank.root,gain:1}];
    const tails=regions.filter(r=>r.trigger==='Release'), playing=new Set();
    let released=false,finished=false;
    function complete(){
      if(!finished && !playing.size && (released || !tails.length)){
        // An ended one-shot still counts as a held key for legato until note-off.
        if(released){finished=true;state.active.delete(voice);state.held.delete(voice);done();}
      }
    }
    const classes = new Set();
    if (bank.stockTone === 'drums') {
      for (const r of regions) {
        const group = bank.voices[r.target].soundfont?.exclusive_class;
        if (group) classes.add(group);
      }
      for (const old of state.active)
        if ([...classes].some(group => old.classes.has(group))) old.release(true);
    }
    const voice={key,classes,pending:false,release(force){
      state.held.delete(voice);
      if(state.pedal && bank.stockTone !== 'drums' && !force && !released){voice.pending=true;return;}
      voice.pending=false;
      if(released&&!force)return;
      released=true;
      for(const v of playing)v.release(force);
      if(!force)for(const r of tails)start(r);
      complete();
    },update(){for(const v of playing)v.update();}};
    function start(r){
      const v=startVoice(audio,bank,key,velocity,r,state,()=>{playing.delete(v);complete();});
      playing.add(v);
    }
    state.active.add(voice);state.held.add(voice);
    for(const r of regions)if(r.trigger!=='Release')start(r);
    return voice;
  }
  function control(bank,cc,value){
    if(!bank)return;
    const s=bank.performance??={held:new Set(),repeats:new Map(),active:new Set(),technique:0,dynamics:.8,expression:1,pedal:false};
    if(cc===119)s.technique=Math.round(value*100);
    if(cc===64){s.pedal=value>=.5;if(!s.pedal)for(const v of [...s.active])if(v.pending)v.release(false);}
    if(cc===2)s.dynamics=value;
    if(cc===1)s.wheel=value;
    if(cc===74)s.brightness=value;
    if(cc==='pressure')s.pressure=value;
    if(cc===11)s.expression=value;
    for(const v of s.active)v.update();
  }
  function startVoice(audio, bank, key, velocity, region, state, done) {
    const root = bank.voices[bank.root];
    const authored=bank.voices[region.target];
    const p=region.trigger==='Release'?{...authored,mode:'OneShot',fade_on_release:false}:authored;
    const sound = bank.sounds[p.sample], rate = sound.buffer.sampleRate;
    const speed = sound.rate/rate * 2 ** (((root.note_map?.[key] ?? key)-p.root)/12);
    const [start,a,b,end] = p.points;
    const envelope = region.trigger!=='Release' && root.fade_on_release != null ? root : p;
    const fade = envelope.fade_on_release ?? (p.mode === 'Gate');
    const gain = audio.createGain(), now = audio.currentTime;
    // The selected stock SoundFont presets use the standard concave velocity-to-attenuation route.
    const peak = (bank.stockTone ? velocity * velocity : Math.sqrt(velocity)) * p.gain * (p.default_level ?? 1);
    const attack = Math.max(0,p.attack);
    const expression=audio.createGain();
    const tone=root.tone??p.tone??{};
    const delay=tone.delay??0, hold=tone.hold??0, decay=tone.decay??0, sustain=tone.sustain??1;
    const attackEnd=now+delay+attack, decayStart=attackEnd+hold;
    const filter=tone.cutoff_hz ? audio.createBiquadFilter() : null;
    if(filter) {
      filter.type='lowpass';
      // Web Audio specifies lowpass Q in dB.
      filter.Q.value=20*Math.log10(tone.q??.7071);
      filter.frequency.value=tone.cutoff_hz;
      filter.connect(gain);
    }
    const input=s=>({Wheel:state.wheel??0,Brightness:state.brightness??.5,Dynamics:state.dynamics,
      Expression:state.expression,Velocity:velocity,Pressure:state.pressure??0})[s];
    const vibrato=()=>input(tone.vibrato_source??'Wheel')*(tone.vibrato_cents??0);
    const cutoffOffset=()=>1200*(input(tone.brightness_source??'Brightness')*2-1)*(tone.brightness_octaves??1);
    const sweep=tone.sweep_seconds??0;
    const sweepAt=t=>sweep>0 ? 1200*(tone.sweep_octaves??0)*Math.max(0,1-(t-now)/sweep) : 0;
    function setFilter(t) {
      if(!filter)return;
      filter.detune.cancelScheduledValues(t);
      filter.detune.setValueAtTime(cutoffOffset()+sweepAt(t),t);
      if(t<now+sweep)filter.detune.linearRampToValueAtTime(cutoffOffset(),now+sweep);
    }
    setFilter(now);
    const osc=tone.vibrato_cents ? audio.createOscillator() : null;
    const depth=osc ? audio.createGain() : null;
    if(osc){osc.frequency.value=tone.vibrato_hz??5;depth.gain.value=vibrato();osc.connect(depth);osc.start(now);}
    gain.connect(expression).connect(bank.stockTone ? stockOutput(audio) : audio.destination);
    function weight(){
      const d=region.dynamic,v=state.dynamics;
      if(!d||v===d[1])return 1;
      if(v<=d[0]||v>=d[2])return 0;
      return v<d[1]?(v-d[0])/(d[1]-d[0]):(d[2]-v)/(d[2]-d[1]);
    }
    const amplitude=()=>region.gain*state.expression*weight();
    expression.gain.value=amplitude();
    gain.gain.setValueAtTime(0,now);
    gain.gain.setValueAtTime(attack ? 0 : peak,now+delay);
    if(attack)gain.gain.linearRampToValueAtTime(peak,attackEnd);
    gain.gain.setValueAtTime(peak,decayStart);
    if(decay)gain.gain.linearRampToValueAtTime(peak*sustain,decayStart+decay);
    else gain.gain.setValueAtTime(peak*sustain,decayStart);
    function envAt(t) {
      if(t<now+delay)return 0;
      if(t<attackEnd)return (t-now-delay)/attack;
      if(t<decayStart)return 1;
      return decay ? 1+(sustain-1)*Math.min(1,(t-decayStart)/decay) : sustain;
    }
    let src, released = false;
    function startAt(offset, loop) {
      const node = audio.createBufferSource();
      const overlap=loop?Math.min(p.crossfade??0,Math.floor((b-a)/2)):0;
      let buffer=sound.buffer;
      if(overlap){
        sound.loops??=new Map();
        const cacheKey=[a,b,overlap].join('/');
        if(!sound.loops.has(cacheKey)){
          const original=sound.buffer,copy=audio.createBuffer(original.numberOfChannels,b,rate);
          for(let c=0;c<original.numberOfChannels;c++){
            const input=original.getChannelData(c),out=copy.getChannelData(c);
            out.set(input.subarray(0,b));
            for(let n=0;n<overlap;n++)out[b-overlap+n]+=(input[a+n]-out[b-overlap+n])*n/overlap;
          }
          sound.loops.set(cacheKey,copy);
        }
        buffer=sound.loops.get(cacheKey);
      }
      node.buffer=buffer;
      node.playbackRate.value = speed;
      node.loop = loop;
      if (loop) { node.loopStart = (a+overlap)/rate; node.loopEnd = b/rate; }
      node.connect(filter??gain);
      if(depth)depth.connect(node.detune);
      node.onended = () => {
        node.disconnect();
        if(depth)depth.disconnect(node.detune);
        if (src === node) { if(osc){osc.stop();osc.disconnect();depth.disconnect();}filter?.disconnect();gain.disconnect(); expression.disconnect(); done(); }
      };
      src = node;
      if (loop) node.start(0,offset/rate);
      else node.start(0,offset/rate,(end-offset)/rate);
    }
    startAt(start,p.mode === 'Loop' && b > a);
    return {update(){setFilter(audio.currentTime);if(depth)depth.gain.setTargetAtTime(vibrato(),audio.currentTime,.005);expression.gain.setTargetAtTime(amplitude(),audio.currentTime,.005);},release(force) {
      if (force) { src.stop(); return; }
      if (released) return;
      released = true;
      if (p.mode === 'Loop' && (b < end || !fade)) {
        src.stop();
        if (b === end) return;
        startAt(b,false);
      }
      if (fade) {
        const t = audio.currentTime, duration = Math.max(0,envelope.release);
        gain.gain.cancelScheduledValues(t);
        gain.gain.setValueAtTime(peak*envAt(t),t);
        gain.gain.linearRampToValueAtTime(0,t+duration);
        src.stop(t+duration);
      } else if (p.mode === 'Gate') src.stop();
    }};
  }
  return {read, prepare, prepareStock, play, control, saveSelection,
    profiles:() => storage('profiles','readonly',s => s.getAll()),
    updateProfile:profile => storage('profiles','readwrite',s => s.put(profile))};
})();
