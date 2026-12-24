# 아미고 시리즈 · 0.3.0

**한국어** · [English](README.en.md) · [모든 언어](docs/readme/README.md)

휴대폰으로 드럼을 치고 컴퓨터 키보드로 멜로디를 얹어 보세요. 악기가 없어도 첫 곡을 만들 수 있습니다.

같은 음원을 여러 악기가 공유하는 AMI·AMM은 0.2.0 이상에서 여세요. 일부 화면은 0.1.4에서 촬영했습니다.

[설치 파일 받기](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [첫 연주 녹음하기](#first-take) · [연주와 편집](docs/playing.md) · [플랫폼별 화면](docs/screenshots/README.md)

[사용 설명서](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko) · [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko) · [악기 검색](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=ko) · [개인정보 처리방침](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=ko#ko)

[코드 라이선스](LICENSE) · [음악과 악기 이용 조건](MUSIC.md) · [글꼴 고지](assets/Korean-font-LICENSE.txt)

## 어떤 앱을 열까요?

- [아미고 뮤지션](#musician) — 악기를 만들고 멜로디에 반주를 더하세요.
- [아미고 인스트루먼트](#instrument) — 휴대폰으로 피아노나 드럼을 연주하세요.
- [아미고 플레이어](#player) — 곡을 듣고 재생 목록을 만드세요.

## 설치

컴퓨터용 통합 패키지에는 세 앱이 들어 있습니다. Android에는 Instrument와 Player가 따로 표시됩니다.

- **Windows 10/11** — 64비트 MSI를 설치하고 시작 메뉴에서 실행하세요. 포터블 ZIP은 압축을 모두 푼 뒤 실행하세요.
- **Linux** — Ubuntu에서는 PPA 또는 DEB를 사용하세요. Flatpak 번들은 소프트웨어 관리자로 여세요.
- **Android 8+** — 다운로드 폴더에서 APK를 열어 설치하세요.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 공식 PPA로 세 앱을 함께 설치할 수 있습니다. 알파 버전도 배포합니다.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

`add-apt-repository` 명령이 없으면 먼저 `sudo apt update`와 `sudo apt install software-properties-common`을 실행하세요.

앱 메뉴에서 실행하세요. 이후 Ubuntu의 소프트웨어 업데이트로 갱신하고 `apt policy amigo-suite`로 설치 버전과 후보를 확인하세요.

### Linux에서 한 앱만 사용하기 · AppImage x86_64

필요한 앱의 AppImage를 저장하고 실행 권한을 준 뒤 두 번 클릭하세요. 앱 메뉴와 파일 관리자의 다른 앱으로 열기 목록에 등록하려면 다운로드 폴더에서 파일명을 맞춰 실행하세요.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

같은 명령으로 등록을 해제할 수 있습니다. 대화 상자가 없다면 `--integrate`로 등록하고 `--unintegrate`로 해제하세요. 이동하거나 교체한 파일은 다시 등록하세요. [FUSE 없이 실행하기](README.dev.md#linux-appimage)

## 표시 언어 바꾸기

처음에는 시스템 언어를 따릅니다. 앱마다 언어를 따로 고를 수 있습니다. 바꾼 언어는 바로 적용되고 다음 실행에도 유지됩니다. 첫 항목을 고르면 다시 시스템 언어를 따릅니다.

- **아미고 뮤지션** — `설정 → 언어 / Language`
- **아미고 플레이어** — 컴퓨터에서는 오른쪽 클릭, Android에서는 열기 버튼을 길게 누르세요. → `언어 / Language`
- **아미고 인스트루먼트** — 악기 보관함 상단에서 선택하세요.

곡 이름과 가사, 직접 지은 악기 이름은 그대로입니다. 일부 메시지는 영어 또는 한국어로 나옵니다. 퀘냐는 실험 번역입니다.

<a name="musician"></a>

## 아미고 뮤지션

**Linux · Windows**

손뼉 소리를 녹음해 건반으로 연주해 보세요. 피아노와 드럼을 다른 채널에 녹음하면 피아노를 그대로 두고 드럼만 다시 치거나 음량을 바꿀 수 있습니다.

[ACE Music](https://acemusic.ai) · [AI로 곡과 구절 만들기](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Timeline.svg">
    <img src="docs/guide/videos/Timeline-preview.webp" width="840" alt="연주 영상 보기 · 징글벨 (1:03)">
  </picture>
</a>

[연주 영상 보기 · 징글벨 (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#demo-musician) · [MP4 · 8.2 MiB](docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 첫 연주 녹음하기

[First Light · AMM](examples/first-light.amm) · [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko)

1. **연습곡 열기** — 위의 내장형 First Light를 받으세요. 파일 → 곡 열기 / 가져오기…에서 first-light.amm을 고르면 Melody 채널과 Bell keys 악기가 준비됩니다.
2. **세 음 미리 듣기** — 악기 모드에서 Bell keys를 선택하고 Q=C4를 확인합니다. Q, E, T를 차례로 눌렀다 떼세요. 파형의 재생 커서와 건반에서 C4, E4, G4를 확인합니다.
3. **연주 채널 추가** — 연주 모드의 채널 목록에서 + 채널을 누르세요. 새 채널을 선택하고 악기 칸에서 Bell keys를 확인합니다. 두 채널이 같은 음색을 쓰며 새 채널의 음표는 비어 있습니다.
4. **첫 음부터 녹음** — 새 채널과 시작 박 0을 선택하고 녹음 스냅을 켭니다. ● 녹음을 누르면 첫 음 대기입니다. Q, E, T를 한 박 간격으로 치고 ■ 정지를 누르세요. 세 블록이 남습니다.
5. **블록 이동과 길이 편집** — 기록 모드의 가로 보기에서 G4 몸통을 오른쪽으로 반 박 끌어 시작 박을 2.5로 맞춥니다. 오른쪽 끝을 끌어 길이를 한 박으로 늘리세요. Ctrl+Z, Ctrl+Y를 차례로 눌러 길이 편집을 되돌리고 복원해 보세요.
6. **내 연주 저장** — 파일 → 다른 이름으로 저장…에서 my-first-take.amm을 입력하고 저장합니다. 이 예제의 악기는 내장되어 있습니다. 작업 기록을 저장할 때까지 곡을 열어 두세요.
7. **편집 가지 보관** — 같은 프로젝트를 연 채로 파일 → 악보 편집 기록 저장…을 선택하세요. 방금 만든 곡 옆에 my-first-take.amr로 저장합니다. AMM은 곡, AMR은 시점 사이를 오가는 기록입니다.
8. **첫 네 박을 WAV로** — 파일 → 오디오 내보내기…를 선택하세요. WAV와 스테레오, 선택 구간을 고른 뒤 시작에 0, 끝에 4를 입력합니다. 전체 믹스를 선택하고 내보내기…로 my-first-take.wav를 저장하세요.

### 네 마디로 시작하는 작곡과 편곡

`파일 → 새 곡` · Studio Kit / Studio Piano

1. 정지 상태에서 F8을 누르고 `작곡 도구`를 여세요. Studio Kit에서 한 마디를 16칸으로 나누고 C2는 1·5·9·13번, D2는 5·13번에 놓으세요. 이 마디를 세 번 더 복사하세요.
2. Studio Piano에서 C · G · Am · F를 네 박씩 넣고 아르페지오로 펼쳐 보세요. 선율에 맞는 화음도 추천받을 수 있습니다.
3. 편곡에서 연결한 구절은 함께 바뀝니다. 마지막 구절만 바꾸려면 Ctrl을 누르고 끌어 독립 사본을 만드세요.
4. 겹치는 오디오 클립은 크로스페이드로 이으세요. 한 장치의 여러 입력을 따로 녹음하고 입력마다 원하는 테이크를 고를 수 있습니다.
5. 아날로그, FM, 웨이브테이블로 소리를 만드세요. 음색이나 음량이 변하는 모양을 열 가지 곡선 중에서 골라 보세요.
6. 마스터에서 곡 전체의 통합 음량과 트루 피크를 분석한 뒤 원곡과 비교하세요.

[작곡 도구](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#studio-1) · [편곡](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#studio-2) · [신디사이저](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#studio-3)

### 악기 · 믹서

악기 가져오기…에서 AMI, SF2 또는 SF3를 열고 원하는 프리셋들을 체크한 뒤 선택한 악기 추가를 누릅니다. 트래커 파일의 악기도 여기서 추출합니다. 만든 음색은 모음 내보내기…에서 골라 AMI로 저장하세요.

베이스에 컴프레서를 켜고 사이드체인의 자체 신호를 킥 채널로 바꿉니다. 킥이 나올 때만 베이스가 살짝 줄어들도록 임계값을 내립니다. 다음 박까지 계속 작다면 릴리스를 줄여 보세요.

### [박자와 시작점](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-1)

메트로놈의 첫 표시가 강박입니다. 정지 중에도 클릭이 계속되고 녹음 대기 중 첫 음을 치면 그 순간부터 다시 셉니다.

연주에서 4/4를 고르고 메트로놈을 켜세요. 네 번의 클릭을 센 뒤 6/8로 바꿔 보세요. 6/8에서는 점4분음표 두 번이 한 마디입니다. 첫 표시와 높은 클릭이 함께 돌아오는지 확인하세요.

### [장면과 클립](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-2)

라이브 표의 행은 장면, 열은 채널입니다. 칸은 원곡의 구간을 참조합니다. 빈 칸은 장면 전환 때 해당 채널을 멈춥니다.

여러 마디가 있는 곡을 멈추고 라이브에서 장면 자동 구성 결과를 확인한 뒤 적용하세요. 빈 칸은 자동 입력으로 시작 박과 길이를 정해 채웁니다. 첫 행을 실행하고 다음 마디에 두 번째 행을 예약하세요. 경계에서 재생 표시가 옮겨갑니다. 칸 하나를 누르면 그 채널만 바뀝니다.

### [공연을 편곡으로](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-3)

공연 녹음은 실제 실행한 전환을 기록합니다. 편곡에 추가하면 곡 뒤에 음표와 음량·패닝 제어가 생깁니다. 잔향과 겹친 소리는 달라질 수 있습니다.

공연 녹음을 켜고 두 장면을 차례로 연주하세요. 페이더를 내렸다 올리고 전체 정지 후 편곡에 추가하세요. 추가한 마디를 듣고 한 번에 실행 취소한 뒤 다시 실행하세요. 채택하지 않은 공연은 곡을 닫으면 사라집니다.

### [게임 음악 전환](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-5)

긴장도에 따라 채널이 들어오고 나갑니다. 다음 장면과 반복 횟수를 정하고 조건을 켜면 경계에서 긴장도에 따라 경로가 갈립니다.

게임 상태를 켜고 드럼 기준을 0.7로 설정하세요. 긴장도를 0.6에서 0.7로 올리세요. 전환을 2박으로 놓고 열 가지 곡선 중 Linear와 Ease를 비교하세요. 등전력 전환의 중간 음량을 듣고 피크를 확인하세요. ✦로 배경 위에 짧은 구절을 한 번 재생하세요. 일반 플레이어에서는 기본 편곡이 들립니다.

[엔진에서 실시간 제어](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-9) · [Godot · Unity · Unreal](engines/README.md)

### [보컬 음정 편집](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-6)

보컬에서 독창을 가져와 자동 분석하면 실제 음정 선과 목표 음 블록이 보입니다. 50 ms 미만이거나 불확실한 음은 건너뜁니다.

조성을 자동 선택한 뒤 자동 보정을 누르세요. 블록을 위아래로 끌고 보정 강도와 도달 시간을 조절하세요. 비브라토 100%는 원래 떨림을 유지합니다. 원음과 보정음을 비교하고 새 채널에 추가하세요. 음표로 변환하면 선택한 악기가 현재 박부터 목표 음을 연주합니다.

### [파트 분리](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-7)

HPSS는 타격음과 지속음을 나눕니다. 보컬만 추출하는 기능은 아닙니다. ACE-Step Base는 설치된 로컬 모델로 선택한 파트를 추정합니다.

10분 이하의 곡을 가져와 HPSS 결과를 따로 들어 보세요. 모델이 있다면 드럼 하나만 선택해 분리하고 같은 구간을 비교하세요. 약한 결과는 경고를 확인하세요. 원음이 섞이거나 음이 빠질 수 있으니 필요한 파트만 새 채널에 추가하세요. 기본 모드는 원음의 타이밍과 좌우 배치를 살립니다. AI 결과가 너무 약하면 드럼과 베이스는 신호 분석만으로 만든 HPSS 후보를 따로 표시합니다. 모델 결과만 들으려면 ‘ACE-Step’ 버튼을 선택하세요.

### [라이브러리와 공유](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-8)

내 파일에서 폴더를 등록하면 바로 아래의 AMI, AMM, AML을 검색할 수 있습니다. 공식 다운로드는 연결된 파일도 받고 크기와 SHA-256을 확인합니다.

GitHub 목록에서 Disco Shark의 출처와 이용 조건을 확인하고 내려받으세요. ArcadeBand도 함께 받습니다. 다른 이름으로 저장해 편집하세요. 공유할 파일과 연결 파일은 같은 폴더에 두세요. 악기와 가사까지 배포 권한을 확인하고 출처와 조건을 적으세요. 공유 폴더 만들기는 로컬 사본만 만들며 업로드하지 않습니다.

<a name="ai"></a>

### AI로 곡과 구절 만들기

데스크톱에서 `AI → 설치 및 연결…`을 여세요. 연동 기능만 포함됩니다. 모델과 외부 도구 없이도 녹음, 편집, 재생이 가능합니다.

[ACE Music](https://acemusic.ai) V1 Flash — 새 기악곡을 만들거나 파트를 편집하려면 [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)를 설치하세요. [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) 제5조와 부록 A를 확인하고 약관과 다운로드에 동의한 뒤 `이 기기에 Flash 설치`와 `서비스 시작 / 연결`을 차례로 누르세요.

**Lego** — 선율을 더하거나 구간을 바꾸려면 [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5)와 [기본 모델](https://huggingface.co/ACE-Music/acestep-v15-base)의 조건을 확인하세요. 연산 장치와 설치 위치를 고르고 약관에 동의한 뒤 설치하세요. 기존 환경은 폴더로 연결할 수 있습니다.

모델은 공식 배포처에서 기기로 직접 받습니다. 아미고의 MIT 라이선스는 외부 도구와 모델에 적용되지 않습니다. [AI · MCP](docs/ai-integration.md)

### 저장하고 공유하기

재생을 멈추고 `파일 → 오디오 내보내기…`에서 `전체 곡`과 `전체 믹스`를 고르세요. MP3, WAV, FLAC, Ogg로 저장하면 아미고 없이도 들을 수 있습니다.

악보 모드에서 악기 채널을 골라 A4 페이지를 확인합니다. 폭에 맞춤으로 보고 PDF 저장…을 누르면 선택한 파트의 모든 페이지가 벡터 PDF로 저장됩니다. 표시는 4/4와 16분음표 격자를 사용합니다.

[건반](docs/playing.md#pc-키보드-연주) · [음표 편집](docs/playing.md#타임라인-탐색) · [가사](docs/playing.md#곡-정보와-가사) · [믹서](docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## 아미고 인스트루먼트

**Android · Linux · Windows**

피아노, 드럼, 베이스 기타, 플루트를 터치하면 누른 곳이 빛나고 위에 음 이름이 나옵니다. 새 악기를 만들 때 내 사진에 터치 영역을 그리세요. 연주 중에는 모서리의 연필을 길게 눌러 편집하세요.

![드럼을 눌렀을 때의 C2 표시](docs/screenshots/instrument-drums.png)

### 휴대폰으로 드럼 녹음하기

1. 컴퓨터와 휴대폰을 같은 네트워크에 연결하세요. 컴퓨터의 뮤지션에서 `입력 장치 → 연결 열기`를 켜고 휴대폰에서 `뮤지션에 연결`을 눌러 컴퓨터를 고르세요. 연결되면 컴퓨터에서 소리가 납니다.
2. 양쪽의 확인 번호가 일치할 때만 컴퓨터에서 `연결 승인`을 누르세요.
3. `입력 장치 → 영역 편집…`에서 휴대폰을 고르세요. `연주 대상`을 Studio Kit 채널로 지정하고 `적용`을 누르세요.
4. 휴대폰에서 드럼 세트를 열고 뮤지션의 `연주` 모드에서 녹음을 누르세요. 첫 타격부터 기록됩니다.

컴퓨터에서 인스트루먼트를 실행하면 기본 브라우저가 열립니다. 직접 만든 악기는 그 브라우저에 보관됩니다.

### [휴대폰으로 합주](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#learn-4)

PC에서 연결을 승인해도 패드 권한은 기본적으로 꺼져 있습니다. 자동 선택은 첫 배정 채널을 고릅니다. 전체 권한은 장면 전환과 전체 정지도 허용합니다.

인스트루먼트를 연결하고 한 채널만 허용하세요. 휴대폰에서 라이브 패드를 열고 칸을 누른 뒤 페이더를 움직이세요. PC에서 해당 채널만 바뀌는지 확인하세요. 재연결 후에도 배치를 확인하고 새 기기에는 권한을 다시 지정하세요.

[악기](docs/playing.md#터치-악기) · [입력 장치](docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## 아미고 플레이어

**Android · Linux · Windows**

[시차 엽서](samples/modules/parallax-postcard.amm)를 받아 폴더 버튼으로 여세요. 음표가 중앙선을 지날 때 빛납니다. AMM 외에 MIDI, MOD, XM, S3M, IT도 들을 수 있습니다.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Player.svg">
    <img src="docs/guide/videos/Player-preview.webp" width="610" alt="연주 영상 보기 · 밤 열 시의 해안선 (3:39)">
  </picture>
</a>

[연주 영상 보기 · 밤 열 시의 해안선 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko#demo-player) · [MP4 · 25.5 MiB](docs/guide/videos/AmigoPlayer.mp4)

아미고 플레이어의 재생 목록을 열고 곡을 추가합니다. 행을 끌어 순서를 정한 뒤 AML로 저장하세요. 상대 경로를 쓴 목록은 폴더 구조를 보존해 AMM 및 연결된 AMI와 함께 전달합니다. 자동 재생이 건너뛴 곡은 경고 아이콘에 마우스를 올려 이유를 확인하세요.

목록에서 +로 곡을 추가하고 반복이나 순서 섞기를 켜세요. 메뉴에서 목록을 저장할 수 있습니다. AML을 열면 현재 목록이 교체되고 첫 곡부터 재생됩니다.

컴퓨터에서는 오른쪽 클릭, Android에서는 열기 버튼을 길게 누르세요. → `재생 목록 저장…`

Android에서는 화면을 잠가도 음악이 이어집니다. 잠금 화면에서 제어하고 최근 앱에서 플레이어를 닫아 종료하세요.

## 샘플 곡 듣기

악기가 모두 들어 있어 AMM 파일 하나만으로 플레이어에서 듣거나 뮤지션에서 편집할 수 있습니다.

- [징글벨](samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — 밴조와 스틸 드럼이 주고받는 캐럴입니다. 영어와 한국어 가사가 함께 나옵니다.
- [밤 열 시의 해안선](samples/modules/bayshore-2200.amm) (7.5 MB) — 베이스와 신시사이저가 이끄는 시티팝으로 밤바다를 달려 보세요.
- [사의 찬미](samples/modules/saui-chanmi.amm) (9.6 MB) — 클라리넷이 노래하고 피아노가 왈츠를 연주합니다. 가사는 음절마다 색이 바뀝니다.
- [사탕요정의 춤](samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 〈호두까기 인형〉에서 첼레스타와 손가락으로 뜯는 현악기 소리를 들어 보세요. 구절마다 해설이 나옵니다.
- [백조의 호수 · 제2막 정경](samples/modules/swan-lake-scene.amm) (89.2 MB) — 하프 위로 오보에가 주제를 연주합니다. 제2막 정경을 25개 채널로 나눴습니다.
- [새벽의 분기선](samples/modules/switchyard-at-dawn.amm) (0.7 MB) — 당김음으로 연주하는 베이스에 신시사이저가 답합니다.
- [시차 엽서](samples/modules/parallax-postcard.amm) (0.8 MB) — 엇박으로 울리는 오르간에 스테레오 패드가 겹칩니다.
- [Tracker Three · 악기별 시연](samples/modules/tracker-three-solo.amm) (1.5 MB) — 악기 70개를 하나씩 들으며 가사에 표시되는 이름을 확인하세요.
- [밤의 중계소](samples/modules/night-relay.amm) (0.5 MB) — 0:58에 리드 음이 위로 미끄러집니다.
- [유리 궤도](samples/modules/glass-orbit.amm) (0.5 MB) — 1:31에 킥이 멈추고 베이스와 합창이 남습니다.
- [바람의 편지](samples/modules/letters-on-the-wind.amm) (0.2 MB) — 첫 여덟 마디에서 기타와 종이 번갈아 연주합니다.
- [빛의 경로 · AML](samples/modules/light-routes.aml) (113 B) — 이 재생 목록과 바로 위 세 곡을 같은 폴더에 저장하세요.

[곡별 출처와 이용 조건](MUSIC.md)

## 어떤 파일을 보관해야 하나요?

| 파일 | 용도      | 함께 보관할 것                                |
|------|-----------|-----------------------------------------------|
| AMM  | 편집할 곡 | 외부 악기를 연결했다면 해당 AMI가 필요합니다. |
| AMI  | 악기 모음 | 곡과 악기 모음의 상대 경로를 유지하세요.      |
| AML  | 재생 목록 | 곡의 경로만 담겨 있어 음악 파일도 필요합니다. |
| AMR  | 편집 기록 | 같은 이름의 AMM 옆에 두면 기록이 복원됩니다.  |

> 편집 기록이 필요 없으면 AMR만 삭제해도 됩니다. AMM에 저장한 곡은 계속 재생하고 편집할 수 있습니다.

외부 악기까지 한 파일에 담아 보내려면 `파일 → 음원 내장 사본 저장…` 메뉴를 선택하세요.

## 도움이 필요할 때

- 소리가 안 나면 글자 입력칸 밖을 클릭하고 다시 연주하세요. 오디오 → 재생 출력 설정에서 장치 기본값을 적용해 보세요. 상단 메인 볼륨, 00 곡 제어의 전체 음소거, 채널의 음소거·솔로, 운영체제의 출력 장치를 차례로 확인하세요.
- 파일 관리자에서 AMM을 열거나 공유 대상으로 아미고 플레이어를 선택하세요. 목록에 앱이 안 보이면 플레이어의 폴더 버튼으로 여세요. AML에 경고가 생기면 길게 눌러 음악 폴더 연결…에서 곡 폴더 접근을 허용합니다. 화면을 닫아도 재생은 계속됩니다. 알림의 미디어 카드에서 일시정지하거나 종료할 수 있습니다. 보이는 버튼은 기기마다 다를 수 있습니다.
- 잘못 편집했다면 Ctrl+Z로 되돌리거나 `기록 → 편집 기록`에서 돌아갈 시점을 고르세요.
- GitHub에서 곡이나 영상의 정보만 보이면 다운로드 버튼을 누르세요.

## 브라우저에서 배우기

- [사용 설명서](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko) — 연주 영상과 함께 편집 화면을 살펴보세요.
- [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko) — 건반 입력부터 곡 저장까지 8단계 애니메이션을 따라 하세요.
- [악기 검색](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=ko) — 원하는 음색을 찾아 AMI 악기 모음을 받으세요.

인터넷 없이 보려면 [전체 저장소 ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)을 풀고 `docs/guide`에서 `index.html`, `tutorial.html`, `instruments.html`을 브라우저로 여세요. 영상과 연습곡이 작동하도록 폴더 구조를 유지하세요.

[개인정보 처리방침](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=ko#ko) · [개발과 빌드](README.dev.md)
