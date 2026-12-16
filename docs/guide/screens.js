// 같은 장면을 매뉴얼과 실습에서 공유한다. 좌표는 원본 화면(1230×800) 기준이다.
// 언어를 전환한 뒤에도 같은 단계에서 다시 그릴 수 있도록 번역은 표시 시점에 한다.
const Screens = (() => {
    const { tr } = Guide;
    // 본문을 다시 그려도 복잡한 SVG를 파싱하지 않고 처음 읽은 노드를 재사용한다.
    const images = new Map(Array.from(document.querySelectorAll('svg[data-screen]'),
        image => [image.dataset.screen, image]));
    const chapters = {
        workspace: 'file', instrument: 'keys', input: 'zones', song: 'song',
        perform: 'channel', edit: 'length', score: 'score', mix: 'mix', space: 'space',
        save: 'save', export: 'export',
    };
    const steps = ['file', 'keys', 'channel', 'armed', 'edit', 'length', 'save', 'export'];
    const scenes = {
        file: [
            [142, 53, '빈 곡으로 시작할 때만 새 곡을 누릅니다. 실습에서는 바로 아래 메뉴로 이동하세요.', 'New song starts with a blank score. For this exercise use the next item down.'],
            [181, 84, '곡 열기 / 가져오기…에서 내장형 first-light.amm을 엽니다.', 'Open the self-contained first-light.amm via Open song / Import.'],
            [233, 142, '왼쪽 악기 목록에 Bell keys가 보이면 준비가 끝났습니다.', 'Look for Bell keys in the instrument list on the left.'],
        ],
        keys: [
            [501, 580, 'Q의 기준음을 C4로 맞추세요. 숫자 입력을 마쳤다면 입력칸 밖을 클릭합니다.', 'Set Q to C4. Click outside any text field before playing.'],
            [561, 722, 'C4에서 흰 건반을 하나씩 건너뛰면 E4와 G4입니다. 키보드에서는 Q → E → T입니다.', 'Starting at C4, skip alternate white keys for E4 and G4. Use Q → E → T.'],
            [632, 320, '음이 들릴 때 파형 위를 지나는 세로선으로 재생 위치를 확인하세요.', 'As the note sounds, follow the vertical playhead across the waveform.'],
        ],
        channel: [
            [170, 462, '채널을 한 번만 추가합니다. 이미 02가 있으면 그 행을 선택하세요.', 'Add one channel. If 02 already exists, select its row.'],
            [178, 543, '02에도 Bell keys를 배정합니다. 별도의 악기를 복제할 필요가 없습니다.', 'Assign Bell keys to 02. Both channels can share this instrument.'],
            [790, 401, '오른쪽 빈 레인이 녹음 대상입니다. 왼쪽 Melody의 음표는 그대로 둡니다.', 'Record in the empty lane on the right. Leave the Melody notes on the left intact.'],
        ],
        armed: [
            [915, 177, '시작 박을 0으로 돌립니다. 시간축이 세로라면 위에서 아래로 진행됩니다.', 'Return to beat 0. In vertical view time runs down the screen.'],
            [338, 89, '스냅을 켜고 한 박마다 짧게 한 음씩 누를 준비를 하세요.', 'Enable snap and prepare to play a short note on each beat.'],
            [443, 59, '녹음을 누른 뒤 Q로 시작하세요. E, T까지 연주하고 정지하면 02에 세 음이 남습니다.', 'Arm recording, start with Q, then play E and T. Stop and look for three notes on 02.'],
        ],
        edit: [
            [514, 363, '02의 마지막 G4를 선택합니다. 몸통은 위치, 끝은 길이를 바꿉니다.', 'Select the last G4 on 02. Drag its body for timing or the end for length.'],
            [388, 699, '시작 칸에 2.5를 입력합니다. 녹음이 조금 늦었어도 같은 값으로 맞춥니다.', 'Enter 2.5 for the start, even if the recorded attack was a little late.'],
            [479, 699, '길이에 1을 입력합니다. 다음 단계의 완성 화면과 비교하세요.', 'Enter 1 for length. Compare with the finished take in the next step.'],
        ],
        length: [
            [545, 363, 'G4의 끝이 3.5박입니다. 시작 2.5박에 길이 1박을 더한 값입니다.', 'G4 ends at beat 3.5, one beat after its new start at 2.5.'],
            [1105, 276, '오른쪽 기록에서 밝은 점이 현재 상태입니다. 다른 점으로 이동했다면 편집한 상태로 돌아오세요.', 'The bright history node marks the current edit. If you tried another node, return to this take.'],
            [130, 19, '파일 → 다른 이름으로 저장…을 사용해 연습 원본을 보존합니다.', 'Choose File → Save as to keep the original practice song.'],
        ],
        save: [
            [178, 239, '먼저 my-first-take.amm에 곡을 저장합니다.', 'First save the song as my-first-take.amm.'],
            [181, 177, '악보 편집 기록은 같은 폴더에 my-first-take.amr로 저장합니다.', 'Save the score history as my-first-take.amr in the same folder.'],
            [181, 268, '일반 음악 플레이어에서 들으려면 오디오 내보내기로 이동하세요.', 'Use audio export for playback in a general music player.'],
        ],
        export: [
            [307, 339, 'WAV와 스테레오를 선택합니다. 다시 편집할 AMM도 보관하세요.', 'Choose stereo WAV. Keep the AMM for future edits.'],
            [385, 525, '선택 구간의 시작은 0, 끝은 4입니다. 3.5박에 끝나는 G4까지 포함됩니다.', 'Set the range from 0 to 4. This includes all of G4 through beat 3.5.'],
            [327, 561, '두 채널을 함께 들으려면 전체 믹스를 고르고 내보내기를 누릅니다.', 'Choose the full mix for both channels together, then export.'],
        ],
        song: [
            [461, 156, '곡 제목과 작곡가를 적습니다. 파일 이름과 곡 제목은 따로 관리됩니다.', 'Enter title and composer. The title is independent of the file name.'],
            [277, 444, '시작 명령은 모두 0박입니다. 손잡이를 끌어 실행 순서를 정합니다.', 'All initial commands run at beat zero. Drag their handles to reorder them.'],
            [230, 546, '가사 행의 시간에 8을, 본문에 &lt;8&gt;달&lt;8.5&gt;빛을 입력하면 곡 템포에 따라 시각으로 바뀝니다.', 'Enter 8 for the line and &lt;8&gt;moon&lt;8.5&gt;light for the words to convert beats using the tempo map.'],
        ],
        zones: [
            [263, 309, '입력 장치 → 영역 편집에서 Q줄과 Z줄을 나누면 두 손에 다른 악기를 지정할 수 있습니다.', 'In Input devices → Edit zones, split the Q and Z rows to play different parts with each hand.'],
            [414, 372, '연주 대상을 채널로 지정하면 목록의 선택을 바꿔도 그 채널에 녹음됩니다.', 'Target a specific channel to keep recording there when the selected row changes.'],
            [431, 582, '색이 칠해진 범위를 확인하고 적용하세요. 전체 배정 악기에서 각 줄의 눌림을 비교합니다.', 'Check the highlighted keys and apply. Watch both rows in the all-assigned view.'],
        ],
        score: [
            [330, 145, '악보로 옮길 채널을 선택합니다.', 'Select the channel to notate.'],
            [665, 420, 'A4 미리보기에서 쉼표와 마디 경계를 확인합니다. 필요한 수정은 기록 모드에서 합니다.', 'Check rests and bar lines on the A4 preview. Refine the timing in Edit.'],
            [319, 176, 'PDF를 저장하고 같은 페이지의 첫 마디를 비교하세요.', 'Save a PDF and compare the first bar on the same page.'],
        ],
        mix: [
            [224, 344, '두 번째 채널의 볼륨을 선택합니다. 같은 악기로도 다른 강약을 만들 수 있습니다.', 'Choose volume for channel 02. The shared instrument can still have an independent level.'],
            [392, 344, 'Linear로 두 점을 연결해 보세요. Jump로 바꿔 즉시 바뀌는 소리와 비교합니다.', 'Connect points with Linear. Compare the result with an instant change using Jump.'],
            [525, 389, '가운데 점을 올리고 양 끝을 낮춘 뒤 같은 네 박을 다시 듣습니다.', 'Raise the middle point, lower the ends and listen to the same four beats again.'],
        ],
        space: [
            [830, 324, '청자를 기준으로 왼쪽과 오른쪽을 판단합니다.', 'Use the listener as the reference for left and right.'],
            [671, 287, '두 채널을 좌우로 나눈 뒤 한쪽씩 음소거해 위치를 확인하세요.', 'Separate the channels, then mute one at a time to identify each position.'],
            [595, 535, '높이는 따로 조절합니다. 최종 출력 방식에서도 다시 들어 보세요.', 'Adjust height separately and listen again in the intended output layout.'],
        ],
    };

    function figure(name) {
        const pins = scenes[name];
        if (!pins) return '';
        const zoom = tr('화면 확대', 'Enlarge screenshot');
        return `<figure class="shot" data-shot="${name}">
            <button type="button" class="shot-image" aria-haspopup="dialog" aria-label="${zoom}">
            ${pins.map(([x,y], i) => `<span aria-hidden="true" style="left:${100*x/1230}%;top:${100*y/800}%">${i+1}</span>`).join('')}</button>
            <figcaption><button type="button" aria-haspopup="dialog">${zoom} ↗</button>
            <ol>${pins.map(([, , ko,en]) => `<li>${tr(ko,en)}</li>`).join('')}</ol></figcaption></figure>`;
    }

    function enlarge(image) {
        // 새 창을 열지 않고 같은 문서의 웹폰트를 그대로 사용한다.
        const dialog = document.createElement('dialog');
        dialog.className = 'shot-zoom';
        dialog.setAttribute('aria-label', image.querySelector('title').textContent);
        const close = document.createElement('button');
        close.type = 'button';
        close.textContent = tr('닫기 ×', 'Close ×');
        close.onclick = () => dialog.close();

        const canvas = document.createElement('button');
        canvas.type = 'button';
        canvas.setAttribute('aria-label', tr('확대 전환', 'Toggle zoom'));
        canvas.setAttribute('aria-pressed', 'false');
        const copy = image.cloneNode(true);
        copy.removeAttribute('data-screen');
        for (const layer of copy.querySelectorAll('[id]')) layer.removeAttribute('id');
        canvas.append(copy);
        canvas.onclick = () => {
            const zoomed = canvas.getAttribute('aria-pressed') === 'true';
            canvas.setAttribute('aria-pressed', String(!zoomed));
        };
        dialog.append(close, canvas);
        dialog.onclick = event => { if (event.target === dialog) dialog.close(); };
        dialog.onclose = () => dialog.remove();
        document.body.append(dialog);
        dialog.showModal();
    }

    function attach(root) {
        for (const shot of root.querySelectorAll('[data-shot]')) {
            const image = images.get(shot.dataset.shot);
            shot.querySelector('.shot-image').prepend(image);
            for (const button of shot.querySelectorAll('button')) button.onclick = () => enlarge(image);
        }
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
