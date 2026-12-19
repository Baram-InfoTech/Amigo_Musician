// 같은 장면을 매뉴얼과 실습에서 공유한다. 좌표는 원본 화면(1230×800) 기준이다.
// 언어를 전환한 뒤에도 같은 단계에서 다시 그릴 수 있도록 번역은 표시 시점에 한다.
const Screens = (() => {
    const { tr } = Guide;
    // 본문을 다시 그려도 복잡한 SVG를 파싱하지 않고 처음 읽은 노드를 재사용한다.
    const images = new Map(Array.from([...document.querySelectorAll('svg[data-screen]'),
        ...document.getElementById('extra').content.querySelectorAll('svg[data-screen]')],
        image => [image.dataset.screen, image]));
    const chapters = {
        workspace: 'file', instrument: 'keys', input: 'zones', song: 'song',
        perform: 'channel', edit: 'length', score: 'score', mix: 'mix', space: 'space',
        save: 'save', export: 'export',
    };
    const steps = ['file', 'keys', 'channel', 'armed', 'edit', 'length', 'save', 'export'];
    const scenes = {
        file: [
            [78, 52, '빈 곡으로 시작할 때만 새 곡을 누릅니다. 실습에서는 바로 아래 메뉴로 이동하세요.', 'New song starts with a blank score. For this exercise use the next item down.'],
            [287, 85, '곡 열기 / 가져오기…에서 내장형 first-light.amm을 엽니다.', 'Open the self-contained first-light.amm via Open song / Import.'],
            [323, 175, '왼쪽 악기 목록에 Bell keys가 보이면 준비가 끝났습니다.', 'Look for Bell keys in the instrument list on the left.'],
        ],
        keys: [
            [498, 547, 'Q의 기준음을 C4로 맞추세요. 숫자 입력을 마쳤다면 입력칸 밖을 클릭합니다.', 'Set Q to C4. Click outside any text field before playing.'],
            [767, 665, 'C4에서 흰 건반을 하나씩 건너뛰면 E4와 G4입니다. 키보드에서는 Q → E → T입니다.', 'Starting at C4, skip alternate white keys for E4 and G4. Use Q → E → T.'],
            [652, 319, '음이 들릴 때 파형 위를 지나는 세로선으로 재생 위치를 확인하세요.', 'As the note sounds, follow the vertical playhead across the waveform.'],
        ],
        channel: [
            [106, 440, '채널을 한 번만 추가합니다. 이미 02가 있으면 그 행을 선택하세요.', 'Add one channel. If 02 already exists, select its row.'],
            [106, 527, '02에도 Bell keys를 배정합니다. 별도의 악기를 복제할 필요가 없습니다.', 'Assign Bell keys to 02. Both channels can share this instrument.'],
            [1000, 342, '오른쪽 빈 레인이 녹음 대상입니다. 왼쪽 Melody의 음표는 그대로 둡니다.', 'Record in the empty lane on the right. Leave the Melody notes on the left intact.'],
        ],
        armed: [
            [915, 139, '시작 박을 0으로 돌립니다. 세로▲에서는 다음 박이 아래에, 세로▼에서는 위에 있습니다.', 'Return to beat 0. The next beat is below in Vertical ▲ and above in Vertical ▼.'],
            [921, 63, '스냅을 켜고 한 박마다 짧게 한 음씩 누를 준비를 하세요.', 'Enable snap and prepare to play a short note on each beat.'],
            [311, 43, '녹음을 누른 뒤 Q로 시작하세요. E, T까지 연주하고 정지하면 02에 세 음이 남습니다.', 'Arm recording, start with Q, then play E and T. Stop and look for three notes on 02.'],
        ],
        edit: [
            [529, 416, '02의 마지막 G4를 선택합니다. 몸통은 위치, 끝은 길이를 바꿉니다.', 'Select the last G4 on 02. Drag its body for timing or the end for length.'],
            [385, 707, '시작 칸에 2.5를 입력합니다. 녹음이 조금 늦었어도 같은 값으로 맞춥니다.', 'Enter 2.5 for the start, even if the recorded attack was a little late.'],
            [514, 707, '길이에 1을 입력합니다. 다음 단계의 완성 화면과 비교하세요.', 'Enter 1 for length. Compare with the finished take in the next step.'],
        ],
        length: [
            [604, 417, 'G4의 끝이 3.5박입니다. 시작 2.5박에 길이 1박을 더한 값입니다.', 'G4 ends at beat 3.5, one beat after its new start at 2.5.'],
            [1132, 235, '오른쪽 기록에서 밝은 점이 현재 상태입니다. 다른 점으로 이동했다면 편집한 상태로 돌아오세요.', 'The bright history node marks the current edit. If you tried another node, return to this take.'],
            [130, 55, '파일 → 다른 이름으로 저장…을 사용해 연습 원본을 보존합니다.', 'Choose File → Save as to keep the original practice song.'],
        ],
        save: [
            [78, 233, '먼저 my-first-take.amm에 곡을 저장합니다.', 'First save the song as my-first-take.amm.'],
            [78, 175, '악보 편집 기록은 같은 폴더에 my-first-take.amr로 저장합니다.', 'Save the score history as my-first-take.amr in the same folder.'],
            [294, 266, '일반 음악 플레이어에서 들으려면 오디오 내보내기로 이동하세요.', 'Use audio export for playback in a general music player.'],
        ],
        export: [
            [246, 331, 'WAV와 스테레오를 선택합니다. 다시 편집할 AMM도 보관하세요.', 'Choose stereo WAV. Keep the AMM for future edits.'],
            [148, 555, '선택 구간의 시작은 0, 끝은 4입니다. 3.5박에 끝나는 G4까지 포함됩니다.', 'Set the range from 0 to 4. This includes all of G4 through beat 3.5.'],
            [364, 597, '두 채널을 함께 들으려면 전체 믹스를 고르고 내보내기를 누릅니다.', 'Choose the full mix for both channels together, then export.'],
        ],
        song: [
            [320, 174, '곡 제목과 작곡가를 적습니다. 파일 이름과 곡 제목은 따로 관리됩니다.', 'Enter title and composer. The title is independent of the file name.'],
            [129, 421, '시작 명령은 모두 0박입니다. 손잡이를 끌어 실행 순서를 정합니다.', 'All initial commands run at beat zero. Drag their handles to reorder them.'],
            [118, 524, '가사 행의 시간에 8을, 본문에 <8>달<8.5>빛을 입력하면 곡 템포에 따라 시각으로 바뀝니다.', 'Enter 8 for the line and <8>moon<8.5>light for the words to convert beats using the tempo map.'],
        ],
        zones: [
            [181, 221, '입력 장치 → 영역 편집에서 Q줄과 Z줄을 나누면 두 손에 다른 악기를 지정할 수 있습니다.', 'In Input devices → Edit zones, split the Q and Z rows to play different parts with each hand.'],
            [269, 287, '연주 대상을 채널로 지정하면 목록의 선택을 바꿔도 그 채널에 녹음됩니다.', 'Target a specific channel to keep recording there when the selected row changes.'],
            [173, 773, '색이 칠해진 범위를 확인하고 적용하세요. 전체 배정 악기에서 각 줄의 눌림을 비교합니다.', 'Check the highlighted keys and apply. Watch both rows in the all-assigned view.'],
        ],
        score: [
            [177, 135, '악보로 옮길 채널을 선택합니다.', 'Select the channel to notate.'],
            [646, 310, 'A4 미리보기에서 쉼표와 마디 경계를 확인합니다. 필요한 수정은 기록 모드에서 합니다.', 'Check rests and bar lines on the A4 preview. Refine the timing in Edit.'],
            [230, 164, 'PDF를 저장하고 같은 페이지의 첫 마디를 비교하세요.', 'Save a PDF and compare the first bar on the same page.'],
        ],
        mix: [
            [211, 411, '두 번째 채널의 볼륨을 선택합니다. 같은 악기로도 다른 강약을 만들 수 있습니다.', 'Choose volume for channel 02. The shared instrument can still have an independent level.'],
            [395, 412, 'Linear로 두 점을 연결해 보세요. Jump로 바꿔 즉시 바뀌는 소리와 비교합니다.', 'Connect points with Linear. Compare the result with an instant change using Jump.'],
            [559, 449, '가운데 점을 올리고 양 끝을 낮춘 뒤 같은 네 박을 다시 듣습니다.', 'Raise the middle point, lower the ends and listen to the same four beats again.'],
        ],
        space: [
            [846, 329, '청자를 기준으로 왼쪽과 오른쪽을 판단합니다.', 'Use the listener as the reference for left and right.'],
            [648, 279, '두 채널을 좌우로 나눈 뒤 한쪽씩 음소거해 위치를 확인하세요.', 'Separate the channels, then mute one at a time to identify each position.'],
            [408, 546, '높이는 따로 조절합니다. 최종 출력 방식에서도 다시 들어 보세요.', 'Adjust height separately and listen again in the intended output layout.'],
        ],
    };

    function caption(text) {
        // 가사의 <8> 같은 박자 표기도 예시 그대로 표시한다.
        return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    }

    function figure(name) {
        const pins = scenes[name];
        if (!pins) return '';
        const zoom = tr('화면 확대', 'Enlarge screenshot');
        return `<figure class="shot" data-shot="${name}">
            <button type="button" class="shot-image" aria-haspopup="dialog" aria-label="${zoom}">
            ${pins.map(([x,y], i) => `<span aria-hidden="true" style="left:${100*x/1230}%;top:${100*y/800}%">${i+1}</span>`).join('')}</button>
            <figcaption><button type="button" aria-haspopup="dialog">${zoom} ↗</button>
            <ol>${pins.map(([, , ko, en]) => `<li>${caption(tr(ko, en))}</li>`).join('')}</ol>
            ${Guide.comparison(...pins.map(([, , ko, en], i) => (i + 1) + '. ' + Guide.english(ko, en)))}</figcaption></figure>`;
    }

    // 한국어 원본의 글자 너비와 실제 슬롯 너비가 다른 곳만 별도로 기록한다.
    // 좌표는 확대 배율이나 웹폰트의 로딩 순서와 관계없이 1230×800 기준이다.
    const slots = {
        '배치 편집': 180, '공간 설정': 76, '오디오 연결됨': 84, '곡 열림': 51,
        '첫 음 대기': 180, '클릭 한 박의 분할': 200, '00   곡 제어': 70,
        '키보드 1 · 대표': 176, 'MIDI 1 · 대표': 176, '채널 이름': 147,
        '채널 1': 125, '02   채널 1': 114, '재생 위치 따라가기': 109, '곡 제어': 150,
        '음표 편집': 57, '등록된 가사가 없습니다.': 320, '스텝 입력 · 화음 · 선택 음표 변환': 345,
        '오디오 내보내기': 320, '형식': 72, '정밀도': 72, '채널': 72, '범위': 72,
        '박 위치': 72, '출력': 72, '선택한 박 범위를 반복·점프 없이 한 번 저장합니다.': 350,
        '음소거·솔로와 마스터 효과, 메인 볼륨 100%를 적용합니다.': 350,
        '파형 처리 · 반복과 기준음 분석': 480, '악기 효과 · 매크로': 224,
        '엔벨로프 · 필터 · 변조': 224, '재생 설정': 190, '음량과 엔벨로프': 190,
        '샘플 맵 · 음역과 강약': 400, '새 곡': 129, '곡 열기 / 가져오기…': 130,
        '자동 복구본 열기': 116, '저장': 129, '악보 편집 기록 저장…': 130,
        '오디오 내보내기…': 130, '악기 이름': 155, '01  Melody  출력': 107,
        '기본 체인 다음에 위에서 아래로 적용': 560, '악기 · Bell keys': 250,
        '곡 이름': 210, '작곡가': 210, '곡 설명': 210, '시작 곡 제어': 345,
        '0박에서 위에서 아래 순서로 실행합니다.': 880, '종류': 100,
        '입력값': 210, '시간 / 박': 130, '청자': 44, '앞': 100, '뒤': 100,
        '02   채널 1 · Bell keys': 236, '연주 영역': 340, '장치 별명': 95,
        '기본 입력': 130, '기본 키보드': 200, '개별 키': 49, '출력 지정': 185,
        '클릭 또는 드래그로 키를 추가·제외합니다. 영역을 겹치면 함께 울립니다.': 555,
    };
    const originals = new WeakMap();
    function localize(image) {
        // DOM을 여러 번 재사용해도 번역문을 다음 번역의 키로 삼지 않는다.
        if (!originals.has(image)) {
            const title = image.querySelector('title');
            const rows = [];
            for (const node of image.querySelectorAll('text')) {
                const key = node.textContent;
                if (!/[가-힣]/.test(key) && !handbook.figures[key]) continue;
                const width = Number(node.getAttribute('textLength'));
                const size = Number(node.getAttribute('font-size'));
                // 왼쪽 모드 탭과 상단 마스터 볼륨에는 글자 옆의 여백도 활용한다.
                const x = Number(node.getAttribute('x'));
                const master = key === '메인 볼륨' && x > 900;
                const room = Number(node.dataset.slot) || (x < 50 && key !== '오디오 연결됨' ? 51 :
                    master ? 140 : slots[key] ?? (width ? width + 3 : 24));
                rows.push({node, key, size, width, room, master, x});
            }
            originals.set(image, {title, name: title.textContent.split(' · ')[0], rows});
        }
        const {title, name, rows} = originals.get(image);
        const lang = document.documentElement.lang;
        if (image.getAttribute('lang') === lang) return;
        image.setAttribute('lang', lang);
        title.textContent = Guide.figureLabel(name);
        const rtl = document.documentElement.dir === 'rtl';
        for (const {node, key, size, width, master, x} of rows) {
            node.textContent = Guide.figureLabel(key);
            node.setAttribute('font-size', size);
            node.removeAttribute('textLength');
            // 읽기 방향을 바꿔도 정렬 기준은 캡처에 그려진 버튼의 왼쪽 끝이다.
            node.setAttribute('direction', rtl ? 'rtl' : 'ltr');
            if (master) node.setAttribute('x', x + width);
            if (width) node.setAttribute('text-anchor', rtl !== master ? 'end' : 'start');
            if (lang === 'ko' && width) node.setAttribute('textLength', width);
        }
        return lang === 'ko' ? [] : rows;
    }

    // 모든 문구를 먼저 측정해 속성 변경 때마다 브라우저가 배치를 재계산하지 않게 한다.
    function fitLabels(rows) {
        const widths = rows.map(({node}) => node.getComputedTextLength());
        rows.forEach(({node, size, room}, i) => {
            const scale = Math.min(1, room / Math.max(1, widths[i]));
            node.setAttribute('font-size', size * Math.max(.78, Math.sqrt(scale)));
            node.setAttribute('lengthAdjust', 'spacingAndGlyphs');
            node.setAttribute('textLength', Math.min(room, widths[i]) || room);
        });
    }

    function enlarge(image) {
        const dialog = document.createElement('dialog');
        dialog.className = 'shot-zoom';
        dialog.setAttribute('aria-label', image.querySelector('title').textContent);
        const toolbar = document.createElement('div');
        const pins = document.createElement('button');
        pins.type = 'button';
        pins.textContent = Guide.word('번호') + ' ①②③';
        pins.setAttribute('aria-pressed', 'true');
        const close = document.createElement('button');
        close.type = 'button';
        close.textContent = tr('닫기 ×', 'Close ×');
        close.onclick = () => dialog.close();
        toolbar.append(pins, close);

        // 이미 번역과 폭 조정이 끝난 그림과 번호를 같이 복제한다. 확대 중에는
        // 뷰박스 좌표를 다시 계산하지 않고, 캔버스의 표시 배율만 바꾼다.
        const viewport = document.createElement('div');
        viewport.className = 'shot-viewport';
        const canvas = image.parentElement.cloneNode(true);
        canvas.removeAttribute('aria-haspopup');
        canvas.setAttribute('aria-label', tr('확대 전환', 'Toggle zoom'));
        canvas.setAttribute('aria-pressed', 'false');
        canvas.querySelector('svg').removeAttribute('data-screen');
        for (const layer of canvas.querySelectorAll('[id]')) layer.removeAttribute('id');
        pins.onclick = () => {
            const hidden = canvas.classList.toggle('hide-pins');
            pins.setAttribute('aria-pressed', String(!hidden));
        };
        canvas.onclick = event => {
            const box = canvas.getBoundingClientRect();
            const zoom = canvas.getAttribute('aria-pressed') === 'false';
            canvas.setAttribute('aria-pressed', String(zoom));
            if (!zoom) return;
            // 확대를 누른 지점이 보이도록 맞춘다. 키보드로 열면 중앙을 기준으로 한다.
            const x = event.detail ? (event.clientX - box.left) / box.width : 0.5;
            const y = event.detail ? (event.clientY - box.top) / box.height : 0.5;
            viewport.scrollLeft = x * canvas.offsetWidth - viewport.clientWidth / 2;
            viewport.scrollTop = y * canvas.offsetHeight - viewport.clientHeight / 2;
        };
        viewport.append(canvas);
        dialog.append(toolbar, viewport);
        dialog.onclick = event => { if (event.target === dialog) dialog.close(); };
        dialog.onclose = () => dialog.remove();
        document.body.append(dialog);
        dialog.showModal();
    }

    function attach(root) {
        const rows = [];
        for (const shot of root.querySelectorAll('[data-shot]')) {
            const image = images.get(shot.dataset.shot);
            shot.querySelector('.shot-image').prepend(image);
            rows.push(...(localize(image) ?? []));
            for (const button of shot.querySelectorAll('button')) button.onclick = () => enlarge(image);
        }
        for (const node of root.querySelectorAll('text[data-room]')) {
            node.setAttribute('direction', document.documentElement.dir || 'ltr');
            rows.push({node, size: parseFloat(getComputedStyle(node).fontSize), room: Number(node.dataset.room)});
        }
        fitLabels(rows);
    }

    function editGraph() {
        const label = tr('G4의 시작을 2박에서 2.5박으로 옮긴 뒤 길이를 1박으로 늘립니다.',
            'Move G4 from beat 2 to 2.5, then extend its length to one beat.');
        return `<svg class="beat-demo" viewBox="0 0 400 90" role="img" aria-label="${label}">
            ${[0,1,2,3,4].map(n => `<path d="M${32+n*84} 26v52" stroke="#bacbbc"/><text x="${32+n*84}" y="19">${n}</text>`).join('')}
            <path d="M32 52H368" stroke="#bacbbc"/>
            <rect x="32" y="38" width="42" height="28" rx="5"/><rect x="116" y="38" width="42" height="28" rx="5"/>
            <rect x="200" y="38" width="21" height="28" rx="5" opacity=".25"/>
            <rect class="beat-g" x="242" y="38" width="84" height="28" rx="5"/>
            <g class="beat-label"><text x="53" y="57">C4</text><text x="137" y="57">E4</text><text class="beat-t" x="255" y="57">G4</text></g>
        </svg>`;
    }
    return {
        attach,
        chapter: id => figure(chapters[id]) + (id === 'edit' ? editGraph() : ''),
        lesson: i => figure(steps[i]) + (i === 4 ? editGraph() : ''),
    };
})();
