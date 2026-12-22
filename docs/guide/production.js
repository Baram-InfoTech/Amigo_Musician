// 설명과 실습은 같은 순서와 메뉴 이름을 쓴다. 링크에는 순번 대신 바뀌지 않는 주제 이름을 쓴다.
const Production = (() => {
    const topics = [
        ['beat', '열려 있는 곡을 저장하세요. 새 곡의 상단 BPM 칸을 112에서 120으로 바꾸고, 정지한 상태에서 F8로 기록 모드를 여세요. 작곡 도구를 옆으로 옮기면 입력한 음표를 바로 볼 수 있습니다. 4/4 한 마디를 16칸으로 나누면 한 칸이 0.25박입니다. 격자는 1번 칸이 0박입니다. 5번과 13번에서는 두 악기가 함께 울립니다. 칸을 다시 누르면 그 음만 지워지고 오른쪽 클릭으로 강도와 길이를 바꿀 수 있습니다. 스윙 50%가 균등 분할입니다. 분할과 스윙은 먼저 정하세요. 기존 음은 격자를 바꿔도 움직이지 않습니다.'],
        ['pulse', 'F♯2 행 이름을 누르면 작은 점이 타격 위치를 예고합니다. 회전은 타격 수를 유지하면서 시작 위치를 옮깁니다. 추가는 빈 칸만 채웁니다. 선택 행 교체는 같은 행과 격자에 맞는 음표만 교체하므로 격자 밖의 연주와 다른 악기 지정은 남습니다. 완성된 한 마디를 선택하고 4박, 8박, 12박에 복사하면 네 마디가 됩니다.'],
        ['chords', '각 칸의 화음을 바꾸거나 7화음을 켠 뒤 음표를 추가하면 곧바로 선택됩니다. 선율이 있는 곡에서는 멜로디 채널만 솔로로 두고 선율에 맞추기를 눌러 보세요. 각 구간에서 길고 강하게 울리는 음이 추천에 더 크게 반영됩니다. 다음 실습을 위해 솔로를 풀고 처음 네 화음을 유지하세요.'],
        ['ghost', '다른 채널의 음이 같은 음높이 축에 흐리게 보입니다. 회색 음은 선택되지 않으니 피아노를 그대로 두고 베이스만 편집할 수 있습니다. 작곡 도구 상단에서는 현재 박에 울리는 선율 악기의 화음을 확인하세요. C 화음의 최저음을 E로 바꾸면 C/E가 됩니다. 화음이 모호하면 구성음이 표시됩니다.'],
        ['arp', '피아노의 네 화음을 다시 선택하세요. 화음별로 연주하면 각 화음이 시작될 때 패턴이 다시 시작합니다. 끄면 모든 선택음을 한 묶음으로 씁니다. 실행 취소 후 Jump로 바꾸고 다시 적용해 마지막 위치에서 강도가 뛰는지 들어 보세요. 열 가지 곡선의 진행 기준은 드럼은 칸, 코드는 화음 순서, 아르페지오는 발음 순서입니다.'],
        ['preset', '악기 프리셋은 키맵과 음원을 AMI에 담습니다. 불러오면 악기가 하나 더 생깁니다. 프리셋 목록에서 저장한 이름을 누르세요. 믹서 프리셋은 3단계에서 EQ를 추가한 뒤 시험하세요. 채널·그룹·리턴·마스터의 추가 효과와 노드 연결, 자동화를 기존 효과 뒤에 붙입니다. 기본 효과와 출력 경로는 유지됩니다. 이름으로 검색하고 변형은 새 이름으로 저장하세요. PC에서 프리셋을 지워도 곡의 사본은 남습니다.'],
        ['midi', '표준 MIDI 형식 1로 한 박에 960틱을 씁니다. 음소거·솔로와 무관하게 전체 악보를 한 번 내보냅니다. 연속 제어는 MIDI 이벤트로 변환됩니다. 다른 프로그램에서 포트와 드럼 채널 10을 확인하세요. 반복·점프를 펼치지 않으며 음원, 오디오 클립, 효과, 공간 위치, 음표별 피치 곡선은 빠집니다. 소리까지 전달하려면 내장 AMM 또는 전체 믹스를 사용하세요. 다음 단계에서는 원래 AMM을 다시 엽니다.'],
        ['phrase', '4/4에서 0박부터 4박 직전까지 시작한 음표를 묶습니다. 4박 너머로 이어지는 꼬리는 유지됩니다. 네 마디 뒤의 빈 16박에 연결본을 놓고 원본을 Ctrl로 끌어 20박에 독립 사본을 만드세요. 기록에서 첫 마디의 스네어를 옮기면 연결본만 따라옵니다. 일반 드래그는 채널과 위치를 스냅해 옮깁니다. 연결 해제는 음표를 남기고 삭제는 그 자리의 음표도 지웁니다.'],
        ['audio', '5초 이상인 파일을 준비하세요. 없다면 앞의 네 마디를 WAV로 내보내세요. 첫 클립을 놓고 같은 음원을 6박에 다시 배치합니다. 파형을 선택해 원본에서 읽을 시작·끝을 초로 정하세요. 두 번째 클립만 잘라도 첫 클립과 원본 파일은 그대로입니다. 새 채널을 끄면 현재 채널을 씁니다. 120 BPM에서는 두 클립이 1초 겹칩니다.'],
        ['automation', '구간을 켜면 시작 박을 기준으로 확대하고 스냅합니다. 빈 곳을 눌러 점을 넣고 끌거나 숫자로 박과 값을 고치세요. 도착점인 8박에 곡선을 지정합니다. 6박은 시간상 절반이지만 Ease-in은 변화량의 1/4만 진행해 75%가 남습니다. 믹서에서도 같은 점을 편집합니다. 패닝에도 적용해 보고 실행 취소로 피아노를 복원하세요.'],
        ['inputs', '이 단계는 마이크나 오디오 인터페이스가 있을 때 진행하세요. 헤드폰으로 반주를 듣고 입력 하나씩 소리를 내서 파형을 확인합니다. 입력이 하나면 IN 1만 선택하세요. 한 장치의 기본 형식으로 입력마다 모노 트랙이 생깁니다. 서로 다른 장치의 시계를 합치거나 지연을 자동 보정하지 않습니다. 입력이 없으면 앞의 오디오 클립으로 크로스페이드를 연습하세요.'],
        ['takes', '녹음이 시작되면 한 번은 박수, 한 번은 허밍, 마지막에는 둘을 같이 녹음하세요. 반주는 점프를 빼고 미리 렌더링해 반복합니다. 정지는 받은 분량을 남기고 취소는 이번 녹음을 버립니다. 파형마다 첫 테이크가 기본입니다. 입력별로 고른 뒤 내장 사본을 열어 나머지도 남았는지 확인하세요. 반복은 1~64회입니다. 전체 버퍼가 256 MiB를 넘으면 마디·입력·반복 수를 줄이세요.'],
        ['fade', '앞서 가져온 두 클립에서 뒤 클립은 앞 클립보다 늦게 시작하고 앞 클립 끝까지 이어져야 합니다. 다른 트랙에 있어도 됩니다. 겹친 두 박 동안 앞의 게인은 줄고 뒤는 커집니다. 위치를 바꾸면 다시 적용하세요. 개별 페이드는 초 단위입니다. 실습에서 주황색은 앞 클립 A, 민트색은 뒤 클립 B입니다. 눈금을 움직여 열 가지 곡선을 비교하세요. 표시값은 각 클립의 게인입니다.'],
        ['analog', '건반마다 누른 순간부터 음색 그래프를 따라 톱니파에서 펄스파로 변하고 끝값을 유지합니다. 1초 뒤 다른 건반도 눌러 각각의 변화를 들어 보세요. PW는 펄스 폭이고 Detune은 두 발진기의 음정 차이입니다. 녹음할 채널에 이 악기를 지정하고, 다른 곡에서도 쓰려면 악기 모음으로 저장하세요.'],
        ['fm', '비율은 변조 주파수와 기본 주파수의 관계입니다. Index를 높이면 배음이 풍부해집니다. Ease-out에서는 처음에 빠르게 맑아지고, Jump에서는 1초가 되는 순간 사인파로 바뀝니다. 차이가 작으면 Index가 0인지 확인하고 건반을 떼었다 다시 누르세요.'],
        ['table', '먼저 내장 파형으로 듣고 직접 만든 한 주기 파형 네 개를 이어 교체해 보세요. 길이가 같아야 하며 전체 프레임 수는 4의 배수이고 최소 8입니다. 다채널 파일은 첫 채널만 씁니다. 파형마다 같은 위상에서 시작하면 음색 이동이 더 매끄럽습니다. 긴 녹음을 그대로 넣으면 한 주기로 반복되어 예상과 다른 소리가 납니다.'],
        ['eq', '점의 가로 위치는 주파수, 세로 위치는 게인입니다. 같은 주파수에서 Q를 높이면 변화 폭이 좁아집니다. 그래프에는 필터 하나의 응답만 표시됩니다. 채널·그룹·리턴·마스터에 쓸 수 있습니다. 현재 박을 바꾸며 자동화 도착점을 추가한 뒤 4박에서 감쇄가 끝나는지 들어 보세요.'],
        ['bands', '저역과 고역 경계를 순서대로 정하면 저·중·고역을 따로 펼칠 수 있습니다. 중역만 켜고 강한 화음이 임계값을 넘는 부분에서 압축 전후를 들어 보세요. 첫 타격이 약해지면 어택을 늘리고 음량이 출렁이면 릴리스를 늘려 봅니다. 보상 게인으로 비교 음량을 맞추고 자동화 도착점에서 변화 방식을 고르세요.'],
        ['nodes', '같은 채널에 EQ와 멀티밴드만 둡니다. 왼쪽 출력을 고르고 오른쪽 입력을 누르면 선이 켜지거나 꺼집니다. 02의 새 입력을 먼저 만들어야 마지막 입력을 끊지 않고 병렬로 바꿀 수 있습니다. 두 출력은 평균으로 합쳐집니다. 역방향 연결은 막혀 있습니다. 위아래 화살표는 선을 유지하며 효과와 자동화를 교환합니다. 상단 직렬 버튼으로 복구하세요.'],
        ['clap', '선택 실습입니다. 신뢰하는 파일만 여세요. 플러그인은 별도 프로세스에서 사용자 권한으로 실행됩니다. 채널마다 악기 하나 뒤에 효과 여러 개를 순서대로 연결합니다. 실시간 듣기를 끈 항목과 일반 채널 고정은 CLAP 처리를 건너뜁니다. 설정은 임시이므로 장치나 곡을 바꾸기 전에 지연과 잔향을 반영해 고정하세요. 원본은 음소거되고 새 트랙은 플러그인 없이 재생됩니다.'],
        ['master', '먼저 CLAP 채널을 고정하고 솔로와 음소거를 확인하세요. 통합 음량과 트루 피크 중 더 작은 증폭량을 택해 사본을 다시 렌더링합니다. 화살표 뒤 실측값이 피크 상한에 걸리면 목표 음량보다 조용할 수 있습니다. 증폭은 최대 24 dB입니다. 무음·빈 효과 슬롯 부족·피크 초과라면 원인을 고치고 다시 분석하세요. 목표를 바꿔도 재분석이 필요합니다. 적용한 마지막 마스터 게인은 실행 취소로 되돌릴 수 있습니다.'],
    ];

    const { word, tr, link, icon } = Guide;
    const groups = [
        ['beat', '작곡 도구', 'keys'],
        ['phrase', '편곡', 'wave'],
        ['analog', '신디사이저', 'volume'],
    ];
    const escape = s => s.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
    const number = i => String(i + 1).padStart(2, '0');
    const start = g => g === groups.length ? topics.length : topics.findIndex(t => t[0] === groups[g][0]);
    const heading = g => `<bdi>${number(g)}</bdi> ${word(groups[g][1])}${g === 2 ? ' · ' + word('마스터링') : ''}`;
    const title = i => escape(Steps.detail('studio-' + topics[i][0])[0]);
    function notes(i) {
        const [, source] = topics[i];
        // 좁은 RTL 화면에서도 값과 단위, 입력 이름은 한 덩어리로 읽는다.
        const text = escape(tr(source)).replace(/\d+ (?:BPM|MiB|dB)|IN 1/g, '<bdi dir="ltr">$&</bdi>');
        return `<p class="study-text">${text}</p>` +
            Guide.comparison(Guide.english(source));
    }
    function directions(i) {
        const [, lines] = Steps.detail('studio-' + topics[i][0]);
        const result = lines.pop();
        return `<ol>${lines.map(line => `<li>${escape(line)}</li>`).join('')}</ol>
            <div class="target">✓ ${escape(result)}</div>`;
    }
    function nav() {
        return groups.map(([, , shape], g) =>
            `<a href="#studio-${g+1}">${icon(shape)}<span>${heading(g)}</span></a>`).join('');
    }
    function manual() {
        return groups.map(([, , shape], g) => `<section class="chapter production" id="studio-${g+1}">
            <h2>${icon(shape)}<span>${heading(g)}</span></h2>
            <nav>${topics.slice(start(g),start(g+1)).map(([slug], n) =>
                `<a href="#ref-${slug}">${title(start(g)+n)}</a>`).join('')}</nav>
            ${topics.slice(start(g),start(g+1)).map(([slug], n) => {
                const i = start(g) + n;
                return `<article id="ref-${slug}"><h3>${number(i)} · ${title(i)}</h3>
                    ${notes(i)}<details open><summary>${tr('실습 순서','Practice steps')}</summary>${directions(i)}</details>
                    <a href="${link('tutorial.html', '#try-' + slug)}">${tr('튜토리얼','Tutorial')} ↗</a></article>`;
            }).join('')}</section>`).join('');
    }
    function course() {
        return `<section class="production" id="studio-course">
            <h2>${tr('실습 순서','Practice steps')} · 01–${topics.length}</h2>
            <nav>${groups.map((_, g) => `<button class="secondary" data-group="${g}"><span>${heading(g)}</span></button>`).join('')}</nav>
            <div class="study-controls" dir="ltr">
              <button class="secondary" id="study-prev" aria-label="${tr('이전 단계','Previous step')}">‹</button>
              <select dir="auto" aria-label="${tr('실습 순서','Practice steps')}" id="study-index">${topics.map((_, i) =>
                `<option value="${i}">${number(i)} · ${title(i)}</option>`).join('')}</select>
              <button class="primary" id="study-next" aria-label="${tr('다음 단계','Next step')}">›</button>
            </div><div id="study-body"></div></section>`;
    }

    // 악보를 바꾸지 않고 브라우저 안에서만 조작하는 세 가지 실습.
    function drums(root) {
        const rows = ['C2','D2','F♯2'];
        root.innerHTML = `<div dir="ltr" class="beat-grid">
            ${rows.map((note, row) => `<b>${note}</b>${Array.from({length:16}, (_, j) =>
                `<button aria-label="${note} · ${j+1}" aria-pressed="${row === 0 ? j%4 === 0 : row === 1 && j%8 === 4}"></button>`).join('')}`).join('')}</div>
            <div class="practice"><button class="secondary">${word('타격 수')} 7 · ${word('회전')} 1</button><output dir="ltr"></output></div>`;
        const pads = [...root.querySelectorAll('.beat-grid button')];
        function count() {
            root.querySelector('output').textContent = rows.map((note, r) =>
                note + ' × ' + pads.slice(16*r,16*r+16).filter(el => el.ariaPressed === 'true').length).join(' · ');
        }
        for (const pad of pads) pad.onclick = () => {
            pad.ariaPressed = String(pad.ariaPressed !== 'true');
            count();
        };
        root.querySelector('.secondary').onclick = () => {
            pads.slice(32).forEach((pad,j) => pad.ariaPressed = String(((j+15)%16*7)%16 < 7));
            count();
        };
        count();
    }
    function fade(root) {
        root.innerHTML = `<label>${word('크로스페이드')} · 120 BPM
            <select dir="ltr">${Object.keys(Workshop.curves).map(name => `<option>${name}</option>`).join('')}</select></label>
            <svg viewBox="0 0 320 128" aria-hidden="true"></svg>
            <input dir="ltr" aria-label="${word('시간')}" type="range" min="0" max="100" value="50">
            <output dir="ltr"></output>`;
        const shape = root.querySelector('select'), position = root.querySelector('input');
        // 실제 파형 엔벌로프처럼 도착점에서 Jump를 완료하고 오버슈트를 잘라낸다.
        const amount = x => x === 100 ? 1 : Math.max(0, Math.min(1, Workshop.curves[shape.value](x / 100)));
        const graph = root.querySelector('svg');
        function draw() {
            const points = Array.from({length:101}, (_, j) => amount(j));
            graph.innerHTML = ['#ffb455','#92e9d2'].map((color,i) =>
                `<polyline fill="none" stroke="${color}" stroke-width="3" points="${points.map((v,j) =>
                    `${10+3*j},${14+100*(i ? 1-v : v)}`).join(' ')}"/>`).join('') +
                '<line stroke="white" y1="4" y2="124"/>';
            update();
        }
        function update() {
            const j = Number(position.value), b = Math.round(100 * amount(j));
            for (const x of ['x1','x2']) graph.querySelector('line').setAttribute(x, 10 + j*3);
            root.querySelector('output').textContent = `${(j/100).toFixed(2)} s · A ${100-b}% + B ${b}%`;
        }
        shape.onchange = draw;
        position.oninput = update;
        draw();
    }
    function nodes(root) {
        root.innerHTML = `<div dir="ltr">01 EQ · 02 ${word('멀티밴드 컴프레서')}</div>
            <svg viewBox="0 0 320 110" aria-hidden="true" dir="ltr"></svg>
            <button class="secondary" dir="ltr" aria-pressed="false">01 → 02 ⇄ 01 ∥ 02</button>
            <output dir="ltr"></output>`;
        const toggle = root.querySelector('button');
        function draw(parallel) {
            toggle.ariaPressed = String(parallel);
            const xy = parallel ? [[30,55],[160,25],[160,85],[290,55]] : [[30,55],[117,55],[203,55],[290,55]];
            root.querySelector('svg').innerHTML =
                (parallel ? [[0,1],[0,2],[1,3],[2,3]] : [[0,1],[1,2],[2,3]]).map(([a,b]) =>
                    `<path stroke="#ffb455" stroke-width="3" d="M${xy[a]} L${xy[b]}"/>`).join('') +
                xy.map(([x,y],i) => `<rect x="${x-23}" y="${y-17}" width="46" height="34" fill="#92e9d2" rx="8"/>
                    <text text-anchor="middle" x="${x}" y="${y+5}">${['IN','01','02','OUT'][i]}</text>`).join('');
            root.querySelector('output').textContent = parallel ? 'OUT = (01(IN) + 02(IN)) / 2' : 'OUT = 02(01(IN))';
        }
        toggle.onclick = () => draw(toggle.ariaPressed !== 'true');
        draw(false);
    }
    function bind() {
        const select = document.getElementById('study-index');
        const prev = document.getElementById('study-prev'), next = document.getElementById('study-next');
        const tabs = document.querySelectorAll('[data-group]');
        const body = document.getElementById('study-body');
        function show(i, remember = true) {
            const [slug] = topics[i];
            select.selectedIndex = i;
            prev.disabled = i === 0;
            next.disabled = i === topics.length-1;
            tabs.forEach((button, g) => button.setAttribute('aria-pressed', i >= start(g) && i < start(g+1)));
            const lab = {beat:drums, pulse:drums, fade, nodes}[slug];
            body.innerHTML = `<article><h3 aria-live="polite">${number(i)} / ${topics.length} · ${title(i)}</h3>
                ${directions(i)}${lab ? '<div class="bench"></div>' : ''}${notes(i)}
                <a href="${link('index.html', '#ref-' + slug)}">${tr('사용 설명서','Handbook')} ↗</a></article>`;
            if (lab) lab(body.querySelector('.bench'));
            const controls = select.closest('.study-controls');
            controls.id = 'try-' + slug;
            if (remember) {
                try { history.replaceState(null, '', '#try-' + slug); } catch {}
                if (controls.getBoundingClientRect().top < 0) controls.scrollIntoView();
            }
        }
        tabs.forEach((button, g) => button.onclick = () => show(start(g)));
        select.onchange = () => show(select.selectedIndex);
        prev.onclick = () => show(select.selectedIndex-1);
        next.onclick = () => show(select.selectedIndex+1);
        show(Math.max(0,topics.findIndex(([slug]) => location.hash === '#try-' + slug)), false);
    }
    return { manual, nav, course, bind };
})();
