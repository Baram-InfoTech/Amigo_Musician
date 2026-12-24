// 현재 시간에서 장면을 계산하므로 탐색 막대를 앞뒤로 움직여도 노트와 입력 상태가 일치한다.
(() => {
    if (document.body.dataset.page !== "tutorial") return;
    const { tr, link, icon, start, sample } = Guide;
    const seconds = [6, 6, 6, 8, 10, 6, 7, 12];
    const total = seconds.reduce((a, b) => a + b, 0);
    function stepFromLink() {
        const step = Number(/^#lesson-([1-9]\d*)$/.exec(location.hash)?.[1]);
        return step <= seconds.length ? step : 0;
    }
    const requestedStep = stepFromLink();
    let clock = requestedStep ? startOf(requestedStep - 1) : 0,
        playing = false,
        speed = 1,
        frame = 0,
        last = 0,
        visibleStep = -1;
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    let guided = reduced.matches;
    function lessons(tr = Guide.tr) {
        return [
            [
                tr('연습곡 열기', 'Open the practice song'),
                tr(
                    '위의 내장형 First Light를 받으세요. 파일 → 곡 열기 / 가져오기…에서 first-light.amm을 고르면 Melody 채널과 Bell keys 악기가 준비됩니다.',
                    'Download the standalone First Light above. Choose File → Open song / Import and select first-light.amm. The project contains a Melody channel and a Bell keys instrument.',
                ),
            ],
            [
                tr('세 음 미리 듣기', 'Audition three notes'),
                tr(
                    '악기 모드에서 Bell keys를 선택하고 Q=C4를 확인합니다. Q, E, T를 차례로 눌렀다 떼세요. 파형의 재생 커서와 건반에서 C4, E4, G4를 확인합니다.',
                    'Select Bell keys in Instrument mode with Q set to C4. Press and release Q, E and T in turn. Watch the playhead on the waveform and the C4, E4 and G4 keys.',
                ),
            ],
            [
                tr('연주 채널 추가', 'Add a recording channel'),
                tr(
                    '연주 모드의 채널 목록에서 + 채널을 누르세요. 새 채널을 선택하고 악기 칸에서 Bell keys를 확인합니다. 두 채널이 같은 음색을 쓰며 새 채널의 음표는 비어 있습니다.',
                    'In Perform mode, choose + Channel in the channel list. Select the new channel and check Bell keys in its instrument field. Both channels use the same sound. The new channel starts with no notes.',
                ),
            ],
            [
                tr('첫 음부터 녹음', 'Record from the first key'),
                tr(
                    '새 채널과 시작 박 0을 선택하고 녹음 스냅을 켭니다. ● 녹음을 누르면 첫 음 대기입니다. Q, E, T를 한 박 간격으로 치고 ■ 정지를 누르세요. 세 블록이 남습니다.',
                    'Select the new channel and start beat 0. Enable recording snap and click Record. The transport waits for your first note. Play Q, E and T one beat apart, then press Stop. Three blocks remain.',
                ),
            ],
            [
                tr('블록 이동과 길이 편집', 'Move and resize a note'),
                tr(
                    '기록 모드의 가로 보기에서 G4 몸통을 오른쪽으로 반 박 끌어 시작 박을 2.5로 맞춥니다. 오른쪽 끝을 끌어 길이를 한 박으로 늘리세요. Ctrl+Z, Ctrl+Y를 차례로 눌러 길이 편집을 되돌리고 복원해 보세요.',
                    'In horizontal Edit view, drag the body of G4 half a beat right to start at 2.5. Drag its right edge until it lasts one beat. Press Ctrl+Z and then Ctrl+Y to undo and redo the length change.',
                ),
            ],
            [
                tr('내 연주 저장', 'Save your take'),
                tr(
                    '파일 → 다른 이름으로 저장…에서 my-first-take.amm을 입력하고 저장합니다. 이 예제의 악기는 내장되어 있습니다. 작업 기록을 저장할 때까지 곡을 열어 두세요.',
                    'Choose File → Save as, enter my-first-take.amm and save. This example embeds its instrument. Keep the song open until you save its history.',
                ),
            ],
            [
                tr('편집 가지 보관', 'Keep your edit history'),
                tr(
                    '같은 프로젝트를 연 채로 파일 → 악보 편집 기록 저장…을 선택하세요. 방금 만든 곡 옆에 my-first-take.amr로 저장합니다. AMM은 곡, AMR은 시점 사이를 오가는 기록입니다.',
                    'Keep the project open and choose File → Save score history. Save my-first-take.amr next to the AMM. The AMM holds the song. The AMR lets you return to earlier edits.',
                ),
            ],
            [
                tr('첫 네 박을 WAV로', 'Export four beats to WAV'),
                tr(
                    '파일 → 오디오 내보내기…를 선택하세요. WAV와 스테레오, 선택 구간을 고른 뒤 시작에 0, 끝에 4를 입력합니다. 전체 믹스를 선택하고 내보내기…로 my-first-take.wav를 저장하세요.',
                    'Choose File → Export audio. Choose WAV, stereo and Selected range. Enter 0 for start and 4 for end. Choose Full mix, click Export and save my-first-take.wav.',
                ),
            ],
        ];
    }
    function checkpoints(tr = Guide.tr) {
        return [
            tr(
                'Melody에 여덟 음이 보이면 준비 완료입니다. 악기를 찾는 창이 뜨면 위의 내장형 파일로 다시 엽니다.',
                'Look for eight notes in Melody. If asked for an instrument bank, open the standalone download above.',
            ),
            tr(
                '건반이 움직이지 않으면 글자 입력칸 밖을 클릭하세요. 소리가 없으면 출력 장치와 메인 볼륨을 확인합니다.',
                'Click outside any text field if the keys stay still. Check the output device and main volume if keys move silently.',
            ),
            tr(
                '01 Melody와 빈 02 채널이 있어야 합니다. 녹음 전에 02를 선택하세요.',
                'You should see 01 Melody and an empty channel 02. Select 02 before recording.',
            ),
            tr(
                '메트로놈에 맞춰 각 음을 반 박씩 눌러 보세요. 시작 박은 0, 1, 2입니다. 박이 어긋나면 기록 모드에서 고칠 수 있습니다.',
                'Hold each key for half a beat with the metronome. The starts are 0, 1 and 2. Correct any timing errors in Edit.',
            ),
            tr(
                'G4가 3.5박에서 끝나야 합니다. 반 박으로 끌기 어렵다면 시작과 길이를 숫자로 입력하세요.',
                'G4 should end at 3.5. If dragging is difficult, enter the start and duration numerically.',
            ),
            tr(
                '원래 연습 파일이 그대로 남았는지 확인하세요. 기록을 남기려면 다음 단계까지 창을 닫지 마세요.',
                'Check that the practice file still exists. Keep the window open for the next step.',
            ),
            tr(
                '두 파일의 확장자 앞 이름은 같아야 합니다. 나중에 AMM을 다시 열고 기록 모드에서 이전 시점을 확인해 보세요.',
                'The base names must match. Later, reopen the AMM and check earlier points in Edit history.',
            ),
            tr(
                '시스템 오디오 앱에서 WAV의 두 파트를 들어 보세요. 하나가 빠졌다면 솔로·음소거를 풀고 다시 출력하세요.',
                'Listen for both parts in your system audio player. If one is missing, clear solo and mute and export again.',
            ),
        ];
    }
    // 한 단계의 끝 시각은 다음 단계의 0초다. 마지막 장면은 탐색 막대의 최댓값에서도 유지한다.
    function at(t) {
        let offset = 0;
        for (let i = 0; i < seconds.length - 1; i++) {
            if (t < offset + seconds[i]) return [i, t - offset];
            offset += seconds[i];
        }
        return [seconds.length - 1, t - offset];
    }
    function startOf(i) {
        return seconds.slice(0, i).reduce((a, b) => a + b, 0);
    }
    const notes = ['C4', 'E4', 'G4'],
        keys = ['Q', 'E', 'T'];
    const clamp = (n) => Math.max(0, Math.min(1, n));
    const box = (x, y, w, h, fill, rx = 5) =>
        `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${rx}" fill="${fill}"/>`;
    const label = (x, y, words, color = '#f6eefb', size = 15) =>
        `<text x="${x}" y="${y}" fill="${color}" font-size="${size}"${/[\u0590-\u08ff]/.test(words)
            ? ' direction="rtl" text-anchor="end" unicode-bidi="isolate"' : ''}>${words}</text>`;
    const metrics = document.createElement('canvas').getContext('2d');
    function fit(words, room) {
        metrics.font = '15px ' + getComputedStyle(document.body).fontFamily;
        return Math.min(15, 15 * room / Math.max(1, metrics.measureText(words).width));
    }
    const button = (x, y, w, words, on = false) =>
        box(x, y, w, 31, on ? '#ffb455' : '#3a2d49') + label(x + 9, y + 21, words, on ? '#21182c' : '#f6eefb', fit(words, w - 18));
    const panel = (x, y, w, h) => box(x, y, w, h, '#291f35', 8);
    const field = (x, y, w, words) =>
        box(x, y, w, 32, '#21182c') + label(x + 10, y + 22, words, '#e6d8f7', fit(words, w - 20));
    const bg = '#21182c',
        noteColor = '#83cbea',
        muted = '#c6b8d0',
        accent = '#ffb455';
    function shell(mode) {
        const modes = [tr('악기', 'Instrument'), tr('연주', 'Perform'), tr('기록', 'Edit')];
        return (
            box(0, 0, 640, 296, bg, 10) +
            box(0, 0, 640, 41, '#30233c', 8) +
            label(16, 26, 'AMIGO', accent, 17) +
            button(108, 5, 64, tr('파일', 'File')) +
            label(197, 26, 'First Light', muted) +
            modes.map((s, i) => button(12, 56 + 42 * i, 91, s, mode === i)).join('')
        );
    }
    function grid() {
        let lines = '';
        for (let i = 0; i <= 8; i++) {
            const x = 175 + 50 * i;
            lines += `<path d="M${x} 109v138" stroke="${i % 2 ? '#3d304c' : '#554565'}"/>`;
            if (i % 2 === 0) lines += label(x - 4, 103, String(i / 2), muted, 13);
        }
        return panel(114, 52, 514, 223) + lines;
    }
    const lane = (key, x, y, w, chosen = false) =>
        box(x, y, w, 21, chosen ? accent : noteColor, 3) +
        (w > 26 ? label(x + 4, y + 15, key, '#191220', 12) : '');
    function timeline(n = 3, start = 2, len = 0.5, chosen = false) {
        let svg = grid() + label(128, 138, '01', muted, 13) + label(128, 211, '02', noteColor, 13);
        for (let i = 0; i < 8; i++)
            svg += box(175 + i * 50, 142 - [0, 4, 7, 12, 11, 7, 4, 0][i], 40, 8, '#ff6378', 2);
        [0, 1, start].slice(0, n).forEach((beat, i) => {
            svg += lane(
                notes[i],
                175 + 100 * beat,
                224 - i * 12,
                100 * (i === 2 ? len : 0.5),
                i === 2 && chosen,
            );
        });
        return svg;
    }
    function chooser(file, action) {
        return (
            panel(197, 100, 373, 146) +
            label(216, 129, action) +
            field(215, 148, 335, file) +
            button(456, 194, 94, action, true)
        );
    }
    function fileMenu(step) {
        return (
            panel(108, 40, 266, 171) +
            button(119, 49, 244, tr('곡 열기 / 가져오기…', 'Open song / Import…'), step === 0) +
            button(119, 87, 244, tr('다른 이름으로 저장…', 'Save as…'), step === 5) +
            button(119, 125, 244, tr('악보 편집 기록 저장…', 'Save score history…'), step === 6) +
            button(119, 163, 244, tr('오디오 내보내기…', 'Export audio…'), step === 7)
        );
    }
    function noteIndex(t, onsets, hold) {
        return onsets.findIndex((begin) => t >= begin && t < begin + hold);
    }
    function keybed(active) {
        let svg = '';
        for (let i = 0; i < 7; i++) {
            const x = 145 + i * 63;
            svg +=
                box(x, 177, 61, 77, [0, 2, 4][active] === i ? accent : '#f6eedf', 3) +
                label(x + 24, 224, 'QWERTYU'[i], '#844920', 12) +
                label(x + 22, 243, 'CDEFGAB'[i] + '4', '#281f34', 13);
        }
        for (const i of [0, 1, 3, 4, 5]) svg += box(189 + i * 63, 177, 33, 40, '#21182c', 2);
        return svg;
    }
    const wavePath = Array.from({ length: 160 }, (_, i) => {
        const a = 22 * (1 - i / 170) * Math.abs(Math.sin(i * 1.31) * Math.cos(i * 0.23));
        return `M${145 + i * 2.8} ${120 - a}v${a * 2}`;
    }).join(' ');
    function stage(i, t) {
        let picture = '',
            gestures = [],
            input = '',
            clicks = [],
            status = '';
        if (i === 0 || i === 5 || i === 6) {
            const save = i !== 0,
                a = tr('열기', 'Open'),
                b = tr('저장', 'Save');
            picture = shell(save ? 2 : 0) + (save ? timeline(3, 2.5, 1) : panel(114, 52, 514, 223));
            if (t >= 0.9 && t < 2.4) picture += fileMenu(i);
            const filename =
                i === 6 ? 'my-first-take.amr' : save ? 'my-first-take.amm' : 'first-light.amm';
            if (t >= 2.4 && t < 4.9) {
                const count = save
                    ? Math.max(0, Math.min(filename.length, Math.floor((t - 2.5) * 12)))
                    : filename.length;
                picture += chooser(filename.slice(0, count), save ? b : a);
                if (save && t < 4.2) input = filename.slice(0, count);
            }
            if (t >= 4.9)
                picture +=
                    panel(190, 94, 384, 118) +
                    label(211, 139, filename, accent, 23) +
                    label(
                        211,
                        180,
                        i === 6
                            ? tr('편집 기록 저장됨', 'History saved')
                            : save
                              ? tr('프로젝트 저장됨', 'Project saved')
                              : tr('Melody  ·  Bell keys', 'Melody  ·  Bell keys'),
                        muted,
                    );
            gestures = [
                [0, 193, 81],
                [0.9, 141, 19],
                [1.3, 141, 19],
                [2.35, 219, i === 6 ? 141 : save ? 103 : 65],
                [2.8, 298, 165],
                [3.5, 298, 165],
                [4.85, 500, 210],
                [6, 500, 210],
            ];
            clicks = [0.9, 2.35, 4.85];
            status =
                i === 6
                    ? tr('편집 기록 저장', 'Save history')
                    : save
                      ? tr('다른 이름으로 저장', 'Save as')
                      : tr('곡 열기', 'Open song');
        } else if (i === 1) {
            const onsets = [1.4, 2.8, 4.2],
                active = noteIndex(t, onsets, 0.75);
            picture =
                shell(0) +
                panel(114, 52, 514, 223) +
                label(140, 83, 'Bell keys  ·  Q = C4', accent) +
                `<path d="${wavePath}" stroke="#ffb455" stroke-width="2"/>` +
                keybed(active);
            if (active >= 0) {
                const x = 145 + (t - onsets[active]) * 500;
                picture += `<path d="M${x} 91v56" stroke="#fffaf2" stroke-width="2"/>`;
                input = keys[active] + '  ·  ' + notes[active];
            }
            gestures = [
                [0, 210, 115],
                [1, 211, 77],
                [6, 211, 77],
            ];
            status = tr('건반 미리 듣기', 'Keyboard audition');
        } else if (i === 2) {
            picture =
                shell(1) +
                panel(114, 52, 514, 223) +
                label(136, 84, tr('채널 목록', 'Channel list'), accent) +
                button(136, 94, 213, '01   Melody');
            if (t >= 2) picture += button(136, 132, 213, '02   ' + Guide.figureLabel('채널 1'), true);
            picture +=
                button(136, 193, 133, tr('+ 채널', '+ Channel')) +
                label(381, 90, tr('악기', 'Instrument'), muted) +
                field(376, 102, 214, 'Bell keys   ▾');
            if (t >= 3.45 && t < 4.8) picture += button(376, 141, 214, 'Bell keys', true);
            gestures = [
                [0, 66, 73],
                [0.6, 58, 115],
                [1.95, 200, 206],
                [2.65, 210, 150],
                [3.45, 476, 119],
                [4.75, 462, 155],
                [6, 462, 155],
            ];
            clicks = [0.6, 1.95, 3.45, 4.75];
            status = tr('Bell keys를 두 채널에서 공유', 'Two channels share Bell keys');
        } else if (i === 3) {
            const onsets = [2.25, 3.65, 5.05],
                hold = 0.7,
                active = noteIndex(t, onsets, hold),
                armed = t >= 1 && t < 6.95;
            picture =
                shell(1) +
                timeline(0) +
                button(123, 57, 93, tr('● 녹음', '● Record'), armed) +
                button(225, 57, 81, tr('■ 정지', '■ Stop'));
            for (let j = 0; j < 3; j++)
                if (t >= onsets[j])
                    picture += lane(
                        notes[j],
                        175 + j * 100,
                        224 - j * 12,
                        Math.max(3, 50 * clamp((t - onsets[j]) / hold)),
                    );
            const x = 175 + Math.min(3.35, Math.max(0, (t - 2.25) / 1.4)) * 100;
            if (armed) picture += `<path d="M${x} 109v139" stroke="#fffaf2" stroke-width="2"/>`;
            status =
                t < 1
                    ? tr('시작 박 0 · 녹음 스냅 켜짐', 'Start beat 0 · snap on')
                    : t < 2.25
                      ? tr('첫 음 대기', 'Waiting for first note')
                      : armed
                        ? tr('트랙 녹음 중', 'Recording')
                        : tr('정지 · 세 음표', 'Stopped · three notes');
            if (active >= 0) input = keys[active] + '  ·  ' + notes[active];
            gestures = [
                [0, 60, 114],
                [1, 172, 72],
                [5.9, 172, 72],
                [6.95, 264, 72],
                [8, 264, 72],
            ];
            clicks = [1, 6.95];
        } else if (i === 4) {
            const move = clamp((t - 1.4) / 1.35),
                resize = clamp((t - 4.1) / 1.55);
            const length = t >= 6.65 && t < 8.05 ? 0.5 : 0.5 + 0.5 * resize;
            picture =
                shell(2) +
                timeline(3, 2 + 0.5 * move, length, t >= 1.4) +
                label(
                    132,
                    78,
                    tr('가로 · 시작 박 ', 'Horizontal · start beat ') +
                        (2 + 0.5 * move).toFixed(2) +
                        '    ' +
                        tr('길이 ', 'Length ') +
                        length.toFixed(2),
                    accent,
                );
            gestures = [
                [0, 65, 157],
                [1.4, 391, 209],
                [2.75, 441, 209],
                [3.3, 441, 209],
                [4.1, 473, 209],
                [5.65, 523, 209],
                [10, 523, 209],
            ];
            clicks = [1.4, 4.1];
            input = t >= 6.65 && t < 7.65 ? 'Ctrl + Z' : t >= 8.05 && t < 9.15 ? 'Ctrl + Y' : '';
            status =
                t < 3.2
                    ? tr('몸통을 끌어 시작 박 이동', 'Drag the body to move the note')
                    : t < 6.45
                      ? tr('끝을 끌어 길이 변경', 'Drag the edge to resize')
                      : tr('길이 변경 취소 · 다시 실행', 'Undo and redo the resize');
        } else {
            picture = shell(2) + timeline(3, 2.5, 1);
            gestures = [
                [0, 194, 80],
                [0.7, 140, 20],
                [2, 210, 179],
                [3, 198, 81],
                [3.8, 363, 81],
                [4.7, 194, 128],
                [5.7, 351, 129],
                [6.7, 486, 129],
                [7.8, 204, 182],
                [8.9, 478, 230],
                [9.8, 373, 167],
                [10.9, 502, 209],
                [12, 502, 209],
            ];
            clicks = [0.7, 2, 3, 3.8, 4.7, 5.7, 6.7, 7.8, 8.9, 10.9];
            if (t >= 0.7 && t < 2) picture += fileMenu(i);
            if (t >= 2 && t < 8.9) {
                picture +=
                    panel(122, 48, 467, 216) +
                    button(150, 65, 117, 'WAV', t >= 3) +
                    button(290, 65, 239, tr('스테레오', 'Stereo'), t >= 3.8) +
                    button(150, 113, 128, tr('선택 구간', 'Selected range'), t >= 4.7) +
                    button(150, 164, 141, tr('전체 믹스', 'Full mix'), t >= 7.8) +
                    button(405, 211, 148, tr('내보내기…', 'Export…'), true);
                if (t >= 4.7)
                    picture +=
                        field(290, 113, 114, tr('시작  ', 'Start  ') + (t >= 5.7 ? '0' : '')) +
                        field(415, 113, 114, tr('끝  ', 'End  ') + (t >= 6.7 ? '4' : ''));
                if (t >= 5.7 && t < 7.4) input = t < 6.7 ? '0' : '4';
            }
            if (t >= 8.9 && t < 10.9) {
                input = 'my-first-take.wav'.slice(0, Math.floor((t - 8.9) * 12));
                picture += chooser(input, tr('저장', 'Save'));
            }
            if (t >= 10.9)
                picture +=
                    panel(190, 107, 370, 90) +
                    label(215, 160, 'my-first-take.wav    ·    0 → 4', accent, 20);
            status =
                t < 4.7
                    ? tr('오디오 내보내기', 'Export audio')
                    : t < 7.8
                      ? tr('선택 구간 · 0~4박', 'Selected beats · 0–4')
                      : tr('전체 믹스 · WAV', 'Full mix · WAV');
        }
        return { picture, gestures, input, clicks, status };
    }
    function pointer(points, t) {
        for (let i = 1; i < points.length; i++) {
            const [end, x, y] = points[i],
                [begin, px, py] = points[i - 1];
            if (t <= end) {
                const u = reduced.matches ? Number(t >= end) : clamp((t - begin) / (end - begin));
                return [px + (x - px) * u, py + (y - py) * u];
            }
        }
        return points.at(-1).slice(1);
    }
    const node = (id) => document.getElementById(id);
    function setText(id, value) {
        if (node(id).textContent !== value) node(id).textContent = value;
    }
    let lastPicture = '';
    function paint() {
        const [i, t] = at(clock),
            data = stage(i, t);
        if (i !== visibleStep) {
            const advanced = visibleStep !== -1;
            visibleStep = i;
            const [title, body] = lessons()[i];
            const card = document.querySelector('.democard');
            card.id = 'lesson-' + (i + 1);
            if (advanced && playing && stepFromLink()) rememberStep();
            node('lesson-picker').selectedIndex = i;
            setText('step-number', (i + 1) + ' / ' + seconds.length);
            node('chapter-link').href = link('index.html', '#' + Guide.lessonChapters[i]);
            setText('lesson-title', title);
            setText('directions', body);
            node('lesson-screen').innerHTML = Screens.lesson(i);
            Screens.attach(node('lesson-screen'));
            setText('checkpoint', checkpoints()[i]);
            node('parallel-step').innerHTML = Guide.comparison(
                lessons(Guide.english)[i][1], checkpoints(Guide.english)[i],
            );
            document.querySelectorAll('.lesson').forEach((el, j) => {
                if (j === i) el.setAttribute('aria-current', 'step');
                else el.removeAttribute('aria-current');
            });
            node('prev').disabled = i === 0;
            node('next').disabled = i === seconds.length - 1;
        }
        if (data.picture !== lastPicture) {
            node('scene').innerHTML = data.picture;
            lastPicture = data.picture;
        }
        const [x, y] = pointer(data.gestures, t);
        node('cursor').setAttribute('transform', `translate(${x} ${y})`);
        const hit = data.clicks.find((value) => t >= value && t < value + 0.4);
        node('click-ring').setAttribute('opacity', hit === undefined ? '0' : '.85');
        node('click-ring').setAttribute('r', hit === undefined ? '0' : String(5 + 22 * (t - hit)));
        setText('input', data.input || '—');
        setText('status', data.status);
        node('seek').value = clock;
        node('seek').setAttribute('aria-valuetext', Math.floor(clock) + ' / ' + total + ' s');
        const time = (n) => Math.floor(n / 60) + ':' + String(Math.floor(n % 60)).padStart(2, '0');
        setText('timer', time(clock) + ' / ' + time(total));
        const action = playing ? tr('일시정지', 'Pause') : tr('재생', 'Play');
        if (node('toggle').getAttribute('aria-label') !== action) {
            node('toggle').innerHTML = icon(playing ? 'pause' : 'play') + action;
            node('toggle').setAttribute('aria-label', action);
        }
    }
    function stop() {
        playing = false;
        cancelAnimationFrame(frame);
        last = 0;
    }
    function tick(now) {
        if (!playing) return;
        const previous = at(clock)[0];
        clock = Math.min(total, clock + (last ? (now - last) / 1000 : 0) * speed);
        last = now;
        // 단계별 보기에서는 마지막 장면에 멈춘다. 다시 재생하면 다음 단계로 이어진다.
        if (guided && at(clock)[0] !== previous) {
            clock = startOf(previous + 1) - 0.01;
            stop();
        }
        if (clock >= total) stop();
        paint();
        if (playing) frame = requestAnimationFrame(tick);
    }
    function play() {
        if (playing) return;
        if (clock >= total) clock = 0;
        else if (guided && startOf(at(clock)[0] + 1) - clock <= 0.011) clock = startOf(at(clock)[0] + 1);
        playing = true;
        last = 0;
        paint();
        frame = requestAnimationFrame(tick);
    }
    // 1분 시연의 진행을 실습 선택과 구분한다. 다른 실습의 URL은 자동 재생으로 덮어쓰지 않는다.
    function rememberStep() {
        const hash = '#' + document.querySelector('.democard').id;
        if (location.hash !== hash) {
            try { history.replaceState(null, '', hash); } catch {}
        }
    }
    function jump(i, run = false) {
        stop();
        clock = startOf(i);
        paint();
        rememberStep();
        const card = document.querySelector('.democard');
        const bounds = card.getBoundingClientRect();
        if (bounds.top < 0 || bounds.top > innerHeight / 3) card.scrollIntoView();
        if (run) play();
    }
    // 실제 편집기처럼 출발점에 걸친 음과 도착 박에 함께 시작하는 음을 모두 포함한다.
    function setupRangeLab() {
        let beat = 0;
        function select(to, extend) {
            beat = to;
            let count = 0;
            for (const block of node('range-lab').querySelectorAll('[data-beat]')) {
                const selected = extend && Number(block.dataset.beat) <= beat;
                block.setAttribute('fill', selected ? accent : noteColor);
                block.querySelector('rect').setAttribute('stroke', selected ? '#fff4dd' : 'none');
                if (selected) count++;
            }
            node('range-cursor').setAttribute('transform', `translate(${30 + beat * 150} 0)`);
            node('range-summary').textContent = Guide.localized ? Guide.word('박') + ' ' + beat + ' · ' + Guide.word('선택') + ' ' + count : tr(`${beat}박 · ${count}개 선택`, `Beat ${beat} · ${count} selected`);
            node('range-back').disabled = beat === 0;
            node('range-next').disabled = beat === 2;
        }
        // 실습에 초점이 있을 때만 가로 타임라인 키를 처리한다. 페이지 탐색과 다른 조작은 유지한다.
        const lab = node('range-lab');
        lab.onkeydown = event => {
            if (event.altKey || event.ctrlKey || event.metaKey) return;
            const delta = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
            if (event.key === 'Home' && !event.shiftKey) select(0, false);
            else if (event.shiftKey && delta) {
                const next = beat + delta;
                if (next >= 0 && next <= 2) select(next, true);
            } else return;
            event.preventDefault();
            if (!lab.contains(document.activeElement) || document.activeElement.disabled)
                lab.focus({preventScroll:true});
        };
        node('range-reset').onclick = () => select(0, false);
        node('range-back').onclick = () => select(beat - 1, true);
        node('range-next').onclick = () => select(beat + 1, true);
        select(0, false);
    }
    function draw() {
        const focus = lessons();
        node('main').innerHTML =
            `<div class="wrap workshop"><header class="intro"><h1>${tr('첫 연주 녹음하기', 'Record your first take')}</h1>
    <p>${tr('First Light에 벨 멜로디를 한 줄 더합니다. 커서와 키 입력을 따라간 뒤 뮤지션에서 같은 과정을 연주해 보세요.', 'Add a second bell melody to First Light. Watch the pointer and keystrokes, then try the same steps in Musician.')}</p></header>
    <div class="practice"><a class="secondary" href="${sample('first-light.amm')}" download>${icon('download')}First Light · AMM</a>
    <a href="#studio-course">01–03 · ${Guide.word('작곡 도구')} → ${Guide.word('편곡')} → ${Guide.word('마스터링')}</a>
    ${Guide.credit}
    <a href="${link('index.html', '#samples')}">${tr('연습 파일과 이용 조건', 'Practice files and terms')}</a></div>
    <div class="studio"><section class="democard"><div class="stage-top"><strong>First Light</strong>
    <span>${tr('조작 시연', 'Interaction demo')} · <bdi id="step-number" dir="ltr"></bdi></span></div>
    <select id="lesson-picker" aria-label="${tr('실습 순서', 'Lesson steps')}"></select>
    <svg id="screen" viewBox="0 0 640 296" role="img" aria-labelledby="lesson-title" aria-describedby="directions"><g id="scene"></g><g id="cursor"><circle id="click-ring" fill="none" stroke="#ffb455" stroke-width="2"/><path d="m0 0 3 21 5-7 7 8 4-3-7-8 8-2z" fill="#fff4dd" stroke="#21182c" stroke-width="1.5"/></g></svg>
    <div class="feedback"><span id="status"></span><span class="key-indicator">${tr('키 입력', 'Keys')} <kbd id="input"></kbd></span></div>
    <div class="transport"><label class="seek"><span class="sr">${tr('시연 탐색', 'Demo position')}</span><input id="seek" type="range" min="0" max="${total}" step=".01"></label>
    <div class="playrow"><button id="toggle" class="primary"></button><button id="replay" class="secondary">${icon('repeat')}${tr('단계 다시 보기', 'Replay step')}</button><label class="speed"><span class="sr">${tr('재생 속도', 'Playback speed')}</span><select id="speed"><option value="0.5">0.5×</option><option value="1">1×</option><option value="1.5">1.5×</option></select></label><output id="timer"></output></div>
    <label class="guided"><input type="checkbox" id="guided">${tr('각 단계 끝에서 멈추기', 'Pause after each step')}</label></div></section>
    <aside class="lesson-list"><h2>${tr('실습 순서', 'Lesson steps')}</h2>${focus.map(([title], i) => `<button class="lesson" data-step="${i}"><span>${String(i + 1).padStart(2, '0')}</span>${title}</button>`).join('')}</aside>
    <section class="instruction"><div><h2 id="lesson-title"></h2><p id="directions"></p><div id="lesson-screen"></div><p class="check"><strong>${tr('확인', 'Check')}</strong> <span id="checkpoint"></span></p><div id="parallel-step"></div></div><div class="step-buttons"><a id="chapter-link">${icon('book')}${tr('사용 설명서', 'Handbook')}</a><button id="prev" aria-label="${tr('이전 단계', 'Previous step')}">${icon('back')}</button><button id="next" aria-label="${tr('다음 단계', 'Next step')}">${icon('next')}</button></div></section></div>
    <figure class="lab" id="range-lab" tabindex="0" aria-keyshortcuts="Home Shift+ArrowLeft Shift+ArrowRight">
    <figcaption>${tr('직접 해 보기 · 현재 박에서 화음까지 선택하기', 'Try it · Select from the cursor to a chord')}</figcaption>
    <svg viewBox="0 0 480 140" role="img" aria-labelledby="range-summary">
        ${[0, 1, 2].map(beat => `<path d="M${30 + 150 * beat} 30v100" stroke="#655275"/><text x="${30 + 150 * beat}" y="22">${beat}</text>`).join('')}
        ${['C4', 'E4', 'G4', 'B4'].map((note, i) => `<g data-beat="${Math.min(2, i)}" transform="translate(${30 + 150 * Math.min(2, i)},${105 - 25 * i})"><rect width="133" height="23" rx="5"/><text x="10" y="18" fill="#21182c">${note}</text></g>`).join('')}
        <path id="range-cursor" d="M0 27v105" stroke="#ffb455" stroke-width="3"/>
    </svg>
    <div dir="ltr"><button id="range-reset">Home</button><button id="range-back">Shift + ←</button><button id="range-next">Shift + →</button><output dir="auto" id="range-summary" aria-live="polite"></output></div>
    <p>${tr('가로 보기에서 1박씩 움직이는 예제입니다. Shift + →를 두 번 눌러 2박의 G4와 B4까지 선택한 뒤 Shift + ←로 한 칸 돌아오세요. C4와 E4만 남으면 성공입니다. 뮤지션에서는 F8로 기록 모드를 열고 정지한 상태에서 같은 동작을 해 보세요. Delete로 잘라낸 뒤 다른 채널에서 Insert를 누르면 간격을 유지해 붙여넣습니다.', 'This horizontal example uses one-beat steps. Press Shift + → twice to include G4 and B4 on beat 2. Step back with Shift + ←. Only C4 and E4 should stay selected. In Musician, stop playback, open Edit with F8 and try the same keys. Cut with Delete and press Insert on another channel to preserve the spacing.')}</p>
    </figure>
    <div class="practice"><a href="${link('index.html', '#patterns')}">${tr('이어서 구절 반복과 변주 연습하기', 'Next exercise · Patterns and variations')}</a><a href="${link('index.html', '#export')}">${tr('전체 믹스와 스템 비교', 'Full mix and stems')}</a></div>${Production.course()}${PerformanceLab.course()}</div>`;
        setupRangeLab();
        Production.bind();
        PerformanceLab.bind();
        visibleStep = -1;
        lastPicture = '';
        document
            .querySelectorAll('.lesson')
            .forEach((el) => (el.onclick = () => jump(Number(el.dataset.step), true)));
        const picker = node('lesson-picker');
        focus.forEach(([title], i) => picker.add(new Option(String(i + 1).padStart(2, '0') + ' · ' + title)));
        picker.onchange = () => jump(picker.selectedIndex, true);
        node('toggle').onclick = () => {
            if (playing) {
                stop();
                paint();
            } else play();
        };
        node('replay').onclick = () => jump(at(clock)[0], true);
        node('prev').onclick = () => jump(at(clock)[0] - 1);
        node('next').onclick = () => jump(at(clock)[0] + 1);
        node('seek').oninput = (e) => {
            stop();
            clock = Number(e.target.value);
            paint();
            rememberStep();
        };
        node('guided').checked = guided;
        node('guided').onchange = (e) => {
            guided = e.target.checked;
        };
        node('speed').value = String(speed);
        node('speed').onchange = (e) => {
            speed = Number(e.target.value);
        };
        paint();
    }
    window.addEventListener('hashchange', () => {
        const step = stepFromLink();
        if (step) jump(step - 1);
    });
    document.addEventListener('visibilitychange', () => {
        if (document.hidden && playing) {
            stop();
            paint();
        }
    });
    start(draw);
})();
