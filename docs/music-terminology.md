# 아미고 음악 용어 번역 기준

[설명서의 공통 용어](guide/terms.json) · [사용자 가이드](playing.md) · [문서 번역과 검사](../README.dev.md#매뉴얼-빌드와-검사)

2026년 12월에 세 앱의 주요 음악 제작 용어를 검토했다. 이 문서에서 사전과 교재는 해당 표제어의 근거로만 사용한다. 표준 번역을 확인하지 못한 전문어에는 영어 또는 현지에서 쓰는 외래어를 남긴다. 번역 배열의 길이는 원어민 감수 여부를 나타내지 않는다.

## 화면에서 먼저 확인할 것

- **연주 · 재생 · 녹음 · 기록 · 편집 기록**을 구분한다. 연주는 실시간으로 악기를 다루는 모드다. 녹음 버튼은 입력을 기록한다. 기록 모드에서는 이미 기록된 음표와 명령을 편집한다. 편집 기록은 실행 취소 이력이다.
- **박 · 마디 · 박자표**는 서로 다르다. 4/4에서 한 박 이동, 한 마디 이동, 6/8로 변경을 각각 시험한다. 6/8의 메트로놈 클릭은 점4분음표 단위다. [Ableton의 마디 설명](https://learningmusic.ableton.com/ko/make-beats/bars.html)
- **녹음 스냅**은 실시간 입력의 시작과 끝을 격자에 맞추므로 녹음 시 퀀타이즈에 해당한다. **스냅**은 편집 중 격자 맞춤을 가리킨다. [Live의 MIDI 녹음](https://www.ableton.com/en/manual/recording-new-clips/)
- **기준음**은 샘플 원래 음높이에 대응하는 음이다. **첫 음**은 키보드 영역의 시작 키에 배정할 음이다. **입력 세기**는 개별 음의 벨로시티다. 키를 누른 뒤의 압력이나 믹서 음량과 구분한다. [Renoise 샘플 매핑](https://tutorials.renoise.com/wiki/Sampler_Keyzones)
- **원샷 · 게이트 · 반복**은 샘플 재생 방식이다. 게이트는 키를 누른 동안 재생하며, 신호가 임계값을 넘을 때 열리는 믹서의 노이즈 게이트와 구별한다. [Live 악기 설명](https://www.ableton.com/en/live-manual/11/live-instrument-reference/)
- **패턴 · 채널 · 트랙**은 화면의 대상을 따라 옮긴다. Tracker는 음악 편집 방식 또는 도구를 뜻한다. 위치 추적이나 음성 추적이라는 번역은 피한다. [Renoise 트래커 인터페이스](https://tutorials.renoise.com/wiki/Tracker_Interface)
- **컴프레서**의 압축비, 임계값, 보상 게인은 각각 비율, dB, dB를 조절한다. 딜레이의 피드백은 지연 신호를 되돌리는 양이고, 효과음 비율은 원음과 처리음 사이의 혼합 비율이다. [Live 오디오 효과 설명](https://www.ableton.com/en/manual/live-audio-effect-reference/)

## 언어별 검토 근거와 적용 범위

공통 대조 자료로 [Audacity 번역](https://github.com/audacity/audacity/tree/Audacity-3.7.7/locale)을 사용했다. 로컬에 설치된 3.7.7의 한국어, 일본어, 중국어 간체·번체, 스페인어, 베트남어, 인도네시아어, 독일어, 프랑스어, 아랍어, 히브리어, 카탈루냐어, 웨일스어, 바스크어 메시지 목록에서 해당 항목이 있는 경우에만 비교했다. 파형 편집과 MIDI 입력에서 뜻이 다른 단어는 기능별로 판단했다.

### 제작 도구 및 음악 교육 자료

- **한국어·영어** — 한국어 모드명 ‘기록’은 유지한다. 영어에서는 녹음 버튼을 Record, 기록 모드를 Edit, 편집 이력을 Edit history로 분리한다.
- **일본어** — 노트 편집과 재생 방식은 ノート, ベロシティ, ワンショット, ゲート를 쓴다. [Live 일본어 설명서](https://www.ableton.com/ja/live-manual/12/live-instrument-reference/)
- **중국어 간체·번체** — 拍, 小节/小節, 拍号/拍號를 구별한다. 벨로시티는 力度, 번체 파형 편집의 envelope는 波封으로 표시한다. [Logic Pro 박자표 설명](https://support.apple.com/zh-cn/guide/logicpro/lgcp6409cfb7/mac) · [Ableton Move 중국어판](https://cdn-resources.ableton.com/resources/pdfs/move-manual/1/2024-12-13/move1-manual-zh-cn.pdf#page=95)
- **스페인어** — pulso, compás, indicación de compás를 구별하고 MIDI의 velocidad는 템포와 구별한다. [Ableton의 MIDI 용례](https://help.ableton.com/hc/es/articles/360019144299-Preguntas-frecuentes-sobre-el-azar-Chance-de-notas-y-velocidades) · [Cubase의 녹음 시 퀀타이즈](https://archive.steinberg.help/cubase_elements_le_ai/v9.5/es/Cubase_Elements_LE_AI_9_5_Manual_de_operaciones_es.pdf#page=185)
- **베트남어·인도네시아어** — phách / ô nhịp / số chỉ nhịp, ketukan / birama / tanda birama를 구별한다. 베트남어에서는 입력 세기를 lực nhấn으로 풀어 쓰고, 인도네시아어에서는 압력과 혼동하지 않도록 Velocity를 사용한다. [베트남어 MIDI 자료](https://chipstack.vn/kien-thuc/giao-thuc-midi-hieu-ung-dung-trong-he-thong-nhung/)
- **독일어·프랑스어** — Anschlagstärke와 vélocité는 건반 세기를 뜻한다. 프랑스어의 mesure는 마디 이동에, chiffrage de mesure는 박자표 선택에 쓴다. [Live 독일어판](https://www.ableton.com/de/live-manual/12/live-instrument-reference/) · [Move 프랑스어판](https://www.ableton.com/fr/move/manual/) · [Musicca](https://www.musicca.com/dictionary/french/mesure)
- **아랍어·히브리어** — 무대에서의 연주와 파일 재생을 구분한다. 파형은 각각 شكل الموجة, צורת גל이다. 숫자와 라틴 문자 단위가 섞인 문구는 실제 화면에서도 읽는 순서를 확인한다. [아랍어 리듬 설명](https://learningmusic.ableton.com/ar/make-beats/beat-and-tempo.html) · [히브리어 Cubase 교육 자료](https://www.bpm-music.com/cubase-beginner-guide/)
- **카탈루냐어·웨일스어·바스크어·아이슬란드어** — 파형에 forma d’ona, tonffurf, uhin-forma, bylgjuform을 사용한다. 박자표는 마디와 구분한다. [카탈루냐어 악보 설명](https://www.santjust.org/pomdeflors/informatius/La%20partitura.pdf#page=17) · [웨일스어 음악 용어집](https://www.eduqas.co.uk/media/fnakqelc/cerddoriaeth-rhestr-termau-terfynol.pdf) · [아이슬란드어 악보 예시](https://geymd.arnastofnun.is/ismus/data/76ba6530-fd2a-4b80-a602-37859f18ed85/filename.pdf#page=76)

### 현지 용례가 제한적이거나 감수가 더 필요한 언어

- **마오리어** — Te Aka의 [taki](https://maoridictionary.co.nz/word/7273), [tapa](https://maoridictionary.co.nz/word/7446), [tohu rere](https://maoridictionary.co.nz/word/51768)를 각각 박, 마디, 박자표에 적용한다.
- **광둥어·민남어** — 광둥어에서는 홍콩식 번체와 구어체를 유지하고, 민남어의 박은 [대만 교육부 사전](https://sutian.moe.edu.tw/zh-hant/su/3957/)에 따라 phik으로 쓴다. 민남어 표기와 전문어는 추가 감수가 필요하다.
- **아이누어·세부아노어** — 아이누어의 음악 제작 용어에는 일본어 차용 표기와 일본어 대체 문구가 포함된다. [국립 아이누 민족박물관 자료](https://ainugo.nam.go.jp/pages/about_dic.html)는 언어 자료이며 DAW 표준은 아니다. 세부아노어는 [kumpas](https://cebuano.pinoydictionary.com/word/kumpas/)를 박에 적용했다.
- **위구르어·우르두어·신디어** — 서양식 박자표와 전통 장단을 그대로 대응시키지 않는다. 현지 표기와 영어 기술어를 병용한다. 특히 위구르어 제작 소프트웨어의 전문 용례는 추가 확인이 필요하다. [우르두어 운율 용어](https://www.rekhtadictionary.com/meaning-of-maatraa?lang=ur) · [신디어의 탈 설명](https://encyclopediasindhiana.org/article.php?Dflt=%D8%AA%D8%A7%D9%84+%28+%D9%88%DA%84%D8%AA+%29)
- **라틴어·퀘냐어** — 두 언어 모두 실험 번역이다. 현대 DAW의 표준 어휘로 간주하지 않는다. 퀘냐어에서 [palta](https://eldamo.org/content/words/word-3169405565.html)는 음악의 박을 가리키는 근거가 없어 beat로 교체했다. [Eldamo 음악 관련 어휘](https://eldamo.org/content/words/word-1069406749.html)
