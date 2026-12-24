// 각 항목은 같은 위치에 한국어와 영어를 두어 메뉴 경로와 절차를 함께 갱신한다.
(() => {
    if (document.body.dataset.page !== "manual") return;
    const { tr, link, icon, start, sample } = Guide;
    function waveform(x, y, width, height) {
        const bars = [];
        for (let i = 0; i < 96; i++) {
            const t = i / 95;
            const amplitude =
                height *
                (0.08 + 0.92 * Math.sin(Math.PI * t) ** 0.65) *
                (0.24 + 0.76 * Math.abs(Math.sin(i * 1.47) * Math.cos(i * 0.21)));
            const px = (x + t * width).toFixed(1);
            bars.push(`M${px} ${(y - amplitude).toFixed(1)}v${(2 * amplitude).toFixed(1)}`);
        }
        return bars.join(' ');
    }
    function heroArt() {
        const grid = Array.from({ length: 13 }, (_, i) => `M${30 + i * 30} 30v166`).join(' ');
        const notes = [0, 4, 7, 12, 11, 7, 4, 0]
            .map(
                (n, i) =>
                    `<rect x="${31 + i * 45}" y="${171 - n * 3}" width="32" height="8" rx="2" fill="${i === 3 ? '#f7bf88' : '#a5dec1'}"/>`,
            )
            .join('');
        return `<svg class="heroart" viewBox="0 0 420 216" role="img" aria-label="${tr('벨 음색의 파형과 First Light의 여덟 음표', 'A bell waveform and the eight notes of First Light')}">
    <rect width="420" height="216" rx="14" fill="#102f2c"/><path d="${grid} M30 56h360m-360 43h360m-360 29h360m-360 23h360m-360 24h360" fill="none" stroke="#284842"/>
    <path d="${waveform(30, 69, 360, 33)}" stroke="#abebbb" stroke-width="2.4"/>${notes}
    <path d="M166 23v166" stroke="#ffc98d"/><path d="m161 22 5 7 5-7" fill="#ffc98d"/>
    <g fill="#c0d9cc" font-family="monospace" font-size="10"><text x="30" y="18">BELL KEYS</text><text x="30" y="205">C4</text><text x="345" y="205">MELODY</text></g></svg>`;
    }
    function loopDiagram() {
        return `<svg class="loop-diagram" viewBox="0 0 500 115" role="img" aria-label="${tr('시작 구간에서 반복으로 진입해 키를 놓으면 끝 구간을 재생', 'The attack leads into a held loop and key release plays the tail')}">
    <rect width="500" height="115" rx="10" fill="#173a32"/><rect x="164" y="12" width="181" height="86" rx="4" fill="#315848"/>
    <path d="${waveform(18, 51, 464, 25)}" stroke="#bdedc9" stroke-width="2.5"/>
    <path d="M164 10v90m181-90v90" stroke="#ffc98c" stroke-dasharray="4 3"/>
    <g fill="#e5f2e9" font-size="13" text-anchor="middle"><text x="84" y="94" data-room="152">${tr('시작', 'Attack')}</text><text x="254" y="94" data-room="152">${Guide.figureLabel('키 유지 · 반복')}</text><text x="416" y="94" data-room="152">${Guide.figureLabel('키 놓음 · 끝')}</text></g></svg>`;
    }
    function keys() {
        const row = (letters, blacks, y, first) => {
            const white = letters
                .map(
                    (k, i) =>
                        `<rect x="${12 + i * 44}" y="${y}" width="42" height="59" rx="3" fill="#f3f1e8"/><text x="${33 + i * 44}" y="${y + 49}" fill="#173e35">${k}</text>`,
                )
                .join('');
            const black = blacks
                .map(
                    ([i, k]) =>
                        `<rect x="${41 + i * 44}" y="${y}" width="27" height="33" rx="2" fill="#233f3a"/><text x="${54 + i * 44}" y="${y + 23}" fill="white">${k}</text>`,
                )
                .join('');
            return white + black + `<text x="475" y="${y + 38}" fill="#c9e1d1">${first}</text>`;
        };
        return `<svg viewBox="0 0 510 151" class="keymap" role="img" aria-label="${tr('기본 건반 단축키. 윗줄은 Q에서 C4, 아랫줄은 Z에서 C3로 시작합니다.', 'Default keyboard mapping. Q starts at C4 and Z at C3.')}"><g font-size="15" font-family="monospace" text-anchor="middle">${row(
            [...'QWERTYUIOP'],
            [
                [0, '2'],
                [1, '3'],
                [3, '5'],
                [4, '6'],
                [5, '7'],
                [7, '9'],
                [8, '0'],
            ],
            10,
            'C4',
        )}${row(
            [...'ZXCVBNM'],
            [
                [0, 'S'],
                [1, 'D'],
                [3, 'G'],
                [4, 'H'],
                [5, 'J'],
            ],
            82,
            'C3',
        )}</g></svg>`;
    }
    function chapters() {
        // 전체 설명을 먼저 읽고 필요할 때에만 간단한 조작 목록을 펼친다.
        const item = (a, b, c, d) => [tr(a, b), tr(c, d), Guide.localized && Steps.detail(a), c];
        return [
            [
                'workspace',
                'folder',
                tr('시작과 작업 공간', 'Start and workspace'),
                [
                    item(
                        '새 곡 만들기',
                        'Start a new song',
                        '파일 → 새 곡을 선택하면 악기 모드에서 피아노, 베이스, 플루트, 드럼의 네 채널로 시작합니다. 현재 곡에 저장하지 않은 변경이 있다면 편집 계속을 눌러 돌아가서 먼저 저장하세요. 새 곡은 곡 정보에서 이름을 정한 뒤 파일 → 저장으로 저장 위치를 선택합니다.',
                        'Choose File → New song (파일 → 새 곡) to start in Instrument mode with piano, bass, flute and drum channels. To keep unsaved edits, choose Continue editing and save the current song first. Name the new song in Song information, then choose File → Save to select its location.',
                    ),
                    item(
                        '곡 열기',
                        'Open a song',
                        'Linux 또는 Windows에서 아미고 뮤지션을 엽니다. 파일 → 곡 열기 / 가져오기…에서 AMM을 선택하거나 창에 놓으세요. 아래 First Light를 열면 Melody 채널에 여덟 음이 보입니다.',
                        'Launch Amigo Musician on Linux or Windows. Choose File → Open song / Import or drop an AMM onto the window. Open First Light below to see eight notes on the Melody channel.',
                    ),
                    item(
                        '다른 형식에서 시작하기',
                        'Import an existing piece',
                        'MIDI, MOD·S3M·XM·IT, MusicXML도 곡 열기 / 가져오기…로 엽니다. MIDI는 내장 GM 음색을 사용합니다. 트래커 곡은 악기와 음표를 함께 가져옵니다. 0박 명령은 곡 정보에서, 이후 명령은 기록의 00 곡 제어에서 확인한 뒤 새 AMM으로 저장하세요.',
                        'Open MIDI, MOD, S3M, XM, IT or MusicXML through the same dialog. MIDI starts with built-in GM sounds. Tracker imports bring in instruments and notes together. Check beat-zero commands in Song information and later events in lane 00 in Edit mode, then save an AMM.',
                    ),
                    item(
                        '모드와 패널',
                        'Modes and panels',
                        '왼쪽의 일곱 모드는 한 프로젝트를 함께 편집합니다. 정지 상태에서 배치 편집을 켜고 탭을 끌어 도킹하거나 경계를 끌어 크기를 바꾸세요. ＋ 패널로 같은 종류의 뷰를 더 열 수 있습니다. 배치 완료로 연주에 돌아갑니다.',
                        'The seven modes share one project. Stop playback, enter Edit layout, drag tabs to dock them and drag dividers to resize. Add panel can open another view of the same kind. Finish layout editing before you play.',
                    ),
                    item(
                        '연주가 들리지 않을 때',
                        'If you hear silence',
                        '오디오 → 재생 출력 설정에서 장치 기본값을 적용해 보세요. 상단 메인 볼륨, 00 곡 제어의 전체 음소거, 채널의 음소거·솔로, 운영체제의 출력 장치를 차례로 확인하세요.',
                        'While stopped, try the device defaults under Audio → Playback output settings. Check master volume, Mute all on lane 00, the channel mute and solo switches, and the output device selected in your operating system.',
                    ),
                ],
            ],
            [
                'instrument',
                'wave',
                tr('악기와 샘플', 'Instruments and samples'),
                [
                    item(
                        '음색 만들기',
                        'Create a sound',
                        '악기 목록의 + 악기를 누르고 이름을 붙입니다. 파형 패널의 음원 교체…로 녹음을 열거나 ● 마이크를 누르고 ■ 샘플 녹음 완료로 끝냅니다. 기준음을 원음의 음높이로 맞춘 뒤 아래 연주면에서 들어보세요.',
                        'Choose + Instrument and give it a name. Replace the sound in the waveform editor or record with Microphone, then finish the sample recording. Set the root note to the original pitch and audition it on the keyboard below.',
                    ),
                    item(
                        '누르고 뗄 때의 동작',
                        'Shape a sustained note',
                        '타악기는 한 번, 지속음은 키 유지 또는 시작 · 반복 · 끝을 선택하세요. 반복 방식은 시작을 지나 두 반복 표식 사이를 순환하고 키를 떼면 끝부분으로 진행합니다. 루프 확대와 영점 맞춤으로 경계를 다듬고, 페이드 시간으로 손을 뗀 뒤의 감쇠를 조절합니다.',
                        'Use One shot for percussion. For held sounds choose Gate or Start · Loop · End. In the latter, playback enters the loop between the two markers and moves into the tail on release. Zoom to the loop, snap the boundaries to zero crossings and adjust the key-release fade.',
                    ),
                    item(
                        '여러 녹음으로 한 악기 만들기',
                        'Map multiple recordings',
                        '샘플 맵 · 음역과 강약을 펼쳐 여러 음원을 추가합니다. 영역별 음역·세기 범위와 주법, 반복 순번을 정하세요. 건반으로 낮은 음과 높은 음을 번갈아 눌러 선택되는 파형을 확인하세요. 엔벨로프 · 필터 · 변조에서 시간에 따른 음량과 음색을 조정합니다.',
                        'Expand the sample map and add recordings. Set each zone’s key and velocity range, articulation and round-robin order. Alternate low and high notes and watch the displayed source change. Use envelopes, filters and modulation to shape the sound over time.',
                    ),
                    item(
                        '숫자칸에서 계산하기',
                        'Calculate in a number field',
                        '숫자를 클릭해 (120 + 8) / 2를 적고 Enter를 누르거나 다른 칸을 클릭하세요. 64가 적용되고 다시 클릭하면 식을 편집할 수 있습니다. =2*3 또는 2*3=처럼 처음이나 끝에 등호를 붙이면 범위에 맞춘 값만 남습니다. 잘못된 식은 빨간 금지 표시와 밑줄로 알려 줍니다. Esc로 취소할 수 있습니다.',
                        'Click a number, enter (120 + 8) / 2 and press Enter or click elsewhere. The field shows 64. Click again to edit the expression. To keep only the result within the allowed range, type =2*3 or 2*3=. A red symbol and underline flag errors. Press Esc to cancel.'
                    ),
                    item(
                        '자릿수와 계산 메모',
                        'Group digits and annotate calculations',
                        '소수점은 마침표를 쓰세요. 1,234.5와 1 234.5는 같습니다. 0b100, 0o10, 0x10은 각각 4, 8, 16입니다. 44,100 /* Hz */ / 2처럼 메모하거나 // 뒤에 한 줄 설명을 붙이세요. 파형의 ms 값은 프레임 수에서 계산한 식을 확인할 수 있습니다. 곡에는 계산 결과만 저장됩니다.',
                        'Use a decimal point. Both 1,234.5 and 1 234.5 mean 1234.5. Use 0b100, 0o10 or 0x10 for 4, 8 or 16. Try 44,100 /* Hz */ / 2 or add a line comment with //. In the waveform editor, click a time in ms to see how it was calculated from frames. Only the result is saved in the song.'
                    ),
                    item(
                        '파형 편집과 미리 듣기',
                        'Edit and audition a waveform',
                        '재생을 멈추고 파형 패널에서 파형 편집을 누르면 이 패널만 바뀝니다. 아래 건반으로 계속 연주할 수 있습니다. 파형을 드래그해 선택하고 양 끝을 끌거나 아래에서 시작과 끝을 프레임 또는 ms로 입력하세요. 패널 위에서 Space로 들어 보고 Ctrl+휠로 확대합니다. 위쪽 전체 파형을 끌면 다른 위치로 이동합니다. 진폭 배율은 표시만 바뀝니다.',
                        'Stop playback and click 파형 편집 in the waveform panel. Only this panel changes. The keyboard stays playable. Drag to select audio. Adjust the edges or enter the start and end in frames or milliseconds. With the pointer over the panel, press Space to listen and Ctrl+wheel to zoom. Drag in the overview to pan. Vertical zoom changes only the display.',
                    ),
                    item(
                        '다른 악기에 소리 붙여넣기',
                        'Paste sound into another instrument',
                        '파형을 드래그하고 Ctrl+C로 복사하거나 Ctrl+X로 잘라내세요. 왼쪽에서 다른 악기를 고릅니다. 한 번 클릭하면 삽입, 드래그하면 교체입니다. 붙여넣기 버튼의 표시를 확인한 뒤 Ctrl+V를 누르세요. 대상의 샘플레이트와 채널 수에 맞춰 변환됩니다. 붙인 부분이 선택되면 파형 위에서 Space로 들어 보세요.',
                        'Drag across a waveform. Press Ctrl+C to copy or Ctrl+X to cut. Pick another instrument. Click to insert or drag to replace a range. Check the paste button for 삽입 (insert) or 교체 (replace) before pressing Ctrl+V. The internal clipboard adapts to the destination sample rate and channel count. Hover over the waveform and press Space to hear the pasted section.',
                    ),
                    item(
                        '음량과 길이 바꾸기',
                        'Adjust volume and duration',
                        '음량에서 −6 dB를 고르고 음량 적용을 누르면 선택 구간의 진폭이 약 절반이 됩니다. 길이 · 음높이에서 150%와 0반음을 설정하고 구간 적용을 누르면 음높이를 유지하며 길이가 1.5배가 됩니다. 원래 악기를 남기려면 변환 악기 추가를 사용하세요. Ctrl+Z로 취소하고 Ctrl+Y로 다시 실행합니다.',
                        'Under 음량, select −6 dB and click 음량 적용 to roughly halve the amplitude. Under 길이 · 음높이, set 150% and 0 semitones, then click 구간 적용 to lengthen the selection by half while preserving pitch. Use 변환 악기 추가 for a separate instrument. Undo with Ctrl+Z and redo with Ctrl+Y.',
                    ),
                    item(
                        '음원 다듬기',
                        'Clean up a recording',
                        '구간 편집에서 무음은 길이를 유지하고 삭제는 뒤쪽 소리를 앞으로 당깁니다. 필터에서 고역 통과로 저음을 줄이거나 노치로 특정 주파수의 잡음을 줄이고 필터 적용을 누르세요. 끝부분만 선택하고 페이드에서 곡선을 골라 페이드 아웃을 적용해 보세요.',
                        'In 구간 편집, silence keeps the timing and delete closes the gap. Under 필터 choose high-pass to reduce rumble or notch to attenuate a narrow frequency band. Click 필터 적용. Select the tail, choose a curve under 페이드 and apply fade out.',
                    ),
                    item(
                        '반복 지점 다듬기',
                        'Refine a loop',
                        '지속음의 안정적인 부분을 선택하고 반복 듣기를 켜서 들어 보세요. 반복 · 분석에서 기준음 추정 결과를 확인합니다. 반복점 찾기로 자동 설정하거나 영점 맞춤 후 선택을 반복점으로 누릅니다. 건반을 길게 눌러 보고 편집 완료를 눌러 악기 설정으로 돌아가세요. 경계가 튀면 루프 교차 프레임을 조금씩 늘립니다.',
                        'Select a steady part of the sustain and enable loop audition. Use 반복 · 분석 to estimate the root note. Find loop points automatically or align the selection to zero crossings and set it as the loop. Hold a key to test the result. Click 편집 완료 to return to the instrument settings. Increase the crossfade gradually if you hear a click.',
                    ),
                    item(
                        '소리의 윤곽 바꾸기',
                        'Shape the sound',
                        '엔벌로프·필터·변조를 열고 어택을 늘려 첫소리를 부드럽게 만듭니다. 긴 음의 밝기는 필터 차단 주파수를 낮춰 비교하세요. 연주면의 입력 세기를 0.4와 0.8로 바꿔 같은 건반을 누르고, 선택되는 샘플과 음량이 의도대로 달라지는지 확인합니다.',
                        'Open the envelope, filter and modulation controls. Increase attack to soften the onset and lower filter cutoff to darken a held note. Play the same key at strengths 0.4 and 0.8 and check the active sample and level.',
                    ),
                    item(
                        '독주에서 합주로',
                        'From solo to ensemble',
                        '앙상블…에서 독주와 4인 합주를 같은 음량으로 비교합니다. 이미 여러 명을 녹음한 악기에는 섹션 더블링을 시도하세요. 편차와 폭을 조금씩 조절하고 음량 유지를 선택하면 음색 변화를 비교하기 쉽습니다. 한 파트에만 쓰려면 악기 대신 채널 설정 사용을 선택하세요.',
                        'Compare Solo and Quartet in 앙상블… at similar levels. Try Section doubling for a sample recorded with multiple players. Adjust variation and spread gradually and use level matching to compare tone. Enable the channel override to change a single part.',
                    ),
                    item(
                        '악기 모음 가져오기',
                        'Import a bank',
                        '악기 가져오기…에서 AMI, SF2 또는 SF3를 열고 원하는 프리셋들을 체크한 뒤 선택한 악기 추가를 누릅니다. 트래커 파일의 악기도 여기서 추출합니다. 만든 음색은 모음 내보내기…에서 골라 AMI로 저장하세요.',
                        'Open an AMI, SF2 or SF3 with Import instruments, check the presets and add the selection. This dialog can also extract instruments from tracker modules. Use Export bank to save selected project instruments as an AMI.',
                    ),
                ],
            ],
            [
                'input',
                'keys',
                tr('건반과 입력 장치', 'Keyboard and controllers'),
                [
                    item(
                        'PC 키보드',
                        'Computer keyboard',
                        '기본 Q=C4에서 Q·E·T는 도·미·솔입니다. 아랫줄 Z는 한 옥타브 아래 도입니다. 검은 건반은 윗줄의 숫자키와 아랫줄의 S·D·G·H·J입니다. Q의 기준을 C2~C8에서 바꾸면 이 설정도 악기에 저장됩니다.',
                        'With the default Q=C4, Q, E and T play C, E and G. Z is C one octave lower. Number keys play the upper black keys, and S, D, G, H and J play the lower ones. Set Q anywhere from C2 to C8 and the instrument retains the mapping.',
                    ),
                    item(
                        '입력 세기와 연결',
                        'Dynamics and routing',
                        '키보드의 기본 입력 세기는 0.80입니다. 연주면에서 세기를 조절하거나 MIDI 건반의 벨로시티를 사용하세요. 입력 장치 패널에서 연결된 컨트롤러와 연주할 채널을 확인합니다.',
                        'Computer keys default to strength 0.80. Change the strength on the playing surface or use the velocity of your MIDI keyboard. In Input devices, check which controller feeds the channel you want to record.',
                    ),
                    item(
                        '한 포트에서 건반과 패드 나누기',
                        'Split keys and pads on one port',
                        '새 곡에서 입력 장치 → MIDI 1 → 건반 1 + 패드 10을 누릅니다. 장치에서도 건반은 MIDI 1, 패드는 10으로 지정하세요. 건반은 Studio Piano, 패드는 Studio Kit로 배정됩니다. 패드가 36부터 연속된 번호를 보내면 첫 네 개가 36·38·42·45번 음을 연주합니다. 이미 드럼 음 번호를 보내는 기기는 피아노 배치로 원래 번호를 유지하세요. 기존 영역이 있으면 + 영역에서 MIDI 채널과 대상을 각각 지정하세요.',
                        'In a new song open Input devices → MIDI 1 → Keys 1 + Pads 10. Set the hardware to send keys on MIDI channel 1 and pads on 10. The keys feed Studio Piano. Studio Kit maps the first four consecutive pads starting at 36 to 36, 38, 42 and 45. For pads sending actual drum pitches, choose Piano to keep the incoming numbers. With existing zones, add each channel and target manually.',
                    ),
                    item(
                        '단축키 하나 더 연결하기',
                        'Add another shortcut',
                        '설정 → 단축키·매크로 → 기능별 설정에서 기능을 고릅니다. ＋ 입력 학습을 누르고 키 조합이나 MIDI 건반·CC, 게임패드 버튼·스틱, 연결된 인스트루먼트의 터치면을 조작합니다. 표시된 장치와 번호를 확인하고 추가하세요. 다른 키도 같은 방법으로 추가한 뒤 적용합니다. 기존 배정이 표시되면 교체하거나 무시할 수 있습니다. 입력 옆의 해제는 그 입력만 지웁니다. 버튼에 마우스를 올리면 연결된 단축키가 표시됩니다.',
                        'Open Settings → Shortcuts and macros → Functions. Select a function, choose Learn input, then use a key combination, MIDI note or CC, gamepad button or stick, or a connected Instrument surface. Check the device and control, then choose Add. Repeat for more shortcuts and choose Apply. Replace or ignore conflicts. Remove clears just one input. Hover over a control to see its bindings.',
                    ),
                    item(
                        '모드 전환과 타임라인 이동',
                        'Switch views and navigate the timeline',
                        '정지 상태에서 연주하던 키를 놓고 F7로 연주 모드, F8로 기록 모드를 엽니다. 모드 버튼을 우클릭하거나 설정 → 단축키·매크로에서 일곱 모드에 각각 키를 배정할 수 있습니다. Home과 End는 재생 위치를 곡의 처음과 끝으로 옮깁니다. F11은 창을 최대화하고 다시 누르면 원래 크기로 복원합니다.',
                        'Stop playback and release any held notes. Press F7 for Performance or F8 for the timeline editor. Right-click a mode button or open Settings → Shortcuts and macros to bind any of the seven modes. Home and End move the playhead to the start and end of the song. F11 alternates between maximized and restored window sizes.',
                    ),
                    item(
                        '기본 키와 장치 구분',
                        'Defaults and device identity',
                        'Ctrl+S로 저장하고 Ctrl+Shift+S로 다른 이름으로 저장합니다. PageUp·PageDown은 Q의 옥타브, Alt+←·→는 마디, Alt+↑·↓는 선택 채널의 음량을 5%p씩 바꿉니다. F5는 재생, 연주 모드의 F6은 녹음, Esc는 정지입니다. 키보드마다 같은 키를 다르게 쓰려면 설정 → 장치별 설정에서 키보드 구분을 켜고 실제 장치가 인식됐는지 확인한 뒤 각각 학습하세요. 기기별 배정이 공통 키보다 우선합니다. 단축키가 연주 입력보다 먼저 동작하므로 연주용 키는 비워 두세요.',
                        'Use Ctrl+S to save and Ctrl+Shift+S to save as. PageUp and PageDown change the Q octave. Alt+Left or Right moves one bar and Alt+Up or Down adjusts the selected channel by five percentage points. F5 controls playback, F6 controls recording in Performance, and Esc stops. To reuse one key across keyboards, enable separate keyboards in device settings, check that both devices appear and learn each key. Device bindings override common keys. Keep playing keys free as shortcuts take priority.',
                    ),
                    item(
                        '매크로로 처음부터 다시 재생하기',
                        'Restart playback with a macro',
                        '＋ 새 매크로를 누르고 이름을 정합니다. ＋ 동작 추가로 정지, 처음으로, 재생 / 정지를 순서대로 넣습니다. ▲·▼로 순서를 바꿀 수 있습니다. 이 매크로에서 ＋ 입력 학습으로 키를 연결하고 추가 → 적용을 누릅니다. 파일 창이 열릴 수 있는 동작은 마지막에만 넣으세요. 배정과 매크로는 이 PC에 저장되며 다른 곡에서도 사용할 수 있습니다.',
                        'Create a macro and give it a name. Add Stop, Go to start, then Play / Stop. Reorder with the arrows. Learn an input for this macro, add it and apply. Put file commands last as they can open a dialog. Macros and bindings stay on this computer across songs.',
                    ),
                    item(
                        '폰에서 키패드와 페이더 만들기',
                        'Build a keypad and a fader on a phone',
                        '인스트루먼트를 연결하고 보관함에서 키패드를 엽니다. 연필을 길게 눌러 터치면의 이름, 번호(1~128), 누름·토글·페이더 종류를 설정하고 저장합니다. 같은 기기의 같은 번호와 종류는 같은 입력입니다. 버튼 이름은 예시이므로 뮤지션에서 각각 학습하세요. 누름은 누를 때 한 번, 토글은 반복·음소거 같은 기능에 켜짐과 꺼짐을 보냅니다. 가로 페이더는 오른쪽, 세로 페이더는 위로 밀면 값이 커집니다. 채널 볼륨에서 0번은 현재 선택, 1 이상은 고정 채널입니다. 페이더 가운데는 100%, 끝은 200%입니다.',
                        'Connect Instrument and open Keypad in the library. Hold the pencil, select a region, set its label, number (1–128) and type, then save. A number and type identify the same control across layouts on that device. Labels are suggestions. Learn each control in Musician. Momentary buttons fire once per press. Toggle sends on and off for functions such as Repeat and Mute. Slide right or up to increase a fader. For channel volume, 0 follows selection and positive numbers target a fixed channel. Midpoint is 100% and maximum is 200%.',
                    ),
                    item(
                        'MIDI Learn으로 연결하기',
                        'Learn a MIDI control',
                        '메인 볼륨이나 믹서의 채널 볼륨·패닝을 우클릭해 MIDI Learn을 선택합니다. 입력 포트를 확인하고 노브를 움직인 뒤 배정 후 적용을 누르세요. 입력 장치 → MIDI 매핑에서는 CC와 Note를 직접 선택하고, 현재 선택 또는 고정 채널에 배정할 수 있습니다. 같은 포트·MIDI 채널·신호를 다시 배정하면 이전 기능을 교체합니다. Note를 버튼으로 쓰면 연주음은 나지 않습니다.',
                        'Right-click master volume, a mixer fader or pan and choose MIDI Learn. Check the input port, move a control and apply the assignment. Input devices → MIDI mapping also accepts manual CC or Note assignments with a selected or fixed track. Reusing the same port, MIDI channel and signal replaces its action. A note mapped to a button no longer plays a sound.',
                    ),
                    item(
                        'Nektar Impact LX mk3와 사용자 프로필',
                        'Nektar Impact LX mk3 and custom profiles',
                        '입력 장치 → MIDI 매핑에서 기기의 일반 MIDI 포트를 고르세요. LX25·49·61·88 mk3의 User Preset 2는 GM Mixer 1–8, 3은 9–16과 맞춥니다. CC7은 채널 볼륨, CC10은 패닝, CC12는 음소거입니다. 장치에 없는 조작부는 건너뛰세요. 일반 건반은 Generic MIDI Keyboard로 시작합니다. 적용은 PC에 저장하고, 내보내기와 가져오기는 배정표를 JSON5 파일로 교환합니다. 연주 영역은 곡에 저장됩니다.',
                        'Select the regular MIDI input in MIDI mapping. For LX25, 49, 61 or 88 mk3, match User Preset 2 with GM Mixer 1–8 or 3 with 9–16. CC7 controls level, CC10 pan and CC12 mute where available. Start with Generic MIDI Keyboard for other devices. Apply saves locally. Export and import exchange JSON5 mappings. Playing zones travel with the song.',
                    ),
                    item(
                        '페이더, 조그와 재생 버튼',
                        'Faders, jog and transport',
                        '따라잡기는 화면 값에 닿을 때까지 기다리고, 절대값은 즉시 반영합니다. 무한 회전 노브는 최근 입력의 오른쪽·왼쪽 한 칸 값을 보고 상대 모드를 고르세요. 재생 위치는 한 칸마다 녹음 스냅 간격으로 이동하며 녹음 중에는 잠깁니다. 노트나 CC를 보내는 버튼에는 재생·정지·마디 이동·곡 반복·메트로놈 등을 연결하세요. 녹음은 연주 모드에서 첫 음부터 시작합니다. 채널 볼륨은 믹서 설정을 바꾸며, 시간에 따른 변화는 볼륨 자동화로 녹음합니다.',
                        'Pickup waits for the current value. Absolute updates immediately. For endless knobs, match the relative mode to the right and left increments shown under recent input. Jog follows the recording snap step and locks during recording. Learn transport, bar navigation, loop or click from CC or Note buttons. In Performance mode the first note starts recording. Channel volume changes the mixer setting. Use volume automation for timed changes.',
                    ),
                    item(
                        '입력은 보이는데 소리가 나지 않을 때',
                        'When an input registers but stays silent',
                        '먼저 입력 장치에서 실제 포트와 MIDI 채널을 확인합니다. 같은 버튼을 기능 단축키와 MIDI 매핑에 모두 등록하면 기능 단축키가 먼저 동작합니다. 건반으로 다시 연주하려면 두 곳에서 그 Note의 기능 배정을 해제하고 연주 영역의 입력 음역과 대상 채널을 확인하세요. 서스테인 페달을 밟은 채 학습을 시작했다면 페달을 한 번 놓은 뒤 시험하세요.',
                        'Check the input port and MIDI channel first. A function shortcut takes priority over a MIDI mapping on the same button. To play that key again, clear the Note assignment in both places and check the zone range and destination channel. If sustain was down when learning started, release the pedal once before testing.',
                    ),
                    item(
                        '표현을 녹음하기',
                        'Record expression',
                        'MIDI CC1로 비브라토, CC11로 표현 음량, CC64로 서스테인을 연주하며 녹음할 수 있습니다. 게임패드 버튼은 기본 세기로 연주하고 controllers.json5의 strength_axis에 축을 연결해 다음 음의 세기를 바꿀 수 있습니다.',
                        'Record vibrato with MIDI CC1, expression level with CC11 and sustain with CC64. Gamepad buttons use a default strength. Assign a strength_axis in controllers.json5 to control the strength of subsequent notes.',
                    ),
                    item(
                        '폰을 터치 악기로 쓰기',
                        'Play from a phone',
                        '같은 네트워크에서 뮤지션의 입력 장치 → 연결 열기를 켭니다. 인스트루먼트에서 뮤지션에 연결을 열고 PC를 찾아 양쪽에서 승인하세요. 연결 후에는 뮤지션 쪽 출력으로 듣습니다.',
                        'On the same network, enable phone connections in Musician’s Input devices. Choose Connect to Musician on the Instrument app, select the computer and approve the connection on both sides. Monitor the connected instrument through Musician.',
                    ),
                    item(
                        '여러 인스트루먼트 관리하기',
                        'Manage multiple Instruments',
                        '연결을 한 번 열고 기기마다 같은 PC를 선택해 승인합니다. 각 장치의 연주 영역에 원하는 채널을 배정하세요. 연결 끊기는 해당 기기의 자동 재접속만 막고 배정을 유지합니다. 모든 연결 닫기는 전체 연결을 종료합니다.',
                        'Open connections once, then select the same PC and approve each device. Assign channels in each device’s zones. Disconnect stops that device and its automatic retries while keeping assignments. Close all connections stops the server.',
                    ),
                    item(
                        '장치 설정 지우기',
                        'Forget an Instrument',
                        '연주를 멈추고 입력 장치에서 해당 기기의 설정 제거…를 누르세요. 연결이 끊긴 기기도 선택할 수 있습니다. 확인하면 연결을 끊고 PC의 장치 번호·별명·지연 보정과 현재 곡의 배정을 지웁니다. 곡을 저장하면 배정 변경이 반영됩니다. 녹음한 음표와 프리셋, 폰의 악기는 남습니다.',
                        'Stop playback and choose Remove settings on a connected or offline device. Confirm to disconnect it and clear its local slot, alias, latency correction and assignments in the current song. Save the song to keep the change. Recorded notes, presets and instruments on the phone stay intact.',
                    ),
                ],
            ],
            [
                'song',
                'info',
                tr('곡 정보와 가사', 'Song information and lyrics'),
                [
                    item(
                        '앨범 정보와 시작 명령',
                        'Credits and initial commands',
                        '곡 정보에서 제목·작곡가·설명과 표지를 넣습니다. 시작 곡 제어에 템포 등 명령을 추가하세요. 모두 0박에서 위부터 실행됩니다. 행을 눌러 값을 고치고 왼쪽 손잡이를 끌어 순서를 바꿉니다.',
                        'Enter the title, composer, description and cover in Song information. Add an initial control such as tempo. Commands run from top to bottom at beat zero. Click a row to edit it and drag its left handle to reorder.',
                    ),
                    item(
                        '박으로 노래방 가사 넣기',
                        'Time lyrics in beats',
                        '가사 표의 시간 / 박에 8, 본문에 <8>달<8.5>빛을 입력하세요. 120 BPM이 계속되면 8박은 4.000초, 8.5박은 4.250초입니다. Enter로 확정하면 템포 변화를 반영해 확장 LRC 시각으로 저장합니다.',
                        'In the lyrics table enter 8 in Time / Beat and <8>moon<8.5>light in the text. At a constant 120 BPM these beats fall at 4.000 and 4.250 seconds. Press Enter to commit the Enhanced LRC times using the song tempo map.',
                    ),
                    item(
                        '가사 행과 다음 구절 미리보기',
                        'Lyric rows and the next line',
                        '가사 표는 행 수에 맞춰 늘어납니다. 곡 정보 화면을 스크롤해 편집하세요. ＋ 가사 행은 맨 끝에, 각 행의 ＋는 바로 아래에 행을 추가합니다. 간주가 시작되는 시각만 넣고 가사 칸을 비워 두면 그 시각에 가사가 사라지고 앞 구절에서 다음 가사를 미리 보여 주지 않습니다. 미리보기를 이어가려면 두 구절 사이에서 시각만 있는 행을 삭제하세요.',
                        'Scroll the Song information panel to reach all lyrics. Add row appends a line. The + button on a row inserts a line below it. A row with a time and no words clears the lyrics at that time and blocks the preview during the preceding line. Use it for an instrumental break, or delete it to show the next line in the preview.',
                    ),
                ],
            ],
            [
                'perform',
                'tracks',
                tr('채널 연주와 녹음', 'Channels and recording'),
                [
                    item(
                        '녹음할 채널 준비',
                        'Prepare a track',
                        '연주 → 채널 목록에서 + 채널을 누르고 이름과 악기를 지정합니다. 같은 악기를 여러 채널에 배정해도 각 채널의 음표는 따로 편집됩니다. 재생 중에도 채널을 골라 볼륨·음소거·솔로를 조절할 수 있습니다.',
                        'In Perform → Channel list, add a channel, name it and choose its instrument. Channels sharing an instrument keep separate notes. During playback you can select a channel and adjust its level, mute or solo.',
                    ),
                    item(
                        '첫 음으로 녹음 시작',
                        'Record on the first note',
                        '시작 박을 고르고 녹음 스냅의 분할을 설정합니다. 메트로놈을 켜면 정지 중에도 들립니다. ● 녹음을 누르고 첫 음 대기에서 건반을 치세요. 그 순간부터 시간이 흐르고 음을 떼면 블록의 길이가 정해집니다. 정지한 뒤 처음으로 돌아가 재생하세요.',
                        'Set the start beat and recording snap division. The optional metronome also runs while stopped. Arm Record and play a key when the status says Waiting for first note. The clock starts on that note and releasing it sets its length. Stop, return to the beginning and play back.',
                    ),
                    item(
                        '겹쳐 연주와 지우개',
                        'Overdub and erase',
                        '같은 채널에 다시 녹음하면 기존 음표 위에 새 음을 더합니다. 같은 박·같은 음은 새 입력으로 바뀝니다. 정지 중 선택한 채널에서 Ctrl을 누르고 왼쪽 드래그하면 지나간 음표를 지우며, 한 번의 실행 취소로 복구합니다.',
                        'Record on the same channel to add notes. A new note at the same beat and pitch updates the previous one. While stopped, Ctrl-drag with the left mouse button across notes in the selected channel to erase them. Undo restores the entire stroke.',
                    ),
                ],
            ],
            [
                'edit',
                'edit',
                tr('타임라인과 편집 기록', 'Timeline and edit history'),
                [
                    item(
                        '선택과 정밀 편집',
                        'Select, move and resize',
                        '기록 모드에서 정지한 뒤 블록 몸통을 끌어 시작 박을, 가로 보기의 오른쪽 끝이나 세로▼의 위쪽 끝, 세로▲의 아래쪽 끝을 끌어 길이를 바꿉니다. 스냅 간격을 고르거나 음표 편집에서 수치를 입력하세요. 휠로 시간을 스크롤하고 Ctrl+휠로 확대합니다.',
                        'Stop in Edit mode. Drag a note body to move it in time. Drag the right edge in horizontal view or the top edge in Vertical ▼ and the bottom edge in Vertical ▲ to resize. Set the snap interval or type exact values in the note editor. Scroll with the wheel and zoom with Ctrl+wheel.',
                    ),
                    item(
                        '커서와 채널 이동',
                        'Move the cursor and switch channels',
                        '연주·기록 모드에서 가로 보기의 ←·→는 시작 박을, ↑·↓는 채널을 옮깁니다. 세로▼에서는 ↑가, 세로▲에서는 ↓가 다음 스텝, 트래커·패턴 표에서는 ↓가 다음 스텝이며 ←·→로 채널을 바꿉니다. 격자 사이에서는 누른 방향의 첫 경계로 이동합니다. 정지 중에 길게 누르면 점점 빨라집니다.',
                        'In Perform and Edit, use Left and Right to move the start beat and Up and Down to switch channels in horizontal view. The triangle shows note motion. Advance with Up in Vertical ▼ or Down in Vertical ▲. In Tracker and Pattern views Down moves forward. In these views, Left and Right switch channels. An off-grid cursor moves to the first grid line in that direction. Hold a key while stopped to accelerate.',
                    ),
                    item(
                        '현재 박부터 범위 선택',
                        'Select from the current beat',
                        '정지 상태에서 Shift를 누르고 시간 방향으로 이동하세요. 현재 채널에서 시작 위치에 걸친 음표와 지나간 음표를 함께 선택합니다. 빈 곳에서 시작하면 처음 만나는 음표부터 선택합니다. 시작점 쪽으로 돌아오면 범위가 줄어듭니다. 예를 들어 가로 보기에서 Shift+→로 늘리고 Shift+←로 줄일 수 있습니다.',
                        'While stopped, hold Shift and move along the time axis. Select notes sounding at the starting beat and any notes you reach on the current channel. Starting in a gap selects the first notes you encounter. Move back toward the starting beat to shrink the range. In horizontal view, try Shift+Right, then Shift+Left.',
                    ),
                    item(
                        '여러 음표와 채널 이동',
                        'Work with groups',
                        '기록 모드에서 빈 곳을 끌어 사각 선택하고, Ctrl+클릭으로 떨어진 음표를 더하거나 빼고, Shift+클릭으로 범위를 선택하세요. Ctrl+시간축 화살표로 선택한 음표를 한 스텝 옮기고, Ctrl+다른 축 화살표로 한 반음씩 바꿉니다. Ctrl+C로 복사하거나 Delete 또는 Ctrl+X로 잘라냅니다. 대상 채널과 시작 박을 고른 후 Insert 또는 Ctrl+V로 간격을 유지해 붙입니다. 채널 시간 이동에서는 제어 명령을 함께 옮길지 선택합니다.',
                        'In Edit mode drag a rectangle from empty space. Ctrl-click toggles individual notes and Shift-click extends the range. Hold Ctrl and press an arrow along the time axis to move selected notes one step, or along the other axis to transpose one semitone. Copy with Ctrl+C or cut with Delete or Ctrl+X. Choose the target channel and start beat, then paste with Insert or Ctrl+V to preserve spacing. Channel time shift can include that channel’s control commands.',
                    ),
                    item(
                        '선택한 음표 길이 통일',
                        'Match note lengths',
                        '선택한 블록 하나의 끝을 끌면 함께 선택한 블록들의 길이도 그 길이에 맞춰집니다. 여러 채널이 빽빽하면 타임라인에서 한 채널을 눌러 넓힌 뒤 작업하세요.',
                        'Drag the end of one selected block to give the selected notes the same length. If many channels are packed together, select a channel in the timeline to expand its lane first.',
                    ),
                    item(
                        '제어 명령과 분기',
                        'Commands and branches',
                        '타임라인을 오른쪽 클릭해 템포·점프 또는 채널 제어 명령을 추가합니다. 00 곡 제어 블록을 클릭하면 편집·삭제하거나 겹친 명령을 고를 수 있습니다. Ctrl+Z로 취소, Ctrl+Shift+Z 또는 Ctrl+Y로 다시 실행합니다. 되돌린 뒤 새 편집을 하면 편집 기록에 가지가 생깁니다. 노드를 눌러 그 시점으로 돌아가세요.',
                        'Right-click the timeline to insert a tempo, jump or channel control. Click a block in lane 00 to edit, delete or choose an overlapping command. Undo with Ctrl+Z and redo with Ctrl+Shift+Z or Ctrl+Y. An edit after undo creates a new branch. Click a history node to restore that point.',
                    ),
                ],
            ],
            [
                'score',
                'score',
                tr('악보와 PDF', 'Score and PDF'),
                [
                    item(
                        '파트 악보 인쇄',
                        'Print a part',
                        '악보 모드에서 악기 채널을 골라 A4 페이지를 확인합니다. 폭에 맞춤으로 보고 PDF 저장…을 누르면 선택한 파트의 모든 페이지가 벡터 PDF로 저장됩니다. 표시는 4/4와 16분음표 격자를 사용합니다.',
                        'Select an instrument channel in Score mode to preview its A4 pages. Fit to width and use Save PDF to export every page of that part as a vector PDF. The score view uses a 4/4, sixteenth-note grid.',
                    ),
                    item(
                        '외부 악보 읽기',
                        'Bring in a score',
                        '편집할 악보는 곡 열기 / 가져오기…에서 MusicXML을 엽니다. 스캔 PDF는 악보 인식 도구에서 음표를 교정해 MusicXML로 내보낸 뒤 가져오세요.',
                        'Use Open song / Import to read MusicXML. For a scanned PDF, recognize the score in an optical music recognition tool, correct its notes and export MusicXML first.',
                    ),
                ],
            ],
            [
                'space',
                'space',
                tr('공간 배치와 출력', 'Spatial layout and output'),
                [
                    item(
                        '채널마다 위치 지정',
                        'Place each channel',
                        '공간 설정에서 채널을 선택하고 지도에서 점을 끌어 좌우·앞뒤를 조절합니다. 높이는 슬라이더로 설정하세요. 위치를 지정하지 않은 채널은 청자 중심에 있습니다. 청자 위치로 복원으로 중앙에 돌려놓을 수 있습니다.',
                        'Choose a channel in Spatial mode. Drag its point left/right or front/back and use the height slider for elevation. Unplaced channels start at the listener. Restore listener position returns the channel to the centre.',
                    ),
                    item(
                        '박에 맞춰 위치 이동',
                        'Animate positions by beat',
                        '공간 설정의 이 박에 채널 위치 명령 추가 또는 타임라인의 채널 위치 명령을 사용합니다. 대상 채널과 도착 박, 방위각·거리·높이, 변화 방식을 고르세요. 이전 위치부터 움직여 지정한 박에 도착하며 Jump는 그 박에서 즉시 이동합니다. 플레이어에서 이동 중인 채널을 수동으로 옮기면 해당 곡에서 그 채널만 고정됩니다. 자동 배치로 복귀를 누르면 곡의 현재 박에 맞는 위치를 다시 따라갑니다.',
                        'Use Add channel position at this beat in Spatial mode or choose Channel position on the timeline. Choose the channels, destination beat, azimuth, distance, height, and easing. Each channel arrives at the specified beat. Jump switches positions at that beat. Manually moving an animated channel in Player temporarily fixes that channel for this song. Return to automatic placement follows the score again at its current beat.',
                    ),
                    item(
                        '스피커 구성과 레벨',
                        'Speakers and levels',
                        '연주를 멈춘 뒤 오디오 → 재생 출력 설정에서 스피커 구성(모노부터 7.1까지), 샘플레이트와 정밀도를 고르세요. ⚠ 표시에 마우스를 올리면 현재 장치나 설정 조합의 제한을 확인할 수 있습니다. 채널 볼륨으로 악기 간 균형을 잡고 메인 볼륨으로 전체 출력을 맞추세요. 메인 볼륨을 더블클릭하면 100%로 돌아갑니다.',
                        'While stopped, open Audio → Playback output settings to choose a speaker layout from mono to 7.1, sample rate and PCM format. Hover over ⚠ to check limits for your speakers or combination. Balance the instruments with channel volume and set listening level with the master. Double-click master volume to return to 100%.',
                    ),
                ],
            ],
            ...Workshop.chapters(item),
            [
                'save',
                'history',
                tr('저장·공유·이력 복원', 'Save, share and restore'),
                [
                    item(
                        '재생 중인 목록에 곡 하나만 더하기',
                        'Queue a song without interrupting playback',
                        '파일 관리자에서 AMM을 오른쪽 클릭하고 아미고 플레이어의 재생목록에 추가하기를 선택합니다. 바로 들으려면 열기를 선택하세요. AML을 열거나 플레이어에 놓으면 목록 전체가 교체됩니다. 지금 듣는 순서를 보관하려면 먼저 목록을 저장하세요.',
                        'In a supported file manager, right-click an AMM and choose Add to Amigo Player playlist. Open plays it immediately. Opening or dropping an AML replaces the queue, so save your current order first.',
                    ),
                    item(
                        'Android에서 다운로드한 곡 듣기',
                        'Play downloaded music on Android',
                        '파일 관리자에서 AMM을 열거나 공유 대상으로 아미고 플레이어를 선택하세요. 목록에 앱이 안 보이면 플레이어의 폴더 버튼으로 여세요. AML에 경고가 생기면 길게 눌러 음악 폴더 연결…에서 곡 폴더 접근을 허용합니다. 화면을 닫아도 재생은 계속됩니다. 알림의 미디어 카드에서 일시정지하거나 종료할 수 있습니다. 보이는 버튼은 기기마다 다를 수 있습니다.',
                        'Open or share an AMM with Amigo Player. If the app is missing from the chooser, use its folder button. For playlist access warnings, long-press in Player and connect the music folder. Playback continues in the background. Pause or exit from the media card. Visible actions depend on the device.',
                    ),
                    item(
                        '곡과 악기 저장',
                        'Package a song or a bank',
                        '다른 이름으로 저장…으로 연습한 곡을 새 AMM에 저장하세요. 음원이 내장된 곡은 한 파일로 공유합니다. 여러 곡에서 한 악기 세트를 쓴다면 모음 내보내기…로 AMI를 만든 뒤 파일 → AMI에 연결하여 저장…을 사용하세요. 연결형 AMM을 보낼 때는 AMI와의 상대 폴더 배치를 유지합니다.',
                        'Use Save as to keep your take in a new AMM. An embedded song travels in one file. To share a bank across songs, export the instruments to an AMI and use File → Save linked to AMI. Distribute linked AMMs with their AMI files in the same relative locations.',
                    ),
                    item(
                        'AI 편곡과 직접 편집 비교',
                        'Compare an AI draft with a manual edit',
                        '데스크톱에서 MCP 서버를 등록한 뒤 AI → 현재 곡 연결 허용을 켭니다. 예를 들어 두 번째 채널의 마지막 음만 바꾸는 시안을 요청하세요. 변경 대상을 검토하고 승인하면 기록 → 편집 기록에 새 가지가 생깁니다. 부모 노드를 눌러 원본을 듣고 다시 가지를 선택해 비교하세요.',
                        'After registering the desktop MCP server, choose AI → Allow access to current song. Request a draft changing just the last note of channel two. Review and approve it to create a branch in Edit history. Select its parent to hear the original, then return to the new branch.',
                    ),
                    item(
                        'MCP로 AI 작곡 요청하기',
                        'Request AI composition over MCP',
                        'MCP에서 get_ai_status로 사용 가능한 모델과 작업을 확인하세요. ready가 false이면 reason에서 빌드, 곡 연결 또는 모델 설정을 확인하세요. 준비가 되면 compose_by_ai로 새 곡, 채널 추가 또는 구간 교체를 요청합니다. 뮤지션 창에서 입력을 확인하고 생성을 누른 뒤 결과를 들어 보고 확정하세요. 새 곡에는 Flash가 필요합니다.',
                        'Call get_ai_status to list models and modes. If ready is false, check reason for build, connection or model requirements. When ready, use compose_by_ai to request a song, add a channel or rewrite a section. Review the settings in Musician, start generation and listen before accepting. A new song requires Flash.',
                    ),
                    item(
                        '재생 목록으로 묶기',
                        'Share a playlist',
                        '아미고 플레이어의 재생 목록을 열고 곡을 추가합니다. 행을 끌어 순서를 정한 뒤 AML로 저장하세요. 상대 경로를 쓴 목록은 폴더 구조를 보존해 AMM 및 연결된 AMI와 함께 전달합니다. 자동 재생이 건너뛴 곡은 경고 아이콘에 마우스를 올려 이유를 확인하세요.',
                        'In Amigo Player open the playlist, add songs, reorder the rows by dragging and save an AML. For relative paths, share the AML, AMMs and linked AMIs with the same folder structure. Hover over a warning icon to learn why a song was skipped.',
                    ),
                    item(
                        '편집 기록 보관',
                        'Keep the edit tree',
                        '파일 → 악보 편집 기록 저장…으로 곡과 같은 폴더에 같은 이름의 AMR을 둡니다. 다음에 AMM을 열면 이력도 복원됩니다. 저장 시점이 다르면 차이를 기록에 추가로 현재 악보를 새 노드에 연결하거나 AMM만 열기를 선택합니다.',
                        'Use File → Save score edit history and place the AMR beside the AMM with the same base name. Opening the AMM restores that history. If the saved states differ, add the difference as a new history node or open only the AMM.',
                    ),
                ],
            ],
        ];
    }
    const escapeText = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    // 템플릿의 비활성 문서에서 만든 미디어를 그대로 옮기면 로컬 MP4 주소가 거부될 수 있다.
    const recordings = Array.from(document.querySelector('#recordings').content.querySelectorAll('video'),
        video => document.importNode(video, true));

    function demos() {
        // 로컬 파일 간에는 브라우저가 download를 무시할 수 있어 이미 있는 MP4를 새 탭에서 연다.
        const local = location.protocol === 'file:';
        const action = local ? 'target="_blank" rel="noopener"' : 'download';
        const actionLabel = local ? tr('MP4 열기', 'Open MP4') : tr('MP4 받기', 'Download MP4');
        const clips = recordings.map(video => {
            const { app, duration, size } = video.dataset;
            const id = 'demo-' + app.toLowerCase();
            const [title, song, detail] = app === 'Musician'
                ? [tr('아미고 뮤지션', 'Amigo Musician'), tr('징글벨', 'Jingle Bells'),
                   [Guide.word('기록 타임라인'), Guide.word('세로') + '▲', '132 BPM', 'FluidR3 GM'].join(' · ')]
                : [tr('아미고 플레이어', 'Amigo Player'), tr('밤 열 시의 해안선', 'Bayshore, 22:00'),
                   tr('음표가 중앙선을 지날 때 채널이 빛납니다. 악기가 하나씩 더해질 때 파형과 스펙트럼이 어떻게 달라지는지 살펴보세요.',
                      'Watch the notes light up at the center line and see how each instrument changes the waveform and spectrum.')];
            const label = title + ' · ' + song;
            video.setAttribute('aria-label', label);
            return `<article id="${id}" class="recording">
                <h3>${label}</h3><p>${detail}</p>
                <div class="film"><button type="button" aria-label="${tr('재생', 'Play')} · ${label}">${icon('play')}</button></div>
                <div class="film-info"><span>Linux · ${duration}</span>
                <a ${action} href="${video.getAttribute('src')}">${icon(local ? 'play' : 'download')} ${actionLabel} · ${size}</a></div>
            </article>`;
        });
        return `<section class="chapter" id="demos"><h2>${icon('play')}${tr('연주 영상', 'Performance videos')}</h2>
            ${clips.join('')}</section>`;
    }

    function bindDemos() {
        // 언어를 바꿔도 같은 요소를 다시 붙여 재생 위치와 볼륨을 보존한다.
        for (const video of recordings) {
            const frame = document.querySelector('#demo-' + video.dataset.app.toLowerCase() + ' .film');
            const play = frame.querySelector('button');
            frame.prepend(video);
            play.hidden = video.currentTime > 0;
            play.onclick = () => video.play().catch(() => { play.hidden = false; });
            video.onplay = () => {
                play.hidden = true;
                for (const other of recordings) if (other !== video) other.pause();
            };
        }
    }

    // 앱과 같은 언어팩에서 단추와 동의 문구를 읽어 설치 화면과 순서를 맞춘다.
    function modelSetup() {
        const label = key => escapeText(Guide.word(key));
        return `<div id="model-setup">
            <h3>${label('선택형 로컬 음악 생성')}</h3>
            <p>AI → ${label('설치 및 연결…')}</p>
            <h4><a href="https://acemusic.ai">ACE Music</a> V1 Flash</h4>
            <ol>
                <li><a href="https://github.com/ACE-Music/ACE-Music-V1-Flash/releases">${label('공식 CLI 받기')}</a> → ${label('실행 파일 지정…')}</li>
                <li><a href="https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE">Community License</a> · ${label('Flash 이용약관과 제5조 제한 사항 및 부록 A 허용 사용 정책에 동의합니다')}</li>
                <li>${label('모델 이용 조건을 확인했으며 런타임과 모델 다운로드에 동의합니다')} → ${label('이 기기에 Flash 설치')} → ${label('서비스 시작 / 연결')}</li>
                <li>${label('곡 생성 및 자동 편곡')} · Python 3.14+, NumPy, abc2midi, FFmpeg, AMI</li>
            </ol>
            <h4>ACE-Step 1.5 Base · Lego</h4>
            <ol>
                <li>${label('연산 장치')} → ${label('설치 위치 변경…')} · ${label('전용 Python과 PyTorch, ACE-Step 코드, Base·VAE·Qwen 모델 약 6.3GB를 설치합니다.')}</li>
                <li><a href="https://github.com/ACE-Music/ACE-Step-1.5/blob/main/LICENSE">ACE-Step</a> · <a href="https://huggingface.co/ACE-Music/acestep-v15-base">Base</a> · <a href="https://huggingface.co/ACE-Music/Ace-Step1.5">VAE / Qwen</a> · ${label('Lego 코드와 모델의 이용 조건에 동의합니다.')}</li>
                <li>${label('공식 배포처에서 실행 환경과 모델을 내려받아 설치하는 데 동의합니다.')} → ${label('Lego 설치 및 자동 연결')}</li>
            </ol>
            <p>${label('설치된 Lego를 찾지 못했습니다. 새로 설치하거나 기존 폴더를 지정하세요.')} → ${label('Lego 폴더 지정…')}</p>
        </div>`;
    }

    function lessonLinks(chapter) {
        const links = Guide.lessonChapters.map((id, i) => {
            if (chapter !== id) return '';
            const title = escapeText(tr(handbook.lessonTitles[i]));
            return `<a href="${link('tutorial.html', '#lesson-' + (i + 1))}">${icon('play')}<bdi>${String(i + 1).padStart(2, '0')}</bdi> ${title}</a>`;
        }).join('');
        return links ? `<div class="lesson-links"><strong>${tr('튜토리얼', 'Tutorial')}</strong>${links}</div>` : '';
    }

    // 본문 순서로 만든 목차를 작은 화면의 고정 선택창과 공유한다.
    // 언어를 바꿀 때 이전 문서의 스크롤 처리기가 남지 않게 해제한다.
    let navigation;
    function bindContents() {
        navigation?.abort();
        navigation = new AbortController();
        const toc = document.querySelector('.contents');
        const picker = toc.querySelector('select');
        const links = [...toc.querySelectorAll('nav a[href^="#"]')];
        const sections = links.map(a => document.getElementById(a.hash.slice(1)));
        for (const a of links) picker.add(new Option(a.textContent.trim(), a.hash));
        picker.onchange = () => {
            const target = sections[picker.selectedIndex];
            if (location.hash !== picker.value) location.hash = picker.value;
            else target.scrollIntoView();
        };
        let active = -1;
        function update() {
            const line = picker.offsetHeight ? toc.offsetHeight + 24 : 42;
            const next = Math.max(0, sections.findLastIndex(section => section.getBoundingClientRect().top <= line));
            if (active === next) return;
            links[active]?.removeAttribute('aria-current');
            active = next;
            const link = links[active];
            link.setAttribute('aria-current', 'location');
            picker.selectedIndex = active;
            // 키보드 초점과 본문 위치는 건드리지 않고 옆 목차의 스크롤만 조정한다.
            if (!picker.offsetHeight && !toc.matches(':focus-within, :hover')) {
                const y = link.offsetTop;
                if (y < toc.scrollTop || y + link.offsetHeight > toc.scrollTop + toc.clientHeight)
                    toc.scrollTop = y - toc.clientHeight / 2;
            }
        }
        for (const event of ['scroll', 'resize', 'hashchange'])
            window.addEventListener(event, update, { passive: true, signal: navigation.signal });
        update();
    }

    function draw() {
        const sections = chapters();
        const subsection = ([label, body, quick, source]) => {
            const shortcuts = quick
                ? '<details><summary>' + escapeText(quick[0]) + '</summary><ol class="procedure">' +
                    quick[1].map(line => '<li>' + escapeText(line) + '</li>').join('') + '</ol></details>'
                : '';
            const setup = source.includes('compose_by_ai') ? modelSetup() : '';
            return setup + '<h3>' + escapeText(label) + '</h3><p class="explanation">' + escapeText(body) + '</p>' + shortcuts +
                Guide.comparison(Guide.english(source));
        };
        const list = sections.map(([id, i, title]) => `<a href="#${id}">${icon(i)}${title}</a>`).join('');
        const download = (file, name, desc) =>
            `<a class="download" href="${file}" download>${icon('download')}<span><strong>${name}</strong><small>${desc}</small></span></a>`;
        // 파일명과 정식 곡명은 유지하고 설명과 숫자 표기만 현재 언어에 맞춘다.
        const lang = document.documentElement.lang;
        const { titles, locales, sizes } = handbook.songs;
        const copy = locales[lang];
        const mb = new Intl.NumberFormat(lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 });
        const sizeLabel = bytes => bytes < 100000 ? bytes + ' B' : mb.format(bytes / 1e6) + ' MB';
        const songs = Object.entries(titles).map(([file, names]) => download(
            document.body.dataset.songs + file,
            `<bdi>${escapeText(names[lang === 'ko' ? 0 : 1])}</bdi> · <bdi dir="ltr">${sizeLabel(sizes[file])}</bdi>`,
            escapeText(copy[file])
        ) + Guide.comparison(locales.en[file])).join('');
        document.querySelector('#main').innerHTML = `<div class="wrap">
    <section class="hero"><div><h1>${tr('뮤지션 사용 설명서', 'Musician handbook')}</h1><p>${tr('샘플을 악기로 만들고, 건반 연주를 녹음해 한 곡으로 완성하는 방법.', 'Build an instrument from a sample, record your keyboard and turn a take into a song.')}</p>
    <div class="manual-links"><a class="primary" href="${link('tutorial.html')}">${icon('play')}${tr('첫 연주 튜토리얼', 'Record your first take')}</a>
    <a class="secondary" href="#demos">${icon('wave')}${tr('연주 영상', 'Performance videos')}</a></div><p>${Guide.credit} · <a href="#model-setup">${Guide.word('선택형 로컬 음악 생성')}</a></p></div>${heroArt()}</section>
    <div class="book-layout"><aside class="contents"><h2 id="contents-title">${tr('목차', 'Contents')}</h2>
    <select aria-labelledby="contents-title"></select>
    <a class="catalog-shortcut" aria-label="${tr('배포용 AMI 악기 목록', 'AMI instrument catalog')}" href="${link('instruments.html')}">AMI ↗</a>
    <nav aria-labelledby="contents-title">${list}${Production.nav()}${PerformanceLab.nav()}
    <a href="#demos">${icon('play')}${tr('연주 영상', 'Performance videos')}</a>
    <a href="#samples">${icon('download')}${tr('연습 파일', 'Practice files')}</a>
    <a href="${link('instruments.html')}">${icon('wave')}${tr('배포용 AMI 악기 목록', 'AMI instrument catalog')}</a></nav></aside>
    <div class="chapters">${sections.map(([id, i, title, items]) => `<section class="chapter" id="${id}"><h2>${icon(i)}${title}</h2>${lessonLinks(id)}${Screens.chapter(id)}${items.map(subsection).join('')}${id === 'input' ? keys() : id === 'instrument' ? loopDiagram() : ''}${Workshop.illustration(id)}</section>`).join('')}
    ${Production.manual()}${PerformanceLab.manual()}
    ${demos()}
    <section class="chapter" id="samples"><h2>${icon('download')}${tr('연습 파일', 'Practice files')}</h2>
    <p><a href="${link('instruments.html')}">${tr('배포용 AMI 악기 목록', 'AMI instrument catalog')}</a> · ${tr('악기 모음별로 이름, 주법, 건반 음역을 검색하고 CSV로 저장하세요.', 'Search presets by name, bank or technique, check key ranges and export a CSV.')}</p>
    <p>${tr('First Light는 Bell keys로 연주하는 여덟 음짜리 곡입니다. 튜토리얼에서는 악기가 내장된 AMM 파일 하나만 받으세요. 외부 악기 모음을 써 보려면 아래 연결형 AMM과 AMI를 같은 폴더에 저장하세요.', 'First Light is an eight-note melody played on Bell keys. For the tutorial, download the standalone AMM. To try an external instrument bank, save the linked AMM and AMI below in the same folder.')}</p>
    ${download(sample('first-light.amm'), 'First Light · AMM', tr('내장형 곡 · 튜토리얼용', 'Standalone song · used in the tutorial'))}
    ${download(sample('linked/first-light.amm'), 'first-light.amm', tr('연결형 곡 · 아래 AMI 필요', 'Linked song · requires the AMI below'))}
    ${download(sample('linked/first-light.ami'), 'first-light.ami', tr('Bell keys 악기 모음', 'Bell keys instrument bank'))}
    <p class="fine">${tr('재배포할 때는 저작권 표시와 MIT 이용 조건, 각 파일에 포함된 고지를 함께 보관하세요.', 'When redistributing, keep the copyright notice, the MIT license terms and all notices included in the files.')} <a href="${document.body.dataset.license}">MIT</a> · FluidR3 GM · <bdi>licenses/FluidR3.txt</bdi></p>
    <h3>${escapeText(copy.heading)}</h3>
    <p>${escapeText(copy.intro)}</p>
    <div id="song-downloads">${songs}</div>
    <p><a href="${document.body.dataset.license.replace(/LICENSE$/, 'MUSIC.md')}">${escapeText(copy.credits)}</a></p>
    <p><a href="${link('privacy.html', lang === 'ko' ? '#ko' : '#en')}">${tr('개인정보 처리방침', 'Privacy policy')}</a></p></section></div></div></div>`;
        Screens.attach(document.querySelector('#main'));
        Workshop.bind();
        bindDemos();
        bindContents();
    }
    start(draw);
})();
