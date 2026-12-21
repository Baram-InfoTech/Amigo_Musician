# 아미고 시리즈

**한국어** · [English](README.en.md) · [다른 언어 24개](docs/readme/README.md)

이 안내는 **0.2.1** 기준입니다. 같은 음원을 공유하는 새 AMI·AMM 파일은 0.2.0 이상에서 열어 주세요. 일부 화면은 0.1.4에서 촬영했습니다.

휴대폰으로 드럼을 치고, 컴퓨터 키보드로 멜로디를 얹어 한 곡을 만들어 보세요. 악기 없이도 시작할 수 있습니다. 음악을 듣고 싶다면 플레이어에서 곡을 바로 열어 보세요.

[설치 파일 받기](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [첫 연주 따라 하기](#첫-연주-녹음하기) · [연주와 편집 가이드](docs/playing.md) · [플랫폼별 화면](docs/screenshots/README.md)

[사용 설명서](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko) · [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko) · [악기 검색](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=ko) · [개인정보 처리방침](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=ko#ko)

[코드 라이선스](LICENSE) · [음악과 악기 이용 조건](MUSIC.md) · [글꼴 고지](assets/Korean-font-LICENSE.txt)

[ACE Music](https://acemusic.ai) · 데스크톱 뮤지션에서 선택적으로 사용할 수 있는 로컬 작곡 기능입니다. [설치와 이용 조건](#ai로-곡과-구절-만들기)

## 어떤 앱을 열까요?

- **[아미고 뮤지션](#아미고-뮤지션)** — 악기를 만들거나 멜로디에 반주를 더하고 싶을 때
- **[아미고 인스트루먼트](#아미고-인스트루먼트)** — 휴대폰으로 피아노나 드럼을 연주하고 싶을 때
- **[아미고 플레이어](#아미고-플레이어)** — 음악을 듣거나 좋아하는 곡을 모아 재생 목록을 만들 때

## 설치

컴퓨터용 통합 패키지에는 세 앱이, Android에는 인스트루먼트와 플레이어가 들어 있습니다. Linux에서는 앱을 하나씩 받을 수도 있습니다.

- **Windows 10·11** — 64비트용 MSI 파일을 열고 설치한 뒤 시작 메뉴에서 원하는 앱을 실행하세요. 포터블 ZIP을 받았다면 압축을 모두 풀고 폴더 안의 앱을 실행하세요.
- **Linux** — Ubuntu에서는 아래 PPA 설치 방법을 따르거나 DEB 파일을 받으세요. Flatpak을 사용한다면 Flatpak 번들을 소프트웨어 관리자로 여세요.
- **Android 8 이상** — 휴대폰의 다운로드 폴더에서 APK 파일을 열어 설치하세요. 설치 후 앱 목록에 두 앱이 따로 나타납니다.

### Ubuntu에서 Launchpad PPA로 설치하기

Ubuntu 24.04 LTS와 26.04 LTS의 **amd64(x86-64)** 환경에서는 [아미고 공식 PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo)로 뮤지션, 인스트루먼트, 플레이어를 한 번에 설치할 수 있습니다. 이 저장소에는 알파 버전도 올라옵니다.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

설치 후 앱 메뉴에서 원하는 앱을 여세요. 이후에는 Ubuntu의 소프트웨어 업데이트로 새 버전을 받을 수 있습니다. 설치된 버전과 업데이트 후보는 `apt policy amigo-suite`로 확인하세요.

`add-apt-repository` 명령을 찾을 수 없다면 `sudo apt update`와 `sudo apt install software-properties-common`을 먼저 실행하세요.

### Linux에서 한 앱만 실행하기

릴리스에 AppImage가 있으면 x86_64용 `Musician`, `Player`, `Instrument` 중 필요한 파일만 받으세요. 계속 사용할 폴더에 두고 파일 속성에서 실행을 허용한 다음 두 번 클릭하세요. 인스트루먼트는 기본 웹 브라우저에서 열립니다.

앱 메뉴와 파일 관리자의 **다른 앱으로 열기**에 추가하려면 받은 폴더에서 아래처럼 실행하세요. 파일명은 받은 버전에 맞추세요.

```sh
chmod +x Amigo-Player-0.2.0-x86_64.AppImage
./Amigo-Player-0.2.0-x86_64.AppImage --desktop-integration
```

같은 명령으로 등록을 해제할 수 있습니다. 대화 상자가 없는 환경에서는 `--integrate`로 등록하고 `--unintegrate`로 해제하세요. 파일을 옮기거나 교체했다면 새 파일에서 다시 등록하세요. [FUSE 없이 실행하는 방법과 필요한 도구](README.dev.md#linux-appimage)

## 표시 언어 바꾸기

처음에는 시스템의 언어 설정을 따릅니다. 앱마다 다른 언어를 선택할 수 있고, 변경한 언어는 바로 적용되어 다음 실행에도 유지됩니다.

- **뮤지션** 상단의 **설정 → 언어 / Language** 메뉴를 엽니다.
- **플레이어** 화면을 오른쪽 클릭하거나 Android에서 길게 눌러 **언어 / Language** 메뉴를 엽니다.
- **인스트루먼트** 악기 보관함 상단에서 언어를 고릅니다.

자동 선택으로 돌아가려면 목록 첫 항목을 고르세요. 곡 이름, 가사, 직접 지은 악기 이름은 그대로 유지됩니다. 일부 고급 설정과 메시지는 영어 또는 한국어로 나옵니다. 엘프어는 퀘냐(Quenya)를 사용한 실험 번역입니다.

## 아미고 뮤지션

**Linux · Windows**

손뼉 소리를 녹음해 건반마다 다른 높이로 연주하거나, 내장 피아노로 멜로디를 만들어 보세요. 피아노와 드럼을 각각 다른 **채널**에 녹음하면 피아노는 그대로 두고 드럼만 다시 치거나 음량을 바꿀 수 있습니다.

<a href="https://baram-infotech.github.io/Amigo_Musician/?lang=ko#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Timeline.svg">
    <img src="docs/guide/videos/Timeline-preview.webp" width="840" alt="아미고 뮤지션 세로 타임라인에서 징글벨 연주 보기">
  </picture>
</a>

[연주 영상 보기 · 징글벨 (1:03)](https://baram-infotech.github.io/Amigo_Musician/?lang=ko#demo-musician) · [MP4 · 8.2 MiB](docs/guide/videos/AmigoTimeline.mp4)

### AI로 곡과 구절 만들기

데스크톱 뮤지션의 **AI → 설치 및 연결…** 메뉴에서 필요한 모델만 준비하세요. 연동 코드는 기본으로 들어 있습니다. 모델이나 외부 실행 도구는 앱과 함께 설치되지 않습니다. AI를 사용하지 않아도 녹음과 편집, 재생이 가능합니다.

- **ACE Music V1 Flash**로 새 기악곡을 만들거나 파트를 편집할 수 있습니다. [공식 CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)를 설치하고 [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)의 제5조와 부록 A까지 확인하세요. 약관과 다운로드에 동의한 뒤 **이 기기에 Flash 설치** → **서비스 시작 / 연결** 순으로 진행하세요.
- **Lego**로 현재 곡에 선율을 추가하거나 구간을 바꿀 수 있습니다. [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5)와 [Base 모델](https://huggingface.co/ACE-Music/acestep-v15-base)의 이용 조건을 확인하고 연산 장치와 설치 위치를 선택하세요. 약관과 설치에 동의한 뒤 설치 버튼을 누르세요. 이미 설치한 환경은 폴더로 연결할 수 있습니다.

모델은 공식 배포처에서 기기로 직접 받습니다. 아미고 연동 코드의 MIT 라이선스는 외부 도구와 모델에 적용되지 않습니다. [필요한 도구와 MCP 사용법](docs/ai-integration.md)을 확인하세요.

### 첫 연주 녹음하기

[연습곡 First Light 받기](examples/first-light.amm) · [화면으로 따라 하는 8단계 튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko)

1. **연습곡을 여세요.** 받은 파일을 **파일 → 곡 열기 / 가져오기**에서 선택하세요. 연습곡에 악기가 들어 있어 바로 연주할 수 있습니다.
2. **세 음을 들어 보세요.** **악기**에서 **Bell keys**를 고르고 건반 위 표시가 **Q = C4**인지 확인하세요. 컴퓨터 키보드의 **Q, E, T**를 차례로 누르면 도, 미, 솔이 울립니다.
3. **빈 채널을 만드세요.** **연주 → 채널 목록 → + 채널**을 누르세요. 기존 멜로디는 01에 두고 새로 생긴 02 채널의 악기를 **Bell keys**로 맞추세요.
4. **원곡에 맞춰 연주하세요.** 시작 박을 **0**으로 맞추고 **녹음 스냅**을 켜세요. **녹음**을 누르면 첫 음을 기다립니다. **Q, E, T**를 한 박씩 띄워 누른 뒤 **정지**하세요. 02 채널에 음표 세 개가 보이면 성공입니다.
5. **마지막 음을 늘려 보세요.** **기록** 모드의 가로 보기에서 마지막 음표 **G4**의 오른쪽 끝을 끌어 길게 만드세요. **처음**으로 돌아가 재생하면 원곡과 내 연주가 함께 들립니다.

### 저장하고 공유하기

- **나중에 다시 편집하려면** 파일 메뉴의 **다른 이름으로 저장**을 선택하세요. 원래 연습곡도 그대로 남습니다.
- **다른 사람에게 들려주려면** 재생을 멈추고 파일 메뉴의 **오디오 내보내기**를 선택하세요. **전체 곡**과 **전체 믹스**를 고른 뒤 MP3, WAV, FLAC, Ogg 중 하나로 저장하면 아미고가 없는 사람도 들을 수 있습니다.
- **악보를 인쇄하려면** 악보 모드에서 원하는 채널을 고르고 **PDF 저장**을 누르세요.

[건반과 단축키](docs/playing.md#pc-키보드-연주) · [음표 편집](docs/playing.md#타임라인-탐색) · [가사 넣기](docs/playing.md#곡-정보와-가사) · [악기별 음량 조절](docs/playing.md#믹서와-곡선-편집)

## 아미고 인스트루먼트

**Android · Linux · Windows**

**악기 보관함**에서 피아노, 드럼, 베이스 기타, 플루트를 골라 화면을 눌러 보세요. 누른 자리에 빛이 나고 사진 위쪽에 음 이름이 표시됩니다. **+ 새 악기**에서는 내 사진 위에 소리가 날 영역을 직접 그릴 수 있습니다. 연주 중에는 모서리의 연필 버튼을 길게 눌러 편집하세요.

![드럼 세트의 베이스 드럼을 누른 위치와 화면 위쪽의 C2 표시](docs/screenshots/instrument-drums.png)

### 휴대폰으로 드럼 녹음하기

1. 컴퓨터와 휴대폰을 같은 네트워크에 연결하세요. 컴퓨터의 뮤지션에서 **입력 장치 → 연결 열기**를 누르세요.
2. 휴대폰의 인스트루먼트에서 **뮤지션에 연결**을 눌러 컴퓨터를 고르세요. 양쪽의 확인 번호가 같으면 컴퓨터에서 **연결 승인**을 누르세요.
3. 뮤지션에서 **Studio Kit**을 쓰는 채널을 준비하세요. **입력 장치 → 영역 편집**에서 연결한 휴대폰을 고르고, **연주 대상**을 그 채널로 지정한 뒤 **적용**하세요.
4. 휴대폰에서 드럼 세트를 열고 두드려 보세요. 연결 중에는 **컴퓨터에서 소리가 납니다**. 뮤지션의 **연주** 모드에서 녹음을 누르면 드럼을 친 순간부터 기록됩니다.

컴퓨터에서 인스트루먼트를 실행하면 기본 브라우저가 열립니다. 직접 만든 악기는 해당 브라우저에 보관됩니다.

[터치 악기 편집](docs/playing.md#터치-악기) · [여러 장치로 합주하기](docs/playing.md#여러-장치로-합주하기)

## 아미고 플레이어

**Android · Linux · Windows**

[시차 엽서](samples/modules/parallax-postcard.amm)를 받아 폴더 모양의 **곡 열기** 버튼으로 열어 보세요. 음표가 가운데 선을 지날 때마다 밝게 빛납니다. AMM 외에도 MIDI와 MOD, XM, S3M, IT 같은 음악 파일을 들을 수 있습니다.

<a href="https://baram-infotech.github.io/Amigo_Musician/?lang=ko#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Player.svg">
    <img src="docs/guide/videos/Player-preview.webp" width="610" alt="아미고 플레이어에서 밤 열 시의 해안선 재생 영상 보기">
  </picture>
</a>

[연주 영상 보기 · 밤 열 시의 해안선 (3:39)](https://baram-infotech.github.io/Amigo_Musician/?lang=ko#demo-player) · [MP4 · 25.5 MiB](docs/guide/videos/AmigoPlayer.mp4)

- **여러 곡 이어 듣기** — 재생 목록 버튼을 누르고 **+** 버튼으로 곡을 추가하세요. 곡을 끌어 순서를 바꾸거나 목록 반복과 순서 섞기를 켤 수 있습니다.
- **목록 저장하기** — 컴퓨터에서는 플레이어를 오른쪽 클릭하고, Android에서는 열기 버튼을 길게 눌러 **재생 목록 저장**을 선택하세요. 저장한 목록을 열면 현재 목록이 바뀌고 첫 곡부터 재생됩니다.
- **휴대폰에서 듣기** — 화면을 잠가도 음악이 이어집니다. 알림이나 잠금 화면에서 재생을 조절할 수 있습니다. 최근 앱에서 플레이어를 닫으면 재생이 끝납니다.

<!-- songs -->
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
<!-- /songs -->

## 어떤 파일을 보관해야 하나요?

| 파일 | 용도      | 함께 보관할 것                                  |
|------|-----------|-------------------------------------------------|
| AMM  | 편집할 곡 | 외부 악기를 연결했다면 해당 AMI가 필요합니다.   |
| AMI  | 악기 모음 | 곡과 악기 모음의 폴더 위치를 유지하세요.        |
| AML  | 재생 목록 | 곡의 위치만 담겨 있어 음악 파일도 필요합니다.   |
| AMR  | 편집 기록 | 같은 이름의 AMM 옆에 두면 편집 기록이 열립니다. |

> **참고** — 이전 편집 기록을 보관할 필요가 없다면 AMR 파일은 삭제해도 됩니다. AMM에 저장한 곡은 그대로 재생하고 편집할 수 있습니다.

외부 악기를 쓰는 곡을 한 파일로 보내려면 뮤지션에서 **파일 → 음원 내장 사본 저장**을 선택하세요.

## 도움이 필요할 때

- **건반을 눌러도 소리가 안 나요.** 글자 입력칸 밖을 클릭한 뒤 다시 연주해 보세요. 뮤지션 하단의 **출력 장치**에서 스피커나 헤드폰을 확인하고 메인 볼륨과 채널 음소거도 살펴보세요.
- **Android에서 곡이 열리지 않아요.** 파일 관리자 대신 플레이어의 **곡 열기**에서 파일을 선택하세요. 목록의 곡을 찾지 못하면 **음악 폴더 연결**에서 실제 곡이 든 폴더를 지정하세요.
- **연주를 잘못 편집했어요.** **Ctrl+Z**로 되돌리거나 **기록 → 편집 기록**에서 돌아갈 시점을 선택하세요.

GitHub에서 곡이나 영상의 파일 정보만 보이면 다운로드 버튼을 누르세요.

## 브라우저에서 배우기

- [사용 설명서](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ko) — 연주 영상과 함께 편집 화면을 살펴보세요.
- [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ko) — 건반 입력부터 곡 저장까지 8단계 애니메이션을 따라 해 보세요.
- [악기 검색](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=ko) — 원하는 음색을 찾아 AMI 악기 모음을 내려받으세요.

**인터넷 없이 보려면** [전체 저장소 ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)을 내려받아 압축을 풀고 `docs/guide` 폴더에서 `index.html`, `tutorial.html`, `instruments.html`을 브라우저로 여세요. 영상과 연습곡이 작동하도록 폴더 구조를 그대로 유지하세요.

[개인정보 처리방침](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=ko#ko) · [개발과 빌드](README.dev.md)
