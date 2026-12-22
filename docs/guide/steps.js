// 앱 메뉴의 번역을 그대로 사용한다. 키와 박자 예시는 화면의 왼쪽부터 순서대로 읽는다.
const Steps = (() => {
    const t = Guide.word;
    const pair = (...keys) => keys.map(k => t(k)).join(' · ');
    // RTL 문장 안에서도 파일 경로, 단축키와 음표의 순서는 왼쪽부터 유지한다.
    function expand(template) {
        const rtl = document.documentElement.dir === 'rtl';
        const term = word => rtl ? '\u2068' + word + '\u2069' : word;
        const text = template.replace(/\{([^{}]+)\}|\$(\w+)/g, (_, key, concept) =>
            term(key ? t(key) : Guide.actions[concept]));
        return rtl ? '\u2066' + text + '\u2069' : text;
    }
    // 기존 한·영 본문은 직접 쓴 문장을 쓰며, 공통 실습에서는 조작과 결과를 구분한다.
    const practice = {
        ko: { save:'저장', open:'열기', set:'설정', press:'누르기', choose:'선택', click:'클릭',
            right:'오른쪽 클릭', compare:'비교', try:'응용', check:'확인', expect:'결과', hear:'듣기',
            drag:'드래그', hold:'길게 누르기' },
        en: { save:'Save', open:'Open', set:'Set', press:'Press', choose:'Choose', click:'Click',
            right:'Right-click', compare:'Compare', try:'Try', check:'Check', expect:'Result', hear:'Listen',
            drag:'Drag', hold:'Hold' },
    };
    function instruction(line) {
        const split = line.indexOf(' ');
        const op = line.slice(0, split);
        const arg = expand(line.slice(split + 1));
        if (op === 'raw') return arg;
        if (!Guide.actions) {
            const label = practice[document.documentElement.lang]?.[op];
            return label ? label + ' · ' + arg : arg;
        }
        return Guide.actions[op].replace('@', () => arg);
    }
    function detail(key) {
        const [heading, ...lines] = handbook.details[key];
        return [expand(heading), lines.map(instruction)];
    }
    // 짧은 라벨은 언어 전환 때만 만들고 애니메이션에서는 조회만 한다.
    let cache, previous;
    function translate(key) {
        const words = Guide.lessonText;
        if (previous !== words) {
            previous = words;
            cache = {
                '문의 이메일 보기':pair('문의','✉'), '본문으로':pair('↓',words[0]),
                '닫기 ×':t('닫기') + ' ×', '확대 전환':pair('확대','↔'),
                '사용 설명서':words[0], '뮤지션 사용 설명서':words[0], '튜토리얼':words[1],
                '첫 연주 튜토리얼':words[1], '첫 연주 녹음하기':pair(words[1],'녹음'),
                '문서 언어':t('언어'), '문서':words[0],
                '시작과 작업 공간': pair('시작','설정'), '악기와 샘플':pair('악기','샘플'),
                '건반과 입력 장치':pair('건반','입력 장치'), '곡 정보와 가사':pair('곡 정보','가사'),
                '채널 연주와 녹음':pair('연주','녹음'), '타임라인과 편집 기록':pair('타임라인','편집 기록'),
                '구절 반복과 변주':pair('패턴','반복'), '음높이와 보간 곡선':pair('음높이','자동화'),
                '악보와 PDF':pair('악보','PDF'), '믹서와 신호 흐름':pair('믹서','마스터'),
                '공간 배치와 출력':pair('공간 설정','출력 방식'), '저장·공유·이력 복원':pair('저장','편집 기록'),
                '끊김과 탐색 지연 줄이기':t('재생 엔진'), '목차':t('목록'), '연습 파일':pair(words[1],'파일'),
                '연주 영상':pair('연주','재생'), '배포용 AMI 악기 목록':pair('AMI','악기 목록'),
                '화면 확대': t('확대'), '시연 탐색':t('재생 위치'), '실습 순서':words[1],
                '조작 시연':words[1], '단계 다시 보기':t('반복'), '이전 단계':t('뒤로'), '다음 단계':t('앞으로'),
                '각 단계 끝에서 멈추기':pair('1 / 8','일시정지'), '연습 파일과 이용 조건':pair(words[1],'파일','MIT'),
                '내장형 곡 · 튜토리얼용':pair('①', words[1],'AMM'),
                '연결형 곡 · 아래 AMI 필요':'② AMM + AMI', 'Bell keys 악기 모음':pair('② Bell keys','AMI'),
                '● 녹음':'● ' + t('녹음'), '■ 정지':'■ ' + t('정지'), '트랙 녹음 중':'● ' + t('녹음'),
                '원본 끝음':pair('01','G4'), '잔향 센드':pair('리버브','센드'),
                '음표 안의 박':pair('음표','박'), '보간':t('변화 방식'),
                '편집 기록 저장':t('편집 기록'), '편집 기록 저장됨':pair('AMR','✓'), '프로젝트 저장됨':'AMM ✓',
                '채널 1':t('채널')+' 1', '건반 미리 듣기':t('시험 연주'), '열기':t('곡 열기'),
                '시작 박 0 · 녹음 스냅 켜짐':pair('시작 박','0','녹음 스냅','✓'),
                '정지 · 세 음표':pair('정지','C4, E4, G4'), '가로 · 시작 박 ':t('시작 박')+' ',
                '몸통을 끌어 시작 박 이동':pair('음표 이동','2 → 2.5'), '끝을 끌어 길이 변경':pair('음표 길이','0.5 → 1'),
                '길이 변경 취소 · 다시 실행':pair('실행 취소','다시 실행'), '선택 구간 · 0~4박':pair('선택 구간','0–4'),
                '전체 믹스 · WAV':pair('전체 믹스','WAV'), '길이 ':t('음표 길이')+' ', '시작  ':t('시작')+' ', '끝  ':t('끝')+' ',
                'MP4 열기': 'MP4 ↗', 'MP4 받기':'MP4 ↓',
            };
        }
        return cache[key];
    }
    return { detail, translate };
})();
