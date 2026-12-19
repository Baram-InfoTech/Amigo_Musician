'use strict';

// Keep the photographed surface and fit its tuning to the imported preset's initial articulation.
function fitImportedZones(zones, patch) {
  const regions=(patch.regions ?? []).filter(r=>r.technique===0);
  const attacks=regions.filter(r=>r.trigger==='Attack' || r.trigger==='First');
  const sounding=attacks.length ? attacks : regions;
  const keys=[];
  for (let k=0;k<128;k++) {
    if (patch.switches?.[k] != null) continue;
    if (sounding.length ? sounding.some(r=>k>=r.keys[0] && k<=r.keys[1]) :
        patch.family!=='Drums' || k===patch.root || patch.keymap?.[k]!=null) keys.push(k);
  }
  if (!keys.length) return;
  const nearest=(keys,key) => keys.reduce((best,k)=>Math.abs(k-key)<Math.abs(best-key)?k:best);
  const notes=zones.filter(z=>z.role==='note');
  if (patch.family==='Drums') {
    const used=new Set(notes.filter(z=>keys.includes(z.key)).map(z=>z.key));
    for (const z of notes) if (!keys.includes(z.key)) {
      const unused=keys.filter(k=>!used.has(k));
      z.key=nearest(unused.length ? unused : keys,z.key); used.add(z.key);
    }
    return;
  }
  const breath=zones.find(z=>z.role==='breath'), holes=zones.filter(z=>z.role==='hole').length;
  const positions = breath ? Array.from({length:holes+1},(_,i)=>breath.key-2*i) : notes.map(z=>z.key);
  // Minimize the distance to playable notes; prefer the original octave when scores tie.
  let shift=0, best=Infinity;
  for (let n=-120;n<=120;n+=12) {
    const cost=positions.reduce((sum,k)=>sum+Math.abs(k+n-nearest(keys,k+n)),0);
    if (cost<best || (cost===best && Math.abs(n)<Math.abs(shift))) { best=cost; shift=n; }
  }
  if (breath) {
    const tuning=positions.map(k=>nearest(keys,k+shift));
    breath.key=tuning[0];
    if (tuning.some((k,i)=>k!==breath.key-2*i)) breath.fingering=tuning.map(k=>k-breath.key);
  } else for (const z of notes) z.key=nearest(keys,z.key+shift);
}

function setupBankPicker({families, createProfile, added}) {
  const tr = window.amigoText;
  const get = id => document.getElementById(id);
  const dialog = get('bankDialog'), fileInput = get('bankFile'), search = get('bankSearch');
  const list = get('bankList'), create = get('bankCreate'), status = get('bankStatus'), more = get('bankMore');
  let session;

  function updateSelection() {
    create.textContent = session.selected.size ? tr("보관함에 추가") + " · " + session.selected.size : tr('보관함에 추가');
    create.disabled = session.busy || !session.selected.size;
  }
  function renderList() {
    const query = search.value.trim().toLocaleLowerCase();
    const matches = session.choices.filter(c => (c.name+' '+tr(families[c.kind])).toLocaleLowerCase().includes(query));
    const rows = document.createDocumentFragment();
    for (const c of matches.slice(0,session.limit)) {
      const row = document.createElement('label'), box = document.createElement('input');
      const name = document.createElement('span'), family = document.createElement('small');
      box.type='checkbox'; box.value=String(c.id); box.checked=session.selected.has(c.id);
      name.textContent=c.name; family.textContent=tr(families[c.kind]);
      row.append(box,name,family); rows.append(row);
    }
    list.replaceChildren(rows);
    get('bankEmpty').hidden = matches.length !== 0;
    more.hidden = matches.length <= session.limit;
    if (!more.hidden) more.textContent = `${tr("더 보기")} (${session.limit} / ${matches.length})`;
  }
  function busy(message) {
    session.busy=true;
    get('bankOptions').disabled=true;
    status.textContent=message;
    get('bankSpinner').hidden=false;
    updateSelection();
  }
  function ready(message) {
    session.busy=false;
    get('bankOptions').disabled=false;
    get('bankSpinner').hidden=true;
    status.textContent=message;
    updateSelection();
  }
  function dispose() {
    if (!session) return;
    session.controller.abort();
    session.worker?.terminate();
    session=null;
    fileInput.value='';
  }
  function openFile(file) {
    if (!file) return;
    dispose();
    const state = {controller:new AbortController(), selected:new Set(), choices:[], limit:60, busy:true};
    session=state;
    get('bankFilename').textContent=file.name;
    get('bankOptions').hidden=true;
    list.replaceChildren(); search.value='';
    if (!dialog.open) dialog.showModal();
    busy(tr('악기 목록을 읽는 중…'));
    function showError(message,fatal) {
      const hasChoices = !fatal && state.choices.length>0;
      ready(tr(hasChoices?'악기를 추가할 수 없습니다':'모음을 열 수 없습니다')+' · '+tr(message));
      if (!hasChoices) {
        state.worker?.terminate(); state.selected.clear();
        get('bankOptions').hidden=true; updateSelection();
      }
    }
    try {
      state.worker = new Worker('bank-reader.js');
      state.worker.onerror = e => { if (session===state) showError(e.message || tr('파일 읽기 오류'),true); };
      state.worker.onmessage = async ({data}) => {
        if (session!==state || !dialog.open) return;
        if (data.error) { showError(data.error,false); return; }
        if (data.choices) {
          state.choices=data.choices;
          if (data.choices.length===1) state.selected.add(data.choices[0].id);
          get('bankOptions').hidden=false;
          ready(tr("악기") + " · " + data.choices.length.toLocaleString()); renderList();
        } else if (data.bundle) {
          busy(tr('보관함에 저장하는 중…'));
          try {
            const now=Date.now();
            const entries=state.choices.filter(c=>state.selected.has(c.id)).map((c,i)=>({
              root:c.id, profile:createProfile(c,data.bundle.voices[c.id],file.name,now+i/(1+state.selected.size))
            }));
            await InstrumentBank.saveSelection(data.bundle,entries,state.controller.signal);
            const active=session===state && dialog.open;
            if (active) dialog.close();
            added(entries.map(e=>e.profile),active);
          } catch (error) { if (session===state && dialog.open) showError(error.message,false); }
        } else if (data.total) status.textContent=`${tr("연결 샘플 준비 중")} · ${data.done} / ${data.total}`;
      };
      state.worker.postMessage({file});
    } catch (error) { showError(error.message,true); }
  }
  get('importBank').onclick = () => { fileInput.value=''; fileInput.click(); };
  fileInput.onchange = () => openFile(fileInput.files[0]);
  get('bankCancel').onclick = () => dialog.close();
  dialog.addEventListener('close',() => { if (!dialog.open) dispose(); });
  search.oninput = () => { session.limit=60; renderList(); list.scrollTop=0; };
  list.onchange = e => {
    const id=Number(e.target.value);
    if (e.target.checked) session.selected.add(id); else session.selected.delete(id);
    updateSelection();
  };
  more.onclick = () => { session.limit+=60; renderList(); };
  create.onclick = () => {
    if (!session || create.disabled) return;
    busy(tr('선택한 악기의 샘플을 준비하는 중…'));
    session.worker.postMessage({roots:[...session.selected]});
  };
  return openFile;
}
