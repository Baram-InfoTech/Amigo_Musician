// 그림의 시각과 값은 정규화한 한 위치에서 계산한다. 재생 중에도 막대를 직접 옮길 수 있다.
const Workshop = (() => {
    const { tr } = Guide;

    function chapters(item) {
        return [
            [
                'patterns',
                'edit',
                tr('구절 반복과 변주', 'Patterns and variations'),
                [
                    item(
                        '두 번째 마디에 연결하기',
                        'Link the next bar',
                        '기록 타임라인에서 패턴을 선택하고 음표가 있는 마디의 셀을 누릅니다. 구절 등록을 누른 뒤 같은 채널의 빈 마디를 선택해 연결 배치하세요. 가로 보기에서 첫 마디의 음을 하나 옮기면 연결한 마디도 함께 바뀝니다. 곡 제어 명령은 원래 위치에 남습니다.',
                        'In the Edit timeline, choose 패턴 (Patterns) and select a cell with notes. Register the phrase with 구절 등록, select an empty bar on that channel and click 연결 배치 (Link). Return to horizontal view and move a note. Its linked copy moves too. Song commands stay in place.',
                    ),
                    item(
                        '마지막 마디만 바꾸기',
                        'Change just the ending',
                        '다른 결말을 만들려면 사본 배치로 시작하세요. 이미 연결한 마지막 셀은 연결 해제를 눌러 음표만 남깁니다. 아래 그림의 끝음을 바꿔 보세요. 연결된 두 셀은 함께 바뀌고 사본의 음은 그대로 남습니다.',
                        'For an independent ending use 사본 배치 (Place copy). To keep the notes in a linked cell but stop sharing edits, choose 연결 해제 (Unlink). Change the last note below. The two linked bars update together and the copy stays put.',
                    ),
                    item(
                        '트래커로 확인하기',
                        'Check the tracker',
                        '트래커 보기는 행마다 음계·악기 번호·강도를 보여줍니다. 셀을 복사하고 다른 위치에 붙여 반복 리듬을 만듭니다. 셀을 선택하고 Delete로 잘라낸 뒤 원하는 시작 박에서 Insert로 붙여넣습니다. 가로·세로 보기로 돌아가 같은 구절의 시작 박과 길이를 확인합니다.',
                        'In Tracker view each row shows pitch, instrument number and strength. Copy a cell and paste it at another position for a repeated rhythm. Select a cell, cut it with Delete and paste at the desired start beat with Insert. Check starts and lengths in the horizontal or vertical timeline.',
                    ),
                ],
            ],
            [
                'automation',
                'wave',
                tr('음높이와 보간 곡선', 'Pitch and automation'),
                [
                    item(
                        '한 번 누른 음을 C4에서 E4로',
                        'Bend one C4 into E4',
                        '기록 모드에서 길게 울리는 C4 블록 하나를 고르고 음높이 곡선을 펼칩니다. ＋ 지점으로 4박에 C4, 6박에 E4를 지정하고 E4의 보간을 Ease로 고르세요. 박은 음표 시작 기준입니다. 음표가 곡의 8박에서 시작하면 실제 변화는 12~14박에 들립니다.',
                        'In Edit, select one sustained C4 and expand 음높이 곡선 (Pitch curve). Use ＋ 지점 to add C4 at beat 4 and E4 at beat 6. Choose Ease at E4. Beats are relative to this note. If it starts at song beat 8, the pitch moves between song beats 12 and 14.',
                    ),
                    item(
                        '같은 두 점, 다른 움직임',
                        'Compare curves with the same endpoints',
                        '첫 4박은 그대로 울리고 다음 2박 동안 네 반음 올라갑니다. 도착한 뒤에는 E4를 유지합니다. Jump는 도착할 때 한 번에 바뀝니다. Spring과 Elastic은 목표를 넘어갈 수 있습니다. 아래에서 곡선을 바꿔 5박의 높이를 비교하세요. 원샷은 원음이 끝나면 멈추므로 긴 샘플이나 반복 악기로 실습하세요.',
                        'Hold for four beats, rise four semitones over two beats, then stay on E4. Jump switches at the destination. Spring and Elastic may overshoot. Change the curve below and compare beat 5. Use a long sample or looped instrument. A one-shot stops when its sample runs out.',
                    ),
                    item(
                        '여러 채널에 함께 적용하기',
                        'Automate several channels',
                        '타임라인에서 오른쪽 클릭으로 채널 EQ·컴프레서·딜레이 또는 위치 명령을 고릅니다. 같은 채널들을 체크하고 시작 박에 기준값, 도착 박에 목표값과 보간을 입력합니다. 00 곡 제어에서 명령을 다시 열어 대상과 순서를 확인하세요. 음높이 곡선과 달리 곡의 박을 사용합니다.',
                        'Right-click the timeline for channel EQ, compressor, delay or position. Select the same channels at both points. Set a baseline at the start and a target with interpolation at the destination. Reopen the command in lane 00 to check its targets and order. Here the beats follow the song clock.',
                    ),
                ],
            ],
            [
                'mix',
                'tracks',
                tr('믹서와 신호 흐름', 'Mixer and signal flow'),
                [
                    item(
                        '한 트랙부터 듣기',
                        'Listen to one track',
                        '믹서에서 채널을 솔로로 듣고 FX를 엽니다. 오디오 → 이펙트 체인…에서 EQ로 음색, 컴프레서로 큰 소리와 작은 소리의 차이, 딜레이로 반복음을 조절합니다. 한 번에 하나만 바꾸고 같은 구절을 비슷한 음량으로 비교하세요. 마지막에 솔로를 풀고 전체 합주를 듣습니다.',
                        'Solo a channel in the mixer and open FX. In Audio → Effects chain, adjust tone with EQ, dynamics with the compressor, then echoes with delay. Compare one change at a time at similar loudness. Release solo and listen to the ensemble.',
                    ),
                    item(
                        '여러 파트에 같은 공간 주기',
                        'Share a room across parts',
                        '현악 채널의 출력을 같은 그룹으로 지정하면 묶어서 조절할 수 있습니다. 리턴 D의 컨볼루션 IR에 짧은 공간 응답을 담은 샘플을 선택하고 두 채널의 센드 D를 조금씩 올려 보세요. 원래 신호와 리턴이 함께 들립니다. 아래 그림에서 센드를 껐다 켜 두 경로를 확인하세요.',
                        'Route strings to one group to adjust them together. Select a short room impulse sample for the convolution IR on Return D and gradually raise Send D on both channels. The return is heard alongside the original signal. Toggle the send in the diagram to compare both paths.',
                    ),
                    item(
                        '최종 음량 확인하기',
                        'Check master loudness',
                        '믹서 → 마스터에서 통합 음량과 트루 피크를 분석하세요. LUFS는 전체 곡의 체감 음량을, dBTP는 순간적으로 얼마나 높이 올라가는지 판단하는 데 씁니다. 둘의 차이가 큰 곡은 가장 큰 구간을 먼저 찾아 채널별로 들어 보세요.',
                        'Analyze integrated loudness and true peak under Mixer → Master. Use LUFS for overall perceived loudness and dBTP for peaks. If the gap is large, find the loudest passage and listen to each part in turn.',
                    ),
                    item(
                        '킥이 울릴 때 베이스 줄이기',
                        'Make room for the kick',
                        '베이스에 컴프레서를 켜고 사이드체인의 자체 신호를 킥 채널로 바꿉니다. 킥이 나올 때만 베이스가 살짝 줄어들도록 임계값을 내립니다. 다음 박까지 계속 작다면 릴리스를 줄여 보세요.',
                        'Enable compression on the bass and change the sidechain detector from its own input to the kick channel. Lower the threshold until the bass dips a little on each kick. Shorten release if the next beat is still quiet.',
                    ),
                ],
            ],
            [
                'export',
                'download',
                tr('오디오 내보내기', 'Export audio'),
                [
                    item(
                        '짧은 구간으로 먼저 확인',
                        'Check a short range first',
                        '파일 → 오디오 내보내기…에서 선택 구간, 시작 0, 끝 4, 전체 믹스를 고르세요. 선택 구간은 반복과 점프를 건너뛰고 한 번만 저장합니다. 악보의 반복까지 확인하려면 전체 곡을 선택하세요. 전체 믹스에는 음소거·솔로, 마스터 효과와 메인 볼륨도 들어갑니다.',
                        'Choose File → Export audio, Selected range, start 0, end 4 and Full mix. A range plays once, ignoring loops and jumps. Use Entire song to hear the written repeats. The full mix includes mute, solo, master effects and main volume.',
                    ),
                    item(
                        '받는 사람에 맞는 형식',
                        'Choose the delivery format',
                        'WAV·FLAC에서 CD(44.1 kHz·16비트), 표준(48 kHz·24비트), 고해상도(96 kHz·24비트)를 고릅니다. 다시 편집할 때는 WAV 편집용(48 kHz·32비트 실수)이 좋습니다. FLAC은 같은 설정에서 압축 단계를 바꿔도 음질이 같습니다. Ogg와 MP3는 48 kHz 스테레오입니다. MP3는 128~320 kbps로 분당 약 0.96~2.4 MB입니다. 서라운드로 작업했다면 전달할 형식에서 채널 균형을 다시 들어 보세요.',
                        'Choose CD (44.1 kHz, 16-bit), Standard (48 kHz, 24-bit) or High resolution (96 kHz, 24-bit) for WAV or FLAC. Use 48 kHz 32-bit float WAV for further editing. All FLAC compression levels preserve the same integer samples. Ogg and MP3 produce 48 kHz stereo copies. MP3 at 128 to 320 kbps takes about 0.96 to 2.4 MB per minute. Check the balance of a surround mix again in the delivery format.',
                    ),
                    item(
                        '다른 프로그램에서 믹스하기',
                        'Mix in another program',
                        '트랙별 스템을 선택하고 새 폴더에 저장합니다. 각 파일에는 트랙 효과가 들어갑니다. 음소거·솔로, 그룹·리턴, 외부 사이드체인과 마스터 처리는 빠집니다. 파일들을 모두 같은 시작점에 놓으세요. 전체 믹스도 함께 보내면 의도한 잔향과 밸런스를 비교할 수 있습니다.',
                        'Choose Track stems and save into a new folder. Each file includes track effects. Mute, solo, groups, returns, external sidechains and master processing are excluded. Align all files at the same start. Send a full mix as a reference for ambience and balance.',
                    ),
                ],
            ],
            [
                'engine',
                'play',
                tr('끊김과 탐색 지연 줄이기', 'Playback and seeking'),
                [
                    item(
                        '연주와 감상에 맞게 조정',
                        'Balance latency and stability',
                        '오디오 → 재생 엔진에서 실시간 연주·녹음의 동시 발음 수와 렌더링 스레드를 자동으로 두고 시작하세요. 악보 재생과 내보내기는 동시 발음 수 제한이 없습니다. 합주 구간에서 끊기면 악보 선행 렌더링을 늘려 보세요. 작은 값부터 한 단계씩 바꾸고 같은 합주 구절에서 반응과 끊김을 확인합니다.',
                        'In Audio → Playback engine, start with automatic live polyphony and thread count. Score playback and export have unlimited polyphony. For dropouts in dense passages, increase score render-ahead. Start small, change one step at a time and compare responsiveness and dropouts in the same passage.',
                    ),
                    item(
                        '무거운 채널의 소리 고정하기',
                        'Freeze an expensive part',
                        '음표가 있는 채널을 선택해 스텝 입력 · 화음 · 선택 음표 변환을 펼치고 채널 고정 렌더링 → 이 채널 고정을 누릅니다. 스테레오 트랙이 추가되고 원본은 음소거됩니다. 고정 해제 · 원본으로 전환을 누르면 원본을 다시 편집할 수 있습니다. 곡에 점프가 있거나 해당 채널이 사이드체인으로 연결된 경우에는 고정이 제한됩니다.',
                        'Select a populated channel, expand the step input and note tools and use 채널 고정 렌더링 → 이 채널 고정 (Freeze). A stereo track is added and the source is muted. Unfreeze to switch back to the editable source. Song jumps and sidechain links involving that channel can prevent freezing.',
                    ),
                    item(
                        '긴 곡의 같은 구간 다시 듣기',
                        'Return to the same passage',
                        '첫 탐색에는 앞에서 울리던 음과 잔향 상태를 준비하는 시간이 필요합니다. 다음 탐색은 이용 가능한 이전 체크포인트에서 이어 계산합니다. 곡이나 출력 설정이 바뀌면 처음부터 다시 계산할 수 있습니다. 진행률을 알 수 있을 때는 로딩 원 안에 숫자가 나옵니다.',
                        'The first seek may take time to rebuild sustained notes and effects. Later seeks can resume from an earlier cached checkpoint. Song or output changes may require rebuilding. The loading ring shows a percentage when progress can be measured.',
                    ),
                    item(
                        '데스크톱의 자동 가속',
                        'Automatic desktop acceleration',
                        '긴 잔향과 대량 정수 변환은 장치 상태와 처리 비용에 따라 CPU 또는 GPU를 사용합니다. GPU를 준비하지 못해도 CPU로 계속 처리합니다. 환경변수를 설정할 필요가 없습니다. 아래는 한 PC에서 CPU 보간을 최적화하기 전후의 비교입니다.',
                        'Long convolution tails and bulk integer conversion can run on CPU or GPU depending on device availability and cost. The CPU takes over if the GPU is unavailable. No environment variables are required. Below is a CPU sample interpolation comparison on one PC.',
                    ),
                ],
            ],
        ];
    }

    // runtime/src/spatial/automation.rs의 식을 따른다. Jump도 도착 박에는 목표값이 된다.
    const damped = (t, decay, frequency) => {
        const wave = (x) => Math.exp(-decay * x) * Math.cos(frequency * x);
        return 1 - wave(t) + t * wave(1);
    };
    function bounce(t) {
        const d = 2.75;
        if (t < 1 / d) return d * d * t * t;
        if (t < 2 / d) return (d * t - 1.5) ** 2 + 0.75;
        if (t < 2.5 / d) return (d * t - 2.25) ** 2 + 0.9375;
        return (d * t - 2.625) ** 2 + 0.984375;
    }
    const curves = {
        Linear: (t) => t,
        Ease: (t) => t * t * (3 - 2 * t),
        'Ease-in': (t) => t * t,
        'Ease-out': (t) => 1 - (1 - t) ** 2,
        'Ease-in-out': (t) => (t < 0.5 ? 4 * t ** 3 : 1 - 4 * (1 - t) ** 3),
        Spring: (t) => damped(t, 6, 12),
        Elastic: (t) => damped(t, 5, 25),
        Bounce: bounce,
        Back: (t) => 1 + 2.70158 * (t - 1) ** 3 + 1.70158 * (t - 1) ** 2,
        Jump: () => 0,
    };
    const svg = (title, height, body) =>
        `<svg viewBox="0 0 560 ${height}" role="img" aria-label="${title}">${body}</svg>`;
    const text = (x, y, value, room = 0) =>
        `<text x="${x}" y="${y}" text-anchor="middle"${room ? ' data-room="' + room + '"' : ''}>${value}</text>`;
    const box = (x, y, value) =>
        `<rect x="${x - 57}" y="${y - 22}" width="114" height="44" rx="8" fill="#325a50"/>${text(x, y + 6, value, 104)}`;
    const play = () => `<button type="button" data-play>${tr('재생', 'Play')}</button>`;

    function illustration(id) {
        if (id === 'patterns') {
            const title = tr('연결한 두 마디와 독립 사본', 'Two linked bars and an independent copy');
            const bars = [Guide.figureLabel('원본'), Guide.figureLabel('연결'), Guide.figureLabel('사본')]
                .map(
                    (name, i) =>
                        `<g transform="translate(${14 + 180 * i} 0)">
                    ${text(85, 38, name, 158)}
                    <rect x="2" y="54" width="166" height="110" rx="9" fill="#23463c"/>
                    <g fill="${i === 2 ? '#ffbf86' : '#a5ebbd'}">
                        <rect x="14" y="132" width="32" height="13" rx="4"/>
                        <rect x="60" y="102" width="32" height="13" rx="4"/>
                        <rect class="last-note" x="106" y="72" width="46" height="13" rx="4"/>
                    </g>
                    ${text(128, 190, 'G4')}
                </g>`,
                )
                .join('');
            return `<figure class="lab" id="phrase"><figcaption>${title}</figcaption>
                ${svg(title, 210, bars)}
                <div><label>${tr('원본 끝음', 'Last note of original')} <select id="ending"><option>G4</option><option>E4</option><option>C4</option></select></label>
                <output for="ending"></output></div></figure>`;
        }
        if (id === 'automation') {
            const title = tr('박에 따른 C4 → E4 음높이 변화', 'C4 → E4 over eight beats');
            return `<figure class="lab" id="bend">
                <figcaption>${title}</figcaption>
                ${svg(
                    title,
                    225,
                    `<path d="M56 80H520M56 164H520" stroke="#567469"/>
                ${text(28, 86, 'E4')}${text(28, 170, 'C4')}
                ${Array.from({ length: 9 }, (_, i) => text(56 + i * 58, 206, i)).join('')}
                <path id="curve" fill="none" stroke="#a5ebbd" stroke-width="4"/>
                <path id="needle" d="M0 18V180" stroke="#ffbf86" stroke-dasharray="4 4"/>
                <circle id="pitch" r="7" fill="#ffbf86"/>`,
                )}
                <div><label>${tr('보간', 'Curve')} <select id="shape">${Object.keys(curves)
                    .map((k) => `<option${k === 'Ease' ? ' selected' : ''}>${k}</option>`)
                    .join('')}</select></label>
                    ${play()}<output id="reading" for="beat shape" aria-live="off"></output>
                    <input id="beat" type="range" aria-label="${tr('음표 안의 박', 'Beat within note')}" min="0" max="8" step=".01" value="5">
                </div></figure>`;
        }
        if (id === 'mix') {
            const title = tr('그룹과 병렬 잔향의 합류', 'Group and parallel reverb');
            return `<figure class="lab" id="route"><figcaption>${title}</figcaption>
                ${svg(
                    title,
                    212,
                    `<path id="dry" d="M80 106L202 56H355L480 106" fill="none" stroke="#a5ebbd" stroke-width="3"/>
                <g id="send-path"><path id="wet" d="M80 106L202 156H355L480 106" fill="none" stroke="#ffbf86" stroke-width="3"/>
                ${box(202, 156, tr('센드', 'Send'))}${box(355, 156, Guide.figureLabel('리턴'))}
                <circle r="6" fill="#ffbf86" data-path="wet"/></g>
                ${box(80, 106, tr('트랙', 'Track'))}${box(276, 56, Guide.figureLabel('그룹'))}${box(480, 106, tr('마스터', 'Master'))}
                <circle r="6" fill="#a5ebbd" data-path="dry"/>`,
                )}
                <div>${play()}<label><input id="send" type="checkbox" checked> ${tr('잔향 센드', 'Reverb send')}</label></div>
            </figure>`;
        }
        if (id === 'edit') {
            const title = tr(
                '길이 수정 직전으로 돌아가 다른 끝음 만들기',
                'Branch before the length edit',
            );
            return `<figure class="lab" id="branch"><figcaption>${title}</figcaption>
                ${svg(
                    title,
                    204,
                    `<path id="fork" d="M280 30V91L142 166M280 91L418 166" stroke="#87ad99" stroke-width="3" fill="none"/>
                ${text(370, 36, tr('녹음', 'Record'), 150)}${text(366, 94, tr('이동', 'Move'), 150)}
                ${text(85, 143, 'A · G4')}${text(477, 143, 'B · E4')}
                ${[
                    [280, 30],
                    [280, 91],
                    [142, 166],
                    [418, 166],
                ]
                    .map(([x, y]) => `<circle cx="${x}" cy="${y}" r="10" fill="#87ad99"/>`)
                    .join('')}`,
                )}
                <div>${[tr('녹음', 'Record'), tr('이동', 'Move'), 'A · G4', 'B · E4'].map((name) => `<button type="button">${name}</button>`).join('')}</div>
                <p aria-live="polite"></p></figure>`;
        }
        if (id === 'engine') {
            const title = tr(
                '128개 동시 발음 · 4초 렌더링 시간',
                '128 voices · time to render four seconds',
            );
            return `<figure class="lab"><figcaption>${title}</figcaption>
                ${svg(
                    title,
                    124,
                    `${text(54, 44, Guide.figureLabel('이전'), 99)}${text(54, 95, Guide.figureLabel('개선'), 99)}
                    <rect x="110" y="26" width="324" height="24" rx="5" fill="#ffbf86"/>
                    <rect x="110" y="77" width="118.45" height="24" rx="5" fill="#a5ebbd"/>
                    ${text(494, 44, '3986 ms')}${text(288, 95, '1457 ms')}`,
                )}
                <p>${tr(
                    '48 kHz 스테레오, 단일 스레드 3회 중앙값. 3,986 → 1,457 ms. 두 출력의 PCM 해시가 일치했습니다.',
                    '48 kHz stereo, median of three single-thread runs. 3,986 → 1,457 ms with identical PCM hashes.',
                )}</p></figure>`;
        }
        return '';
    }

    // 사용자가 재생한 그림만 갱신한다. 언어 전환으로 요소가 교체되거나 탭이 숨으면 중단한다.
    function animate(root, duration, update, initial) {
        const button = root.querySelector('[data-play]');
        let frame = 0,
            position = initial;
        function pause() {
            cancelAnimationFrame(frame);
            frame = 0;
            button.textContent = tr('재생', 'Play');
        }
        function seek(value) {
            position = value;
            update(value);
        }
        button.onclick = () => {
            if (frame) return pause();
            if (position >= 1) seek(0);
            const start = performance.now() - duration * position;
            function tick(now) {
                if (!root.isConnected || document.hidden) return pause();
                seek(Math.max(0, Math.min(1, (now - start) / duration)));
                if (position < 1) frame = requestAnimationFrame(tick);
                else pause();
            }
            button.textContent = tr('일시정지', 'Pause');
            frame = requestAnimationFrame(tick);
        };
        seek(initial);
        return (value) => {
            pause();
            seek(value);
        };
    }
    function bind() {
        const get = (id) => document.getElementById(id);
        const ending = get('ending');
        ending.onchange = () => {
            const phrase = get('phrase');
            for (const note of [...phrase.querySelectorAll('.last-note')].slice(0, 2)) {
                note.setAttribute('y', 72 + ending.selectedIndex * 30);
                note.parentNode.nextElementSibling.textContent = ending.value;
            }
            phrase.querySelector('output').value = [ending.value, ending.value, 'G4'].join(' · ');
        };
        ending.onchange();
        const beat = get('beat'),
            shape = get('shape');
        const x = (b) => 56 + b * 58;
        const amount = (b) => (b <= 4 ? 0 : b >= 6 ? 1 : curves[shape.value]((b - 4) / 2));
        const y = (b) => 164 - 84 * amount(b);
        const seek = animate(
            get('bend'),
            4800,
            (fraction) => {
                const b = fraction * 8;
                beat.value = b;
                get('pitch').setAttribute('cx', x(b));
                get('pitch').setAttribute('cy', y(b));
                get('needle').setAttribute('transform', `translate(${x(b)} 0)`);
                get('reading').value =
                    `${b.toFixed(2)} ${tr('박', 'beats')} · ${(amount(b) * 4).toFixed(2)} ${tr('반음', 'semitones')}`;
            },
            beat.value / 8,
        );
        beat.oninput = () => seek(beat.value / 8);
        shape.onchange = () => {
            const path =
                shape.value === 'Jump'
                    ? `H${x(6)}V80`
                    : Array.from({ length: 121 }, (_, i) => {
                          const b = 4 + i / 60;
                          return `L${x(b)} ${y(b)}`;
                      }).join('');
            get('curve').setAttribute('d', `M56 164H${x(4)}${path}H520`);
            seek(beat.value / 8);
        };
        shape.onchange();
        const dots = [...get('route').querySelectorAll('circle')].map((dot) => {
            const path = get(dot.dataset.path);
            const centers = dot.dataset.path === 'wet' ? [80, 202, 355, 480] : [80, 276, 480];
            return { dot, path, centers, length: path.getTotalLength() };
        });
        animate(
            get('route'),
            3400,
            (t) => {
                for (const { dot, path, centers, length } of dots) {
                    const p = path.getPointAtLength(t * length);
                    // 점이 상자 안의 글자를 덮지 않게 통과 중에는 숨긴다.
                    dot.setAttribute('opacity', Number(centers.every((cx) => Math.abs(p.x - cx) > 50)));
                    dot.setAttribute('cx', p.x);
                    dot.setAttribute('cy', p.y);
                }
            },
            0,
        );
        get('send').onchange = (e) => {
            get('send-path').setAttribute('opacity', e.target.checked ? 1 : 0.18);
            get('route').querySelector('[data-path=wet]').style.visibility = e.target.checked
                ? 'visible'
                : 'hidden';
        };

        const captions = [
            tr('녹음 직후입니다. G4는 2박에서 시작합니다.', 'Just recorded. G4 starts at beat 2.'),
            tr(
                'G4를 2.5박으로 옮겼습니다. 여기서 새로 편집하면 가지가 생깁니다.',
                'G4 moved to beat 2.5. A new edit here creates a branch.',
            ),
            tr(
                'A에서 G4를 한 박으로 늘렸습니다. 이동을 눌러 분기점으로 돌아가세요.',
                'A extends G4 to one beat. Select Move to return to the fork.',
            ),
            tr(
                'B에서는 길이를 그대로 두고 E4로 내렸습니다. A를 눌러 두 결과를 비교하세요.',
                'B lowers G4 to E4 and retains the original duration. Choose A to compare.',
            ),
        ];
        const branch = get('branch');
        const buttons = branch.querySelectorAll('button');
        function select(index) {
            branch.querySelectorAll('circle').forEach((dot, i) => {
                dot.setAttribute('fill', i === index ? '#ffbf86' : '#87ad99');
                dot.setAttribute('r', i === index ? 16 : 10);
                buttons[i].setAttribute('aria-pressed', i === index);
            });
            branch.querySelector('p').textContent = captions[index];
        }
        buttons.forEach((button, i) => (button.onclick = () => select(i)));
        select(2);
    }
    return { chapters, illustration, bind, curves };
})();
