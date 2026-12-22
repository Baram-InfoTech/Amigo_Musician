'use strict';
const $ = (id) => document.getElementById(id),
    pad = $('pad'),
    ctx = pad.getContext('2d');
const padFontFamily = getComputedStyle(pad).fontFamily;
// 세로 창이나 터치 지원 여부로 모바일을 추측하지 않고 앱이 허용한 경우에만 회전한다.
const autoRotateSurface = window.Amigo?.autoRotateSurface?.() === true;
const basePad = $('padBase'),
    background = basePad.getContext('2d');
let backdrop = null;
document.fonts.addEventListener('loadingdone', () => {
    backdrop = null;
    draw();
});
const labels = { keys: '피아노', drums: '드럼 세트', strings: '베이스 기타', wind: '플루트', keypad: '키패드' };
const families = { keys: '건반악기', drums: '타악기', strings: '현악기', wind: '관악기' };
const notes = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
const pitch = (k) => notes[k % 12] + (Math.floor(k / 12) - 1),
    clip = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
const region = (shape, x, y, w, h, key, role = 'note') => ({ shape, x, y, w, h, key, role });
function keyboard(first, count, depth = 0.58, x = 0, y = 0, w = 1, h = 1) {
    const zones = [],
        black = [];
    let k = first;
    for (let i = 0; i < count && k <= 127; i++) {
        const next = k + ([4, 11].includes(k % 12) ? 1 : 2);
        zones.push({ ...region('rect', x + (i * w) / count, y, w / count, h, k), layer: 'white' });
        if (i < count - 1 && next - k === 2)
            black.push({
                ...region('rect', x + ((i + 0.69) * w) / count, y, (0.62 * w) / count, h * depth, k + 1),
                layer: 'black',
            });
        k = next;
    }
    return zones.concat(black);
}
// 키패드는 음표가 아닌 장치별 제어 번호를 보낸다. 도형을 옮겨도 번호는 유지한다.
function stockKeypad() {
    const zones = ['재생', '정지', '녹음', '저장', '이전 마디', '다음 마디', '반복', '메트로놈'].map(
        (label, i) => ({ ...region('rect', 0.03 + (i % 4) * 0.185, 0.12 + Math.floor(i / 4) * 0.405,
            0.167, 0.36, i + 1, i >= 6 ? 'toggle' : 'press'), labelKey: label }),
    );
    zones.push({ ...region('rect', 0.79, 0.12, 0.17, 0.765, 9, 'fader'), labelKey: '볼륨' });
    const tiles = zones.map((r) => '<rect x="' + r.x * 800 + '" y="' + r.y * 450 +
        '" width="' + r.w * 800 + '" height="' + r.h * 450 + '" rx="14" fill="' +
        (r.role === 'press' ? '#594466' : '#b66620') + '"/>').join('');
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="800" height="450"><rect width="800" height="450" fill="#191220"/>' + tiles + '</svg>';
    return { id: 'keypad', name: labels.keypad, kind: 'keypad', tone: 'keypad',
        img: 'data:image/svg+xml,' + encodeURIComponent(svg), zones };
}
const stockKeypadImage = stockKeypad().img;
const padValues = new Map();
function sendPad(r, v) {
    if (padValues.get(r.key) === v) return;
    padValues.set(r.key, v);
    if (connected) Amigo.send(['KEYPAD', r.key, r.role, v].join(' '));
}
function fader(r, x, y) {
    const value = r.w > r.h ? (x - r.x) / r.w : 1 - (y - r.y) / r.h;
    sendPad(r, Math.round(clip(value) * 1000) / 1000);
}
// 기본 키패드 문구만 번역하고 직접 붙인 이름은 그대로 둔다.
function padCaption(r) {
    return r.labelKey ? tr(r.labelKey) : r.label || '';
}
function drawKeypad(w, h) {
    if (current.kind !== 'keypad') return;
    ctx.save();
    for (const r of current.zones) {
        const x = r.x * w, y = r.y * h, width = r.w * w, height = r.h * h;
        const v = padValues.get(r.key) || 0;
        ctx.save();
        ctx.beginPath();
        if (r.shape === 'ellipse') ctx.ellipse(x + width/2, y + height/2, width/2, height/2, 0, 0, Math.PI*2);
        else ctx.roundRect(x, y, width, height, Math.min(width, height) * 0.1);
        ctx.fillStyle = v && r.role !== 'fader' ? '#854205' : '#3b2d48f5';
        ctx.fill();
        ctx.strokeStyle = v ? '#ffb451' : '#796388';
        ctx.lineWidth = 2 * devicePixelRatio;
        ctx.stroke();
        ctx.clip();
        if (r.role === 'fader') {
            ctx.fillStyle = '#b66620';
            if (r.w > r.h) ctx.fillRect(x, y, width * v, height);
            else ctx.fillRect(x, y + height * (1 - v), width, height * v);
        }
        const size = Math.max(9, Math.min(width * 0.17, height * 0.21, 21 * devicePixelRatio));
        ctx.font = 'bold ' + size + 'px ' + padFontFamily;
        ctx.textAlign = 'center';
        ctx.fillStyle = '#fff';
        ctx.fillText(padCaption(r) || tr('키 번호') + ' ' + r.key, x+width/2, y+height*0.47, width*0.88);
        ctx.font = size * 0.75 + 'px ' + padFontFamily;
        ctx.fillStyle = '#ffce90';
        const state = r.role === 'fader' ? Math.round(v * 100) + '%' : r.role === 'toggle' ? (v ? '●' : '○') : tr('누름 · 뗌');
        ctx.fillText('#' + r.key + ' · ' + state, x+width/2, y+height*0.47+size*1.3, width*0.85);
        ctx.restore();
    }
    ctx.restore();
}
function stock(kind) {
    if (kind === 'keypad') return stockKeypad();
    let zones;
    if (kind === 'keys')
        zones = keyboard(72, 7, 0.58, 0, 0.1, 1, 0.45).concat(keyboard(60, 7, 0.58, 0, 0.55, 1, 0.45));
    if (kind === 'drums')
        zones = [
            [0.2, 0.24, 0.24, 0.36, 42],
            [0.49, 0.19, 0.22, 0.33, 38],
            [0.77, 0.22, 0.22, 0.34, 45],
            [0.49, 0.72, 0.29, 0.4, 36],
        ].map(([x, y, w, h, k]) => region('ellipse', x - w / 2, y - h / 2, w, h, k));
    if (kind === 'strings')
        zones = [43, 38, 33, 28].flatMap((k, i) =>
            Array.from({ length: 8 }, (_, j) =>
                region('rect', j / 8, 0.23 + i * 0.135, 0.125, 0.12, k + 7 - j),
            ),
        );
    if (kind === 'wind')
        zones = [0.31, 0.397, 0.48, 0.565, 0.647, 0.726]
            .map((x, i) => region('ellipse', x - 0.035, 0.36, 0.07, 0.22, 72 - i, 'hole'))
            .concat(region('rect', 0.02, 0.67, 0.96, 0.27, 72, 'breath'));
    const top = kind === 'keys' ? 0.009 : 0.02,
        height = kind === 'keys' ? 0.082 : 0.14;
    zones.push(
        region('rect', 0.015, top, 0.14, height, 0, 'octave-down'),
        region('rect', 0.845, top, 0.14, height, 0, 'octave-up'),
    );
    return {
        id: kind,
        name: labels[kind],
        kind,
        tone: kind,
        img: 'photos/' + kind + '.png',
        zones,
        tiers: kind === 'keys' ? 2 : 1,
    };
}
let reconnecting = false;
let peerAddress = '', lastIssue = '', retryCount = 0;
let profiles = JSON.parse(localStorage.getItem('profiles') || '[]'),
    current,
    editing = false,
    trial = false,
    sel = -1,
    drag = null,
    img,
    connected = false,
    pending = '',
    connName = '',
    dirty = false;
let preparedBank,
    preparingBank = 0,
    toneFailed = false;
const pendingNotes = new Map(),
    localControls = new Map();
let octave = 0,
    octaveBounds = [0, 0];
let audio,
    voices = new Map(),
    touches = new Map(),
    flashes = [],
    windKey = null,
    noticeTimer;
function notice(s, duration = 2600) {
    $('message').textContent = tr(s);
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => ($('message').textContent = ''), duration);
}
const tr = window.amigoText;
const displayName = p => p.id === p.kind ? tr(p.name) : p.name;
function list() {
    const cards = $('cards');
    cards.replaceChildren();
    for (const p of [...Object.keys(labels).map(stock), ...profiles]) {
        const b = document.createElement('button'),
            im = new Image(),
            t = document.createElement('strong'),
            sub = document.createElement('small');
        im.src = p.img;
        im.alt = '';
        t.textContent = displayName(p);
        sub.textContent =
            p.id === p.kind
                ? tr('기본 악기')
                : p.bankId
                  ? [tr(families[p.kind]), p.bankFile].filter(Boolean).join(' · ')
                  : tr(labels[p.kind]);
        b.append(im, t, sub);
        b.onclick = () => open(p);
        cards.append(b);
    }
}
function toolbar() {
    const performing = !!current && (!editing || trial);
    document.body.classList.toggle('performing', performing);
    window.Amigo?.setPlaying(performing);
    $('tools').hidden = !editing || trial;
    $('edit').hidden = !performing;
    $('title').textContent = current ? displayName(current) : '';
    const keypad = current?.kind === 'keypad';
    for (const id of ['toneLabel', 'layerLabel', 'roleLabel', 'noteLabel', 'template']) $(id).hidden = keypad;
    $('padSettings').hidden = !keypad;
    $('soundlabel').textContent = keypad ? tr('뮤지션 → 설정 → 단축키·매크로에서 각 키를 연결하세요.') : connected
        ? tr('PC 트랙 출력') + ' · ' + connName
        : tr('단독 연주') + ' · ' + (current?.tone === 'ami' ? current.bankName : tr(labels[current?.tone || 'keys']));
    $('link').classList.toggle('connected', connected);
    $('peer').textContent = $('editorLink').textContent = connected ? '● ' + connName : reconnecting ? tr('재연결 중…') : tr('뮤지션에 연결');
}
const octaveAction = (role) => (role === 'octave-up' ? 1 : role === 'octave-down' ? -1 : 0);
let supportsSurface = false;
function syncSurface() {
    if (!connected || !supportsSurface) return;
    // 음색을 바꿔도 손가락이 누르는 배치는 그대로다. AMI와 직접 만든 터치면도 같은 기준을 쓴다.
    const kind = current?.kind ?? 'none';
    const frame = ['SURFACE', kind];
    if (kind === 'drums') {
        const pads = current.zones
            .filter((z) => z.role === 'note')
            .map((z) => clip(z.key + 12 * octave, 0, 127));
        frame.push(...[...new Set(pads)].sort((a, b) => a - b));
    }
    Amigo.send(frame.join(' '));
}
function resetOctave() {
    octave = 0;
    const keys = current.zones.flatMap((z) => {
        if (z.role === 'note') return [z.key];
        if (z.role !== 'breath') return [];
        return (
            z.fingering?.map((n) => z.key + n) ??
            Array.from(
                { length: 1 + current.zones.filter((h) => h.role === 'hole').length },
                (_, i) => z.key - 2 * i,
            )
        );
    });
    octaveBounds = keys.length
        ? [Math.ceil(-Math.min(...keys) / 12), Math.floor((127 - Math.max(...keys)) / 12)]
        : [0, 0];
    syncSurface();
}
function open(p, edit = false) {
    cancelTouches();
    localControls.clear();
    padValues.clear();
    current = JSON.parse(JSON.stringify(p));
    resetOctave();
    editing = edit;
    trial = false;
    sel = -1;
    dirty = edit;
    $('gallery').hidden = true;
    $('player').hidden = false;
    $('name').value = displayName(p);
    const tone = $('tone');
    tone.querySelector('option[value="ami"]')?.remove();
    if (p.bankId) tone.add(new Option(p.bankName, 'ami'));
    tone.value = p.tone;
    img = new Image();
    img.onload = resize;
    img.src = p.img;
    toolbar();
    resize();
    prepareTone();
}
function resize() {
    if (!current || !img?.naturalWidth) return;
    const surface = $('surface'),
        performing = !editing || trial;
    const maxW = surface.clientWidth,
        maxH = performing ? surface.clientHeight : innerHeight * 0.49;
    const sourceHeight = current.tiers === 2 ? (img.naturalHeight * 2) / 0.9 : img.naturalHeight;
    const turned = autoRotateSurface && performing && current.tiers !== 2 &&
        (maxW > maxH) !== (img.naturalWidth > sourceHeight);
    $('photoFrame').classList.toggle('turned', turned);
    const scale = Math.min(
        (turned ? maxH : maxW) / img.naturalWidth,
        (turned ? maxW : maxH) / sourceHeight,
    );
    const w = img.naturalWidth * scale,
        h = sourceHeight * scale;
    pad.style.width = w + 'px';
    pad.style.height = h + 'px';
    const W = Math.round(w * devicePixelRatio),
        H = Math.round(h * devicePixelRatio);
    if (W !== pad.width || H !== pad.height || basePad.width !== W || basePad.height !== H) {
        basePad.width = pad.width = W;
        basePad.height = pad.height = H;
        backdrop = null;
    }
    draw();
}
new ResizeObserver(resize).observe($('surface'));
function paintBackdrop(ctx, W, H) {
    ctx.clearRect(0, 0, W, H);
    if (current.img === stockKeypadImage) { ctx.fillStyle = '#191220'; ctx.fillRect(0, 0, W, H); }
    else if (current.tiers === 2) {
        ctx.fillStyle = '#181416';
        ctx.fillRect(0, 0, W, H);
        ctx.drawImage(img, 0, H * 0.1, W, H * 0.45);
        ctx.drawImage(img, 0, H * 0.55, W, H * 0.45);
    } else ctx.drawImage(img, 0, 0, W, H);
    for (const zone of current.zones) {
        const step = octaveAction(zone.role);
        if (!step) continue;
        const x = zone.x * W,
            y = zone.y * H,
            w = zone.w * W,
            h = zone.h * H;
        const enabled = octave + step >= octaveBounds[0] && octave + step <= octaveBounds[1];
        ctx.fillStyle = enabled ? '#291e34e8' : '#291e34b0';
        ctx.beginPath();
        ctx.roundRect(x,y,w,h, Math.min(w,h)*.15);
        ctx.fill();
        ctx.font = 'bold ' + Math.min(w * 0.48, h * 0.56) + 'px ' + padFontFamily;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillStyle = enabled ? '#ffb451' : '#b5aaa0';
        ctx.fillText(step > 0 ? '8▲' : '8▼', x + w / 2, y + h / 2);
        ctx.textBaseline = 'alphabetic';
    }
}
// 손가락마다 매 프레임 그라데이션을 다시 만들지 않는다.
const halo = document.createElement('canvas');
halo.width = halo.height = 256;
{
    const brush = halo.getContext('2d'),
        glow = brush.createRadialGradient(128, 128, 0, 128, 128, 128);
    glow.addColorStop(0, 'rgba(255,251,212,.9)');
    glow.addColorStop(0.5, 'rgba(255,189,72,.62)');
    glow.addColorStop(1, 'rgba(255,189,72,0)');
    brush.fillStyle = glow;
    brush.fillRect(0, 0, 256, 256);
}
let effectFrame = 0;
const flashDuration = 150;
function glowAt(t, alpha, w, h, radius) {
    const x = t.x * w,
        y = t.y * h,
        r = radius * (1.35 - 0.35 * alpha);
    ctx.globalAlpha = alpha;
    ctx.drawImage(halo, x - r, y - r, 2 * r, 2 * r);
    ctx.strokeStyle = '#ffca74';
    ctx.lineWidth = 1.4 * devicePixelRatio;
    for (const scale of [1.35, 1.95]) {
        ctx.globalAlpha *= 0.65;
        ctx.beginPath();
        ctx.arc(x, y, r * scale, 0, 2 * Math.PI);
        ctx.stroke();
    }
}
// 잔광이 사라지는 동안에는 터치 레이어만 다시 그린다. 음계 정렬과 DOM 갱신은 입력 처리에 맡긴다.
function animateTouches() {
    effectFrame = 0;
    if (current && img?.naturalWidth && (!editing || trial)) drawTouches();
}
// 포인터 이동 빈도와 화면 주사율은 다르다. 입력은 즉시 보내고 잔광과 페이더를 한 번에 그린다.
function scheduleTouches() {
    if (!effectFrame) effectFrame = requestAnimationFrame(animateTouches);
}
function drawTouches() {
    const now = performance.now(),
        w = pad.width,
        h = pad.height;
    const radius = Math.max(12 * devicePixelRatio, Math.min(w, h) * 0.055);
    ctx.clearRect(0, 0, w, h);
    drawKeypad(w, h);
    for (const t of touches.values()) glowAt(t, 1, w, h, radius);
    // 같은 배열에 살아 있는 잔광을 순서대로 모아 프레임마다 새 배열을 만들지 않는다.
    let count = 0;
    for (const flash of flashes) {
        if (flash.until <= now) continue;
        flashes[count++] = flash;
        glowAt(flash, clip((flash.until - now) / flashDuration), w, h, radius);
    }
    flashes.length = count;
    ctx.globalAlpha = 1;
    if (count) scheduleTouches();
}
function draw() {
    const keys = new Set();
    let heldOctave = false;
    for (const t of touches.values()) {
        if (t.sounded) keys.add(t.key);
        else if (octaveAction(current?.zones[t.i]?.role)) heldOctave = true;
    }
    if (windKey !== null) keys.add(windKey);
    const text =
        [...keys]
            .sort((a, b) => a - b)
            .map(pitch)
            .join(' · ') || (heldOctave ? tr('옥타브') + ' ' + (octave > 0 ? '+' : '') + octave : '');
    if ($('playedNotes').textContent !== text) $('playedNotes').textContent = text;
    if (!current || !img?.naturalWidth) return;
    const W = pad.width,
        H = pad.height;
    // 연주할 때 배경과 옥타브 버튼은 그대로 두고 투명한 터치면만 갱신한다.
    if (
        (editing && !trial) ||
        backdrop?.img !== img ||
        backdrop.octave !== octave ||
        backdrop.lo !== octaveBounds[0] ||
        backdrop.hi !== octaveBounds[1]
    ) {
        paintBackdrop(background, W, H);
        backdrop = { img, octave, lo: octaveBounds[0], hi: octaveBounds[1] };
    }
    if (!editing || trial) return drawTouches();
    ctx.clearRect(0, 0, W, H);
    drawKeypad(W, H);
    current.zones.forEach((r, i) => {
        const x = r.x * W,
            y = r.y * H,
            w = r.w * W,
            h = r.h * H;
        ctx.beginPath();
        if (r.shape === 'ellipse') ctx.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, Math.PI * 2);
        else ctx.rect(x, y, w, h);
        ctx.fillStyle = sel === i ? '#ffb4516b' : '#554d3917';
        ctx.fill();
        ctx.strokeStyle = sel === i ? '#ffb451' : '#ffffff78';
        ctx.lineWidth = devicePixelRatio;
        ctx.stroke();
        if (current.kind !== 'keypad' && w > 18 * devicePixelRatio && h > 13 * devicePixelRatio) {
            ctx.font =
                'bold ' +
                Math.max(11 * devicePixelRatio, Math.min(w * 0.24, h * 0.32, 19 * devicePixelRatio)) +
                'px ' +
                padFontFamily;
            ctx.textAlign = 'center';
            const label = octaveAction(r.role)
                ? tr('옥타브')
                : r.role === 'breath'
                  ? tr('호흡')
                  : r.role === 'pedal'
                    ? tr('페달')
                    : pitch(r.key);
            ctx.strokeStyle = '#172018';
            ctx.lineWidth = 3 * devicePixelRatio;
            ctx.strokeText(label, x + w / 2, y + h * 0.83, w * 0.95);
            ctx.fillStyle = '#fff';
            ctx.fillText(label, x + w / 2, y + h * 0.83, w * 0.95);
        }
    });
}
function hit(x, y) {
    for (let i = current.zones.length - 1; i >= 0; i--) {
        const r = current.zones[i];
        if (editing && !trial && $('layer').value !== 'all' && r.layer !== $('layer').value) continue;
        const a = (x - r.x) / r.w,
            b = (y - r.y) / r.h;
        if (
            a >= 0 &&
            a <= 1 &&
            b >= 0 &&
            b <= 1 &&
            (r.shape !== 'ellipse' || (a - 0.5) ** 2 + (b - 0.5) ** 2 <= 0.25)
        )
            return i;
    }
    return -1;
}
async function prepareTone() {
    const token = ++preparingBank,
        profile = current;
    preparedBank = null;
    toneFailed = false;
    if (!profile || connected || profile.kind === 'keypad') return;
    const loading = '악기 음색을 준비하고 있습니다';
    const hint = setTimeout(() => {
        if (token === preparingBank) notice(loading);
    }, 220);
    try {
        audio ??= new AudioContext();
        audio.resume().catch(() => {});
        const bank =
            profile.tone === 'ami'
                ? await InstrumentBank.prepare(audio, profile.bankId)
                : await InstrumentBank.prepareStock(audio, profile.tone);
        if (token !== preparingBank || current !== profile || connected) return;
        preparedBank = bank;
        for (const [cc, value] of localControls) applyLocalControl(cc, value);
        for (const [id, note] of pendingNotes) startLocal(id, note.key, note.velocity, note.sampleKey);
        pendingNotes.clear();
        if ($('message').textContent === tr(loading)) notice('');
    } catch (e) {
        if (token === preparingBank && current === profile) {
            pendingNotes.clear();
            toneFailed = true;
            notice(tr('악기 음원 준비 실패') + ' · ' + tr(e.message));
        }
    } finally {
        clearTimeout(hint);
    }
}
function startLocal(id, key, velocity, sampleKey) {
    voices.get(id)?.release(true);
    const voice = InstrumentBank.play(
        audio,
        preparedBank,
        key,
        velocity,
        () => {
            if (voices.get(id) === voice) voices.delete(id);
        },
        sampleKey,
    );
    voices.set(id, voice);
}
function noteOn(id, key, velocity, sampleKey = key) {
    if (connected) {
        Amigo.send('NOTE ' + (id >>> 0) + ' ' + key + ' ' + velocity.toFixed(8));
        return;
    }
    if (audio?.state === 'suspended') audio.resume().catch(() => {});
    if (!preparedBank) {
        if (toneFailed) prepareTone();
        pendingNotes.set(id, { key, velocity, sampleKey });
        return;
    }
    startLocal(id, key, velocity, sampleKey);
}
function noteOff(id, force = false) {
    if (connected) {
        Amigo.send('UP ' + (id >>> 0));
        return;
    }
    pendingNotes.delete(id);
    const voice = voices.get(id);
    voices.delete(id);
    voice?.release(force);
}
function wind() {
    // 호흡 면을 처음 누른 손가락이 소리를 내며, 동시에 막은 구멍의 수로 운지를 정한다.
    let breath,
        holes = 0;
    for (const t of touches.values()) {
        const role = current.zones[t.i]?.role;
        if (role === 'breath') breath ??= t;
        if (role === 'hole') holes++;
    }
    let key = null;
    if (breath) {
        const zone = current.zones[breath.i];
        key = clip(zone.key + 12 * octave + (zone.fingering?.[holes] ?? -2 * holes), 0, 127);
    }
    if (key === windKey) return;
    if (windKey !== null) noteOff(9000000);
    windKey = key;
    if (key !== null) noteOn(9000000, key, breath.vel);
}
function cancelTouches() {
    cancelEditHold();
    flashes.length = 0;
    cancelAnimationFrame(effectFrame);
    effectFrame = 0;
    for (const [id, t] of touches) {
        if (current?.zones[t.i]?.role === 'press') sendPad(current.zones[t.i], 0);
        if (t.sounded) noteOff(id, true);
        if (current?.zones[t.i]?.role === 'sustain') controller(64, 0);
    }
    touches.clear();
    if (windKey !== null) {
        noteOff(9000000, true);
        windKey = null;
    }
    pendingNotes.clear();
    for (const voice of preparedBank?.performance?.active ?? []) voice.release(true);
    voices.clear();
    drag = null;
    if (current) draw();
}
function release(id) {
    const t = touches.get(id);
    if (!t) return;
    if (current.zones[t.i]?.role === 'press') sendPad(current.zones[t.i], 0);
    if (t.sounded) noteOff(id);
    if (current.zones[t.i]?.role === 'sustain') controller(64, 0);
    flashes.push({ x: t.x, y: t.y, until: performance.now() + flashDuration });
    touches.delete(id);
    wind();
    draw();
}
function controller(cc, value) {
    value = clip(value);
    if (connected) {
        Amigo.send((cc === 'pressure' ? 'PRESSURE' : 'CTRL ' + cc) + ' ' + value.toFixed(8));
        return;
    }
    localControls.set(cc, value);
    applyLocalControl(cc, value);
}
function applyLocalControl(cc, value) {
    InstrumentBank.control(preparedBank, cc, value);
    if (current?.tone === 'wind' && (cc === 2 || cc === 11))
        InstrumentBank.control(
            preparedBank,
            11,
            (localControls.get(11) ?? 1) * (localControls.get(2) ?? 1),
        );
}
function zoneControl(zone, y) {
    const cc = { expression: 11, dynamics: 2, wheel: 1, brightness: 74, pressure: 'pressure' }[zone.role];
    if (cc !== undefined) controller(cc, clip(1 - (y - zone.y) / zone.h));
    if (zone.role === 'breath') controller(2, clip(1 - (y - zone.y) / zone.h));
}
function trigger(id, i, x, y, event, tap = false) {
    if (i < 0) return;
    const r = current.zones[i];
    const vel =
        event?.pointerType === 'mouse'
            ? 0.8
            : event?.pointerType === 'pen' || (event?.pressure > 0 && event.pressure !== 0.5)
              ? clip(event.pressure)
              : clip(1 - (y - r.y) / r.h);
    const t = { i, x, y, vel, sounded: r.role === 'note' };
    if (current.kind === 'keypad') {
        if (!tap) return;
        for (const held of touches.values()) if (held.i === i) return;
        touches.set(id, t);
        if (r.role === 'fader') fader(r, x, y);
        else sendPad(r, r.role === 'toggle' && padValues.get(r.key) ? 0 : 1);
        draw();
        return;
    }
    touches.set(id, t);
    zoneControl(r, y);
    const step = octaveAction(r.role);
    if (step && tap) {
        octave = clip(octave + step, octaveBounds[0], octaveBounds[1]);
        if (current.kind === 'drums') syncSurface();
    }
    if (r.role === 'sustain') controller(64, 1);
    if (r.role === 'technique') controller(119, Math.min(r.key, 100) / 100);
    if (t.sounded) {
        // 열린 하이햇(46)에서만 페달 상태를 확인한다.
        let key = r.key;
        if (key === 46)
            for (const held of touches.values()) {
                if (current.zones[held.i]?.role === 'pedal') {
                    key = 42;
                    break;
                }
            }
        t.key = clip(key + 12 * octave, 0, 127);
        noteOn(id, t.key, vel, current.tone === 'drums' ? key : t.key);
    }
    wind();
    draw();
}
function point(e) {
    const b = pad.getBoundingClientRect();
    const x = (e.clientX - b.left) / b.width,
        y = (e.clientY - b.top) / b.height;
    return $('photoFrame').classList.contains('turned') ? [y, 1 - x] : [x, y];
}
function select(i) {
    sel = i;
    const r = current.zones[i];
    if (r) {
        $('padNumber').value = r.key;
        $('padRole').value = r.role;
        $('padLabel').value = padCaption(r);
        $('note').value = r.key;
        $('role').value = r.role;
        $('width').value = r.w;
        $('height').value = r.h;
    }
    draw();
}
pad.onpointerdown = (e) => {
    e.preventDefault();
    pad.setPointerCapture(e.pointerId);
    if (!connected && audio?.state === 'suspended') audio.resume().catch(() => {});
    const [x, y] = point(e),
        i = hit(x, y);
    if (editing && !trial) {
        select(i);
        if (i >= 0) {
            const r = current.zones[i];
            drag = { id: e.pointerId, i, dx: x - r.x, dy: y - r.y };
        }
        return;
    }
    trigger(e.pointerId, i, x, y, e, true);
};
pad.onpointermove = (e) => {
    const [x, y] = point(e);
    if (drag?.id === e.pointerId) {
        const r = current.zones[drag.i];
        r.x = clip(x - drag.dx, 0, 1 - r.w);
        r.y = clip(y - drag.dy, 0, 1 - r.h);
        dirty = true;
        draw();
        return;
    }
    if (!pad.hasPointerCapture(e.pointerId) || (editing && !trial)) return;
    if (current.kind === 'keypad') {
        const t = touches.get(e.pointerId);
        if (t && current.zones[t.i].role === 'fader') {
            Object.assign(t, { x, y });
            fader(current.zones[t.i], x, y);
            scheduleTouches();
        }
        return;
    }
    const i = hit(x, y);
    if ((touches.get(e.pointerId)?.i ?? -1) !== i) {
        release(e.pointerId);
        trigger(e.pointerId, i, x, y, e);
    } else if (i >= 0) {
        Object.assign(touches.get(e.pointerId), { x, y });
        zoneControl(current.zones[i], y);
        drawTouches();
    }
};
pad.onpointerup =
    pad.onpointercancel =
    pad.onlostpointercapture =
        (e) => {
            if (drag?.id === e.pointerId) drag = null;
            release(e.pointerId);
        };
for (const id of ['padNumber', 'padRole', 'padLabel']) {
    $(id)[id === 'padNumber' ? 'onchange' : 'oninput'] = () => {
        const r = current.zones[sel];
        if (!r) return;
        const n = Number($('padNumber').value);
        if (!Number.isInteger(n) || n < 1 || n > 128 || current.zones.some((z) => z !== r && z.key === n)) {
            $('padNumber').value = r.key;
            notice('사용하지 않은 1~128번을 선택하세요.');
            return;
        }
        const role = $('padRole').value;
        // 이름 변경은 토글을 유지하고 번호나 동작이 바뀔 때만 이전 값을 버린다.
        if (r.key !== n || r.role !== role) {
            padValues.delete(r.key);
            padValues.delete(n);
        }
        r.key = n;
        r.role = role;
        if (id === 'padLabel') {
            delete r.labelKey;
            r.label = $('padLabel').value.trim();
        }
        dirty = true;
        draw();
    };
}
function add(r) {
    if (current.kind === 'keypad') {
        const used = new Set(current.zones.map((z) => z.key));
        r.key = 1;
        while (used.has(r.key)) r.key++;
        if (r.key > 128) return notice('한 키패드에는 128개까지 추가할 수 있습니다.');
        if (r.role === 'note') r.role = 'press';
    }
    current.zones.push(r);
    dirty = true;
    select(current.zones.length - 1);
}
$('rect').onclick = () => add(region('rect', 0.35, 0.35, 0.2, 0.22, 60));
$('ellipse').onclick = () => add(region('ellipse', 0.35, 0.35, 0.2, 0.22, 60));
$('copy').onclick = () => {
    const r = current.zones[sel];
    if (r) add({ ...r, x: clip(r.x + 0.04, 0, 1 - r.w), y: clip(r.y + 0.03, 0, 1 - r.h) });
};
$('remove').onclick = () => {
    if (sel >= 0) {
        if (current.kind === 'keypad') padValues.delete(current.zones[sel].key);
        current.zones.splice(sel, 1);
        dirty = true;
        select(-1);
    }
};
for (const [el, field] of [
    ['note', 'key'],
    ['width', 'w'],
    ['height', 'h'],
    ['role', 'role'],
])
    $(el).oninput = () => {
        const r = current.zones[sel];
        if (!r) return;
        r[field] =
            el === 'role'
                ? $(el).value
                : el === 'note'
                  ? clip(Number($(el).value), 0, 127)
                  : Number($(el).value);
        r.x = clip(r.x, 0, 1 - r.w);
        r.y = clip(r.y, 0, 1 - r.h);
        dirty = true;
        draw();
    };
$('template').onclick = () => $('grid').showModal();
$('place').onclick = () => {
    const k = Number($('firstkey').value);
    if (!Number.isInteger(k) || k < 0 || k > 127 || ![0, 2, 4, 5, 7, 9, 11].includes(k % 12)) {
        notice('첫 음은 흰건반을 선택하세요');
        return;
    }
    current.zones = current.zones
        .filter((r) => !r.layer)
        .concat(keyboard(k, clip(+$('count').value, 1, 28), +$('depth').value));
    dirty = true;
    $('grid').close();
    select(-1);
};
$('trial').onclick = () => {
    cancelTouches();
    trial = true;
    resetOctave();
    toolbar();
    resize();
};
$('tone').onchange = () => {
    cancelTouches();
    localControls.clear();
    current.tone = $('tone').value;
    dirty = true;
    prepareTone();
    toolbar();
};
$('name').oninput = () => (dirty = true);
const editButton = $('edit');
let hold = null;
function cancelEditHold() {
    if (hold) {
        clearTimeout(hold.timer);
        hold = null;
    }
    editButton.classList.remove('holding');
}
function finishHold() {
    if (!hold) return;
    cancelTouches();
    editing = true;
    trial = false;
    toolbar();
    resize();
}
function beginHold(id, x, y) {
    if (hold) return;
    hold = { id, x, y, timer: setTimeout(finishHold, 600) };
    editButton.classList.add('holding');
}
editButton.onpointerdown = (e) => {
    if (e.button !== 0 || hold) return;
    e.preventDefault();
    editButton.setPointerCapture(e.pointerId);
    beginHold(e.pointerId, e.clientX, e.clientY);
};
editButton.onpointermove = (e) => {
    if (hold?.id === e.pointerId && Math.hypot(e.clientX - hold.x, e.clientY - hold.y) > 12)
        cancelEditHold();
};
editButton.onpointerup =
    editButton.onpointercancel =
    editButton.onlostpointercapture =
        (e) => {
            if (hold?.id === e.pointerId) cancelEditHold();
        };
editButton.oncontextmenu = (e) => e.preventDefault();
editButton.onkeydown = (e) => {
    if (['Enter', ' '].includes(e.key)) {
        e.preventDefault();
        if (!e.repeat) beginHold(e.key, 0, 0);
    }
};
editButton.onkeyup = (e) => {
    if (hold?.id === e.key) cancelEditHold();
};
editButton.onblur = cancelEditHold;
$('done').onclick = () => {
    if (dirty) {
        notice('저장하거나 보관함으로 돌아가세요');
        return;
    }
    cancelTouches();
    editing = false;
    resetOctave();
    toolbar();
    resize();
};
$('save').onclick = async () => {
    const name = $('name').value.trim();
    if (!name) {
        notice('이름을 입력하세요');
        return;
    }
    cancelTouches();
    const profile = JSON.parse(JSON.stringify(current));
    profile.name = name;
    if (profile.id === profile.kind) profile.id = crypto.randomUUID();
    const editingProfile = current;
    try {
        if (profile.importedAt != null) await InstrumentBank.updateProfile(profile);
        else {
            const saved = JSON.parse(localStorage.getItem('profiles') || '[]').filter(
                (p) => p.id !== profile.id,
            );
            localStorage.setItem('profiles', JSON.stringify([...saved, profile]));
        }
        profiles = profiles.filter((p) => p.id !== profile.id).concat(profile);
        if (current !== editingProfile) {
            list();
            return;
        }
        current.id = profile.id;
        current.name = name;
        editing = trial = dirty = false;
        resetOctave();
        toolbar();
        resize();
        notice('악기 저장 완료');
        processIncoming();
    } catch {
        notice('악기를 저장할 수 없습니다. 저장 공간을 확인하세요.');
    }
};
function goBack() {
    const dialog = document.querySelector('dialog[open]');
    if (dialog) {
        dialog.close();
        return true;
    }
    if (!current) return false;
    if (dirty && !confirm(tr('저장하지 않은 변경을 닫을까요?'))) return true;
    cancelTouches();
    current = null;
    syncSurface();
    preparedBank = null;
    preparingBank++;
    editing = trial = dirty = false;
    toolbar();
    $('player').hidden = true;
    $('gallery').hidden = false;
    list();
    processIncoming();
    return true;
}
const exitHint = '뒤로 가기를 한 번 더 누르면 종료합니다.';
const exitWindowMs = 2000;
let exitDeadline = 0;
function resetExitPrompt() {
    exitDeadline = 0;
    if ($('message').textContent === tr(exitHint)) {
        clearTimeout(noticeTimer);
        $('message').textContent = '';
    }
}
function handleAndroidBack() {
    if (goBack()) {
        resetExitPrompt();
        return true;
    }
    const now = performance.now();
    if (now < exitDeadline) {
        resetExitPrompt();
        return false;
    }
    exitDeadline = now + exitWindowMs;
    notice(exitHint, exitWindowMs);
    return true;
}
document.addEventListener('click', resetExitPrompt, true);
$('back').onclick = goBack;
$('add').onclick = () => {
    if (window.Amigo) Amigo.photo();
    else $('browserPhoto').click();
};
const openBankFile = setupBankPicker({
    families,
    createProfile(choice, patch, filename, importedAt) {
        const profile = stock(choice.kind),
            id = crypto.randomUUID();
        fitImportedZones(profile.zones, patch);
        return {
            ...profile,
            id,
            name: choice.name,
            tone: 'ami',
            bankId: id,
            bankName: choice.name,
            bankFile: filename,
            importedAt,
        };
    },
    added(items, active) {
        profiles.push(...items);
        list();
        if (active && items.length === 1) open(items[0]);
        else if (active) notice(tr('보관함에 추가') + ' · ' + items.length);
    },
});
function photoPicked(path) {
    pending = path;
    $('create').showModal();
}

const incoming = [];
let importing = false;
function queueFiles(items) {
    incoming.push(...items);
    if (dirty && items.length) notice('현재 악기를 저장하거나 보관함으로 돌아가면 가져옵니다');
    processIncoming();
}
async function processIncoming() {
    if (importing || dirty || !incoming.length || document.querySelector('dialog[open]')) return;
    importing = true;
    try {
        const item = incoming.shift();
        let file = item;
        if (!(item instanceof File)) {
            const response = await fetch(item.url);
            if (!response.ok) throw Error(tr('파일 읽기 오류') + ' · ' + item.name);
            file = new File([await response.blob()], item.name, { type: item.type || '' });
        }
        if (dirty || document.querySelector('dialog[open]')) {
            incoming.unshift(file);
            return;
        }
        if (/\.ami$/i.test(file.name) || file.type === 'audio/x-amigo-musician-instruments') {
            cancelTouches();
            openBankFile(file);
        } else if (
            file.type.startsWith('image/') ||
            /\.(png|apng|jpe?g|jpe|jfif|gif|webp|bmp|avif|svg|ico)$/i.test(file.name)
        ) {
            const data = await new Promise((resolve, reject) => {
                const reader = new FileReader();
                reader.onload = () => resolve(reader.result);
                reader.onerror = () => reject(Error(tr('사진 읽기 실패') + ' · ' + file.name));
                const ext = file.name.split('.').pop().toLowerCase();
                const mime =
                    { jpg: 'jpeg', jpe: 'jpeg', jfif: 'jpeg', svg: 'svg+xml', ico: 'vnd.microsoft.icon' }[
                        ext
                    ] || ext;
                reader.readAsDataURL(
                    file.type.startsWith('image/') ? file : file.slice(0, file.size, 'image/' + mime),
                );
            });
            const image = new Image();
            image.src = data;
            await image.decode();
            if (dirty || document.querySelector('dialog[open]')) {
                incoming.unshift(file);
                return;
            }
            cancelTouches();
            photoPicked(data);
        } else {
            throw Error(tr('지원하지 않는 파일입니다') + ' · ' + file.name);
        }
    } catch (error) {
        notice(error.message);
    } finally {
        importing = false;
        if (incoming.length) queueMicrotask(processIncoming);
    }
}
document.addEventListener('close', () => queueMicrotask(processIncoming), true);
window.addEventListener('dragover', (event) => {
    if (event.dataTransfer?.types.includes('Files')) {
        event.preventDefault();
        event.dataTransfer.dropEffect = 'copy';
    }
});
window.addEventListener('drop', (event) => {
    if (event.dataTransfer?.types.includes('Files')) {
        event.preventDefault();
        queueFiles([...event.dataTransfer.files]);
    }
});
window.queueInstrumentFile = (token, name, type) => {
    if (/^[a-f0-9]{32}$/.test(token)) queueFiles([{ url: '/imports/' + token, name, type }]);
};
function readLaunchFragment() {
    if (!location.hash) return;
    const files = [];
    for (const [token, name] of new URLSearchParams(location.hash.slice(1))) {
        if (/^[a-f0-9]{32}$/.test(token)) files.push({ url: '/imports/' + token, name });
    }
    if (files.length) {
        history.replaceState(null, '', location.pathname + location.search);
        queueFiles(files);
    }
}
window.addEventListener('hashchange', readLaunchFragment);
readLaunchFragment();
$('browserPhoto').onchange = (e) => {
    queueFiles([...e.target.files]);
    e.target.value = '';
};
$('make').onclick = () => {
    const kind = $('kind').value;
    $('create').close();
    open(
        {
            id: crypto.randomUUID(),
            name: $('newname').value || tr('나의 악기'),
            kind,
            tone: kind,
            img: pending,
            zones: [],
        },
        true,
    );
};
let requesting = false;
// 네이티브 오류는 단계와 원인이 구분된 고정 문구다. 장치 이름과 코드는 변환하지 않는다.
const issueText = message => message.split(' · ').map(tr).join(' · ');
function pairingView(message = '') {
    $('linkPeer').hidden = !peerAddress;
    $('linkPeer').textContent = 'PC · ' + peerAddress;
    $('linkIssue').hidden = !lastIssue;
    $('linkIssue').textContent = tr('마지막 연결 문제') + ' · ' + issueText(lastIssue);
    $('nearby').hidden = connected || requesting || reconnecting;
    $('manual').hidden = connected || requesting || reconnecting;
    $('unpair').hidden = !connected && !reconnecting;
    $('approvalStatus').hidden = !connected && !requesting && !reconnecting;
    $('approvalStatus').textContent = connected
        ? tr('연결됨') + ' · ' + connName
        : reconnecting
          ? tr('재연결 중') + (retryCount ? ' · ' + tr('다시 시도') + ' ' + retryCount : '') + ' · ' + tr('연결 해제로 취소할 수 있습니다.')
          : tr(message);
    $('closePair').textContent = requesting ? tr('요청 취소') : tr('닫기');
}
function studiosFound(studios, error) {
    if (!$('pair').open) return;
    $('discoveryStatus').textContent =
        tr(error) ||
        (studios.length
            ? tr('연결할 PC를 선택하세요.')
            : tr('검색 중… PC 입력 장치에서 ‘연결 열기’를 눌러 주세요.'));
    const list = $('studios');
    list.replaceChildren();
    for (const studio of studios) {
        const button = document.createElement('button'),
            detail = document.createElement('small');
        button.type = 'button';
        button.textContent = studio.name + ' · ' + tr('연결 요청');
        detail.textContent = studio.address;
        button.append(detail);
        button.onclick = () => {
            if (requesting || connected) return;
            requesting = true;
            peerAddress = studio.address;
            $('linkAlert').hidden = true;
            pairingView('연결 요청 중…');
            Amigo.requestStudio(studio.address);
        };
        list.append(button);
    }
}
function resumeDiscovery() {
    if (!$('pair').open || connected || requesting || reconnecting) return;
    studiosFound([], window.Amigo ? '' : '자동 검색은 Android 앱에서 사용할 수 있습니다.');
    window.Amigo?.discover(true);
}
function waitForApproval(code) {
    if (requesting && $('pair').open) pairingView(tr('폰에 표시된 번호와 일치하면 승인하세요.') + ' · ' + code + ' · ' + tr('PC 승인'));
}
function linkRetry(reason = '뮤지션과 연결이 끊겼습니다.', attempt = 0) {
    lastIssue = reason;
    retryCount = attempt;
    clearLive('재연결 중…');
    if (!reconnecting) {
        cancelTouches();
        connected = false;
        requesting = false;
        reconnecting = true;
        localControls.clear();
        prepareTone();
        toolbar();
    }
    $('linkAlert').hidden = false;
    $('linkAlert').textContent = tr('재연결 중') + ' · ' + issueText(reason);
    pairingView();
}
function linkState(on, text, failed = !on) {
    supportsSurface = on && text.startsWith('+surface ');
    if (supportsSurface) text = text.slice('+surface '.length);
    const live = supportsSurface && text.startsWith('+live ');
    if (live) text = text.slice('+live '.length);
    $('liveOpen').hidden = !live;
    clearLive(live ? '연결 대기 중' : '연결 끊김');
    if ($('livePad').open) {
        if (live) Amigo.send('LIVE ON');
        else $('livePad').close();
    }
    reconnecting = false;
    if (failed) lastIssue = text;
    $('linkAlert').hidden = !failed;
    $('linkAlert').textContent = tr('연결 끊김') + ' · ' + issueText(text);
    const changed = connected !== on;
    cancelTouches();
    padValues.clear();
    connected = on;
    syncSurface();
    connName = text;
    requesting = false;
    if (changed) {
        localControls.clear();
        prepareTone();
    }
    toolbar();
    pairingView();
    if (!failed) notice(on ? tr('PC 접속') + ' · ' + text : text);
    if (on && $('pair').open) $('pair').close();
    else if (!on && $('pair').open) {
        resumeDiscovery();
    }
}
$('editorLink').onclick = () => $('link').click();
$('link').onclick = () => {
    $('linkAlert').hidden = true;
    pairingView();
    $('pair').showModal();
    resumeDiscovery();
};
$('linkAlert').onclick = () => $('link').click();
$('pair').addEventListener('close', () => {
    window.Amigo?.discover(false);
    if (requesting) {
        requesting = false;
        window.Amigo?.disconnect();
    }
});
$('connect').onclick = () => {
    if (!window.Amigo) {
        notice('APK에서 PC 연결을 사용하세요');
        return;
    }
    const address = $('address').value.trim(),
        pin = $('pin').value.trim();
    if (!/^.+:\d+$/.test(address) || !/^\d{6}$/.test(pin)) {
        notice('주소와 여섯 자리 코드를 확인하세요');
        return;
    }
    localStorage.setItem('address', address);
    peerAddress = address;
    requesting = true;
    pairingView('연결 중…');
    Amigo.connect(address, pin);
};
$('unpair').onclick = () => {
    window.Amigo?.disconnect();
    $('pair').close();
};
$('address').value = localStorage.getItem('address') || '';
// Android WebView의 prefers-color-scheme은 호스트 앱 테마에 고정될 수 있어 시스템 값을 직접 받는다.
const systemTone = matchMedia('(prefers-color-scheme: dark)');
const toneKey = 'amigo.instrument.theme';
function applyTone() {
    const choice = localStorage.getItem(toneKey) || 'system';
    const dark = typeof window.Amigo?.systemDark === 'function' ? Amigo.systemDark() : systemTone.matches;
    document.documentElement.dataset.tone = choice === 'system' ? (dark ? 'dark' : 'light') : choice;
    window.Amigo?.setDark?.(document.documentElement.dataset.tone === 'dark');
    for (const button of document.querySelectorAll('button[data-theme]'))
        button.setAttribute('aria-pressed', button.dataset.theme === choice);
}
for (const button of document.querySelectorAll('button[data-theme]')) {
    button.onclick = () => {
        localStorage.setItem(toneKey, button.dataset.theme);
        applyTone();
    };
}
systemTone.addEventListener('change', applyTone);
window.addEventListener('storage', e => { if (e.key === toneKey) applyTone(); });
applyTone();
window.addEventListener('resize', resize);
window.addEventListener('blur', cancelTouches);
window.addEventListener('amigo-language', () => {
    document.title = tr('아미고 인스트루먼트');
    list();
    toolbar();
    if (current) draw();
    if (!$('linkAlert').hidden) $('linkAlert').textContent =
        tr(reconnecting ? '재연결 중' : '연결 끊김') + ' · ' + issueText(lastIssue);
});
document.title = tr('아미고 인스트루먼트');
list();

InstrumentBank.profiles()
    .then((saved) => {
        const known = new Set(profiles.map((p) => p.id));
        profiles.push(
            ...saved.filter((p) => !known.has(p.id)).sort((a, b) => a.importedAt - b.importedAt),
        );
        list();
    })
    .catch(() => notice('저장된 AMI 악기 목록을 읽을 수 없습니다'));

$('aboutButton').onclick = () => {
    if (typeof window.Amigo?.showAbout === 'function') {
        window.Amigo.showAbout(document.documentElement.lang);
        return;
    }
    const modal = $('aboutWindow');
    const frame = modal.querySelector('iframe');
    frame.src = 'about/index.html?app=instrument&tone=' + document.documentElement.dataset.tone + '&lang=' + document.documentElement.lang;
    modal.showModal();
};

// 연결된 폰은 방송된 배치를 그대로 사용한다. 재연결·장면 변경 시 이전 입력은 폐기한다.
let liveBoard = null, liveExpiry;
// 배치가 바뀔 때만 컨트롤을 다시 찾는다. 상태 프레임마다 전체 패드 DOM을 순회하지 않는다.
const livePads = new Map(), liveFaders = new Map();
const livePanel = $('livePad');
function clearLive(reason) {
    clearTimeout(liveExpiry);
    liveBoard = null;
    livePads.clear();
    liveFaders.clear();
    $('liveGrid').replaceChildren();
    $('liveClock').textContent = '';
    $('livePhase').value = 0;
    $('liveStatus').textContent = tr(reason);
}
function liveLayout({revision, tracks, scenes, cells, all}) {
    const grid = $('liveGrid');
    grid.replaceChildren();
    livePads.clear();
    liveFaders.clear();
    const byTrack = new Map();
    const add = (node, row, column) => {
        node.style.gridRow = row;
        node.style.gridColumn = column;
        grid.append(node);
    };
    const pad = (label, scene, track, cls) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = cls;
        b.textContent = label;
        b.onclick = () => {
            if (!connected || !livePanel.open || liveBoard?.revision !== revision) return;
            if ($('liveHaptic').checked) window.Amigo.tapFeedback?.();
            Amigo.send(['LIVE', revision, scene, track].join(' '));
        };
        return b;
    };
    grid.style.gridTemplateColumns = 'repeat(' + (tracks.length+1) + ',minmax(90px,1fr))';
    if (all) add(pad('■ ' + tr('전체 정지'), '-', '-', 'liveAll'),1,1);
    tracks.forEach(([t,name],i) => {
        byTrack.set(t,i+2);
        const b = pad('■ ' + name, '-', t, 'liveTrack');
        b.setAttribute('aria-label', tr('정지') + ' ' + name);
        const fader = document.createElement('input');
        fader.type = 'range';
        fader.dataset.volume = t;
        liveFaders.set(t, fader);
        fader.setAttribute('aria-label', tr('음량') + ' ' + name);
        fader.oninput = () => {
            if (!connected || !livePanel.open || liveBoard?.revision !== revision) return;
            Amigo.send(['LIVE', revision, 'GAIN', t, fader.value].join(' '));
            fader.touched = performance.now();
        };
        const head = document.createElement('div');
        head.className = 'liveTrack';
        head.append(b, fader);
        add(head,1,i+2);
    });
    scenes.forEach((name,s) => {
        const b = all ? pad('▶ ' + name, s, '-', 'liveScene') : document.createElement('strong');
        if (!all) { b.className = 'liveScene'; b.textContent = name; }
        add(b,s+2,1);
    });
    for (const [s,t,name] of cells) {
        if (!byTrack.has(t) || !Number.isInteger(s) || s<0 || s>=scenes.length) continue;
        const b = pad(name,s,t,'');
        b.style.setProperty('--hue', (t * 137 + 31)%360);
        b.dataset.pad = s + '/' + t;
        livePads.set(b.dataset.pad,b);
        add(b,s+2,byTrack.get(t));
    }
}
function liveFrame(message) {
    if (!connected || !livePanel.open) return;
    let data;
    try {
        data = JSON.parse(message);
        if (data === null) return clearLive('뮤지션의 라이브 모드에서 패드 제어를 허용하세요.');
        if (!data || !Array.isArray(data.tracks) || !Array.isArray(data.scenes) || !Array.isArray(data.cells)
            || !Number.isInteger(data.revision) || !Number.isFinite(data.beat) || !Number.isFinite(data.bpm)
            || data.tracks.length > 512 || data.scenes.length > 512 || data.cells.length > 4096)
            return clearLive('패드 배치가 너무 큽니다.');
        if (liveBoard?.revision !== data.revision || liveBoard?.all !== data.all
            || (!data.all && liveBoard?.tracks[0]?.[0] !== data.tracks[0]?.[0])) liveLayout(data);
        liveBoard = data;
        $('liveStatus').textContent = '';
        const now = performance.now();
        for (const [t,,level] of data.tracks) {
            const fader = liveFaders.get(t);
            // 수신한 값이 그대로이거나 직접 조절 중이면 브라우저의 입력 상태를 건드리지 않는다.
            if (fader && fader.valueAsNumber !== level && !fader.matches(':active')
                && (fader.touched == null || now - fader.touched > 250))
                fader.value = level;
        }
        for (const [s,t,,state] of data.cells) {
            const button = livePads.get(s + '/' + t);
            if (button && button.dataset.state !== String(state)){
                button.dataset.state = state;
                button.setAttribute('aria-pressed', state===2 || state===3 ? 'true':'false');
            }
        }
        $('liveClock').textContent = data.bpm.toFixed(1) + ' BPM · ♩ ' + data.beat.toFixed(2);
        $('livePhase').value = data.beat%1;
        clearTimeout(liveExpiry);
        liveExpiry = setTimeout(() => clearLive('연결 대기 중'), 1500);
    } catch {
        clearLive('연결 대기 중');
    }
}
$('liveOpen').onclick = () => {
    if (!connected) return;
    clearLive('연결 대기 중');
    $('feedbackLabel').hidden = !window.Amigo?.tapFeedback;
    livePanel.showModal();
    Amigo.send('LIVE ON');
};
$('liveClose').onclick = () => livePanel.close();
livePanel.addEventListener('close', () => {
    if (connected) Amigo.send('LIVE OFF');
    clearLive('');
    processIncoming();
});
