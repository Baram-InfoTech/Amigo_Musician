# AMM 플레이어와 게임 엔진 연동

아미고 뮤지션에서 저장한 한 곡을 데스크톱에서 바로 듣거나 게임 안에서 재생할 수 있다. 내장형 곡은 AMM 하나를 로드하고, 외부 악기 곡은 게임에 포함한 AMI를 먼저 등록한다. 게임 엔진 확장은 데스크톱, 모바일과 웹에서 같은 곡을 읽고 박자 단위로 재생을 제어한다.

## 데스크톱 플레이어

```sh
cargo run --release --bin amigo-player -- examples/first-light.amm
```

파일을 인자로 주면 열면서 재생한다. 빈 창에서는 **곡 열기**로 파일을 고른다. 곡 제목 아래 위치 막대로 박자를 이동하고 재생·일시정지, 정지, 음량을 조절한다. 현재 AMM 매니페스트와 PCM 배치는 [공개 규격](../docs/amm-ami-format.md)에서 확인할 수 있다.

### 공간 배치와 출력

재생기 상단에는 출력 파형과 주파수 스펙트럼이, 중앙에는 채널별 노트와 재생 커서가 표시된다. 채널을 선택하고 **공간 배치**를 열면 평면에서 좌우·앞뒤 위치를 드래그하고 높이를 슬라이더로 조절할 수 있다. **배치를 포함한 곡 저장**으로 좌표가 들어 있는 AMM 파일을 저장한다.

하단 출력 메뉴에는 현재 장치와 샘플레이트에서 지원하는 모노, 스테레오, 쿼드, 5.1, 7.1 구성이 표시된다. 실제 서라운드 청취에는 운영체제에서 구성한 다채널 출력과 해당 스피커가 필요하다. 7.1은 앞·중앙·옆·뒤 스피커와 120 Hz 저역 통과 서브우퍼 신호를 사용한다. 높이는 수평 스피커 사이의 분산과 거리 감쇠로 표현한다. 좌표가 없는 트랙은 청자 위치 (0, 0, 0)에서 재생되며 스테레오에서는 곡의 기존 패닝을 유지한다. 게임 엔진 플러그인의 C ABI 출력은 스테레오다.

## 기존 게임에 설치

아래 파일명의 `<버전>`은 함께 배포한 앱과 같은 공개 버전이다. [제품군 버전 정책](../docs/release-version.md)

- **Godot 4.5 이상** — `amigo-godot-addon-<버전>.zip`을 **AssetLib → Import**에서 선택하거나 프로젝트 루트에 푼다. 에디터를 다시 열고 `AmmAudioPlayer` 노드의 `load_song()`에 프로젝트의 AMM 경로를 전달한다.
- **Unity 6** — `com.amigo.audio-<버전>.tgz`를 프로젝트의 `Packages/`에 두고 **Window → Package Management → Package Manager → + → Install package from tarball**에서 선택한다. `AmmPlayer`에 `.amm.bytes` 파일의 `TextAsset.bytes`를 전달한다.
- **Unreal Engine 5.8** — `AmigoAudio-Unreal-<버전>.zip`을 프로젝트의 `Plugins/`에 풀고 **Edit → Plugins**에서 **Amigo Audio**를 활성화한다. 액터에 **Amm Synth Component**를 추가하고 **Load Amm**에 프로젝트의 AMM 경로를 전달한 뒤 성공하면 **Play Song**을 호출한다. 에디터 바이너리가 포함된 경우 `editor-build.txt`에 빌드 ID가 있다. 다른 빌드에서는 동봉된 소스로 프로젝트의 Editor 타깃을 빌드한다.

각 패키지의 `platforms.txt`에 실제 포함된 CPU·OS가 나온다. 이전에 같은 바인딩을 직접 복사해 설치했다면 새 패키지로 교체할 때 두 사본이 한 프로젝트에서 동시에 로드되지 않도록 한다.

## 게임 엔진별 대상

| 대상             | Godot 4.5+                         | Unity 6                          | Unreal 5.8            |
|------------------|------------------------------------|----------------------------------|-----------------------|
| Windows          | x86, x64, ARM64                    | x86, x64, ARM64                  | x64, ARM64            |
| Linux            | x86, x64, ARM32, ARM64, RISC-V 64  | x64, ARM64¹                      | x64, ARM64            |
| Android (API 26) | ARMv7, ARM64, x86, x64             | ARMv7, ARM64, x86, x64²          | ARM64, x64            |
| 웹               | WebAssembly, 단일 스레드 웹 템플릿 | WebAssembly, 브라우저 스테레오   | —                     |
| macOS            | Apple Silicon + Intel 범용 dylib   | Apple Silicon + Intel 범용 dylib | 범용 정적 라이브러리  |
| iOS              | 기기·시뮬레이터 XCFramework        | 기기·시뮬레이터 XCFramework      | 기기·시뮬레이터       |
| tvOS             | —                                  | ARM64 기기·시뮬레이터            | ARM64 기기·시뮬레이터 |
| visionOS         | —                                  | ARM64 기기·시뮬레이터            | —                     |

¹ Unity의 Linux ARM64는 해당 아키텍처를 제공하는 빌드 모듈(예: Dedicated Server)이 필요하다. 헤드리스 서버에서는 PCM 데이터를 처리할 수 있고 실제 청취에는 오디오 장치가 필요하다.

² Android x86 계열은 엔진 버전과 대상 기기가 해당 ABI 내보내기를 제공하는 경우에 사용한다. Godot RISC-V에는 해당 CPU의 엔진 템플릿도 필요하다. 콘솔용 바이너리를 제작하려면 각 제조사의 SDK와 엔진 포트에 접근할 수 있어야 한다.

## 예제 준비와 패키징

기존에 준비한 네이티브 번들로 설치 패키지 세 개를 다시 만들 수 있다. Python 3.11 이상에서 아래 명령을 실행하면 결과가 `dist/`에 생긴다. 입력 번들은 같은 소스 버전으로 빌드해야 한다. 다른 머신에서 만든 Apple 번들처럼 대상이 겹치지 않는 ZIP을 추가 인자로 주면 엔진별로 합쳐진다. `--output-dir`로 출력 디렉터리를 지정할 수 있다.

```sh
python3 tools/package-amm-plugins.py dist/amigo-engine-runtimes.zip
```

데모를 제외한 로컬 에디터 모듈을 빌드했다면 `--runtime-only --unreal-editor /path/to/UnrealEngine`을 추가한다. 도구가 모듈과 에디터의 Build ID를 대조한 뒤 일치하는 모듈을 포함한다. 공식 릴리스는 Apple 번들을 포함해 Godot 15개, Unity 14개, Unreal 9개 대상을 엔진별 한 파일로 제공한다. 별도 Apple 패키지를 덧씌울 필요가 없다. Apple 전용 패키지만 필요하면 **Apple game engine runtimes**를 수동으로 실행한다. 특정 버전은 `release_tag`와 해당 커밋의 전체 해시 `release_sha`를 함께 입력한다. 둘 다 비우면 실행 브랜치의 커밋을 사용한다.

### 디스코상어와 공용 배포본

[디스코상어](Samples/README.md)는 120 BPM, 44마디의 디스코 곡이다. 샘플 씬은 `ArcadeBand.ami`의 합성 악기 9개를 등록하고 `DiscoShark.amm`을 연다. 영어와 한국어를 위아래로 배치하고 각 행의 음절 시각에 맞춰 따로 칠한다. 곡과 악기 및 시각화 자료는 CC0 1.0, 코드는 MIT다. 스토어에는 AI를 사용한 작곡, 가사, 합성 코드와 씬 구현 범위를 명시한다.

```sh
python3 tools/package-amm-plugins.py dist/amigo-engine-runtimes.zip --stores \
  --unity-editor /path/to/Unity --output-dir dist/engine-store
```

이 명령은 엔진마다 한 파일을 만든다. 직접 설치와 스토어 제출 준비에 같은 빌드를 쓸 수 있다. 스토어 인증, 권리 검토, 업로드는 별도 절차다.

- **Godot** — ZIP에서 `addons/amm`만 복사하고 에디터를 다시 연다. `Samples/DiscoShark.tscn`을 F6으로 재생한다. 배포용 저장소를 만들 때는 ZIP 전체를 사용한다. 최상위 문서와 아이콘은 Git 아카이브에서 제외한다.
- **Unity** — `.unitypackage`를 **Assets → Import Package → Custom Package** 메뉴로 가져온다. `Assets/AmigoAudio/Samples/DiscoShark.unity`를 연다. 에디터 경로를 생략하면 같은 Assets 트리의 ZIP을 만든다. Asset Store Tools에서는 해당 프로젝트의 `Assets/AmigoAudio` 폴더를 사용한다. 기본 TGZ를 쓰는 프로젝트는 Package Manager에서 샘플만 가져온다. 두 형식을 함께 설치하면 같은 GUID와 클래스가 중복된다.
- **Unreal** — Fab용 ZIP을 프로젝트의 `Plugins/`에 풀고 C++ Editor 타깃을 빌드한다. 플러그인 콘텐츠 표시를 켠 뒤 `/AmigoAudio/Samples/DiscoShark`을 열어 실행한다. 레벨 재생성 시 새 임시 프로젝트에 이 모듈과 음원만 설치한 뒤 PythonScriptPlugin으로 [create_level.py](Samples/unreal/create_level.py)를 실행한다.

재생성할 때는 저장소 루트에서 다음 순서로 실행한다. 첫 명령은 악기와 곡, 다섯 줄의 노트 블록과 24 fps 파형·스펙트럼을 만든다. 두 번째 명령은 가사 행을 그리며 Pillow와 Noto Sans CJK KR Bold가 필요하다. 배포된 씬은 글꼴을 따로 설치할 필요가 없다.

```sh
cargo run -p amm-runtime --example disco_shark
python3 tools/disco-lyrics.py
cargo test -p amm-runtime --test disco_shark
```

`--runtime-only`를 쓰면 시연용 씬, 악기, 곡이 모두 빠진다. 중간 네이티브 번들에는 항상 데모가 없다. MIDI용 내장 음원은 런타임의 일부다. 개발용 **First Light**는 `--prepare-demos`를 지정한 로컬 예제에서만 사용한다.

### 네이티브 번들 만들기

소스에서 준비할 때는 저장소 루트에서 실행한다. Rust 및 대상 C/C++ 툴체인, Godot에는 CMake·Ninja·Python 3와 godot-cpp 4.5 소스가 필요하다. 인자 없이 실행하면 현재 데스크톱 대상의 네이티브 라이브러리를 준비한다.

```sh
git clone --depth 1 --branch godot-4.5-stable https://github.com/godotengine/godot-cpp.git build/amm-godot-cpp
python3 tools/prepare-amm-engines.py --list-targets
python3 tools/prepare-amm-engines.py
python3 tools/prepare-amm-engines.py --flatpak-sdk org.freedesktop.Sdk//25.08
```

`--engine godot|unity|unreal`로 한 엔진만 선택할 수 있다. `--target`을 반복하면 여러 아키텍처를 같은 ZIP에 담는다. 먼저 각각 준비한 다음 `--pack-only`로 묶을 수도 있다.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
python3 tools/prepare-amm-engines.py --ndk "$ANDROID_NDK_HOME" \
  --target android-arm64 --target android-x86_64 --bundle dist/amm-engines-android.zip
```

- **Windows**에서는 Visual Studio C++ 도구와 해당 MSVC Rust 대상을 설치한다. Linux에서 크로스 빌드할 때는 LLVM-MinGW 루트를 `--llvm-mingw`로 지정하고 Rust의 `*-pc-windows-gnullvm` 대상을 설치한다. Unreal에는 DLL과 MSVC 호환 import library가 함께 들어간다.
- **Linux** 크로스 빌드는 대상 GNU 컴파일러와 sysroot를 사용한다. 별도 SDK는 `CC_aarch64_unknown_linux_gnu`, `CXX_aarch64_unknown_linux_gnu`, `AR_aarch64_unknown_linux_gnu` 등으로 지정할 수 있다. Godot Flatpak은 사용하는 런타임에 맞춘 SDK로 빌드한다. 이번 ZIP의 Linux Godot 플러그인은 Ubuntu 20.04 sysroot에서 링크했으며 다섯 CPU 모두 요구하는 가장 높은 glibc 심볼 버전은 2.30이다.
- **Android**는 NDK r27 이상을 사용한다. 공식 빌드는 r29로 맞춘다. ARM64·x64 공유 라이브러리는 16 KiB 페이지에 맞춰 링크한다. 에디터 PC와 내보낼 기기의 플러그인을 함께 준비하면 같은 프로젝트로 작업할 수 있다.
- **웹**은 엔진의 Emscripten 버전에 맞춘 `emcc`, `em++`, `emar`를 PATH에 넣고 `rustup target add wasm32-unknown-emscripten` 후 `--target web`으로 빌드한다. 예제 검증에는 두 엔진이 사용하는 4.0.20을 사용했다. 웹 샘플은 HTTP(S)로 서비스한다. [Godot 웹 내보내기](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_web.html)
- **Apple**의 최소 빌드 대상은 macOS 15.0, iOS 15.0, tvOS 15.0, visionOS 2.0이다. 기기와 시뮬레이터 양쪽에 동일하게 적용하며 게임 프로젝트의 배포 대상도 이에 맞춰야 한다. Xcode 및 해당 SDK를 설치한 Mac에서 `--list-targets`에 나오는 Rust 대상을 설치한 뒤 `--target macos|ios|tvos|visionos` 중 하나를 선택한다. iOS는 ARM64 기기와 ARM64·x86_64 시뮬레이터를 구분한다. 저장소의 **Apple game engine runtimes** 수동 워크플로가 각 ZIP을 빌드하고 macOS PCM 재생 및 모바일 슬라이스를 검사한다. 기기용 앱 서명은 게임 프로젝트의 개발 팀 설정을 사용한다.

### Godot 4

`godot/project.godot`을 에디터에서 열고 **프로젝트 실행**(F5)을 누른다. 다른 프로젝트에는 준비된 `addons/amm`을 복사한다. 씬에 `AmmAudioPlayer` 노드를 추가하면 AudioStreamPlayer의 버스와 출력 설정을 그대로 사용할 수 있다.

```gdscript
if $Music.load_song("res://music/theme.amm"):
    $Music.play_song()
$Music.seek_beat(2.0)
$Music.decoder.set_volume(70)
```

`pause_song()`과 `stop_song()`으로 재생을 제어한다. 내보낼 때 리소스 이외 파일 포함 필터에 `*.amm`을 넣는다. 샘플 프리셋에는 이 필터가 들어 있다. 확장 설정이 에디터·디버그용과 릴리스 게임용 바인딩을 자동 선택하므로 배포된 `addons/amm/bin`의 디렉터리 구조를 유지한다. 웹은 Web 프리셋의 GDExtension 지원과 단일 스레드 설정을 사용한다. 스테레오 프레임은 로컬 `godot.templates/audio-generator-demo`처럼 사용 가능한 버퍼만큼 한 번에 공급한다.

`--prepare-demos`로 로컬 예제를 준비하면 `.godot/extension_list.cfg`가 생성된다. 기존 게임에 애드온 ZIP을 설치하면 에디터가 이 프로젝트의 확장 목록을 갱신한다. Godot 4.7.2에서 CI의 첫 `--headless --import`가 종료 중 중단되는 경우, 첫 실행 전에 기존 목록을 유지하며 `res://addons/amm/amm.gdextension` 한 줄을 추가한다. [Godot 첫 가져오기 이슈](https://github.com/godotengine/godot/issues/124853)

### Unity 6

독립 예제는 Unity Hub에서 `unity` 디렉터리를 추가하고 `Assets/Scenes/Demo.unity`에서 Play를 누른다. 이 예제는 `Assets/StreamingAssets`의 곡을 읽는다. `Amigo.Audio.AmmPlayer`는 AudioSource를 사용하는 컴포넌트다.

```csharp
var music = gameObject.AddComponent<Amigo.Audio.AmmPlayer>();
// bytes는 StreamingAssets 또는 게임 리소스에서 읽은 byte[]다.
if (music.Load(bytes)) music.Play();
music.Seek(2);
music.SetVolume(70);
```

Android APK 안과 웹 URL의 곡은 예제의 `UnityWebRequest` 코루틴으로 읽는다. 네이티브 대상은 AudioSource 믹서를 사용한다. 웹에서는 브라우저의 스테레오 출력에 연결하며 첫 클릭이나 키 입력으로 오디오 컨텍스트를 재개할 수 있다.

`Beat`, `EndBeat`, `IsPlaying`으로 상태를 읽고 `Pause()`, `Stop()`으로 제어한다.

### Unreal Engine 5.8

`unreal/AmmDemo.uproject`를 빌드해 에디터에서 Play를 누른다. 스페이스로 재생·일시정지, Home으로 정지, 숫자 2로 2박 위치 이동, 위아래 방향키로 음량을 조절한다.

다른 프로젝트에는 배포용 플러그인 ZIP을 사용한다. 액터에 **Amm Synth Component**를 추가하고 Blueprint에서 **Load Amm → Play Song**을 호출한다. **Seek Beat**, **Pause Song**, **Stop Song**, **Set Song Volume**, **Get Beat**도 제공한다. C++에서는 `UAmmSynthComponent`의 같은 메서드를 사용한다. 곡은 `FPaths::ProjectContentDir() / TEXT("Music/theme.amm")`으로 열고 패키징 설정의 *Additional Non-Asset Directories to Package*에 `Music`을 포함한다. 샘플에 이 설정이 들어 있다.

## 런타임 설계

- 세 엔진에서 곡 정보와 현재 또는 지정한 악보 시각(초)의 가사를 조회할 수 있다. 같은 시각의 줄마다 부른 부분과 남은 부분을 받아 별도 색으로 표시한다. [Godot 사용 예](packages/godot/README.md) · [Unity 사용 예](packages/unity/README.md) · [Unreal Blueprint 사용 예](packages/unreal/README.md)
- `amm-runtime`은 파일 바이트를 읽고 검증한 뒤 지정한 출력 주파수의 스테레오 f32 PCM을 생성한다. 장치를 여는 책임은 호스트에 있다. 데스크톱은 CPAL, Godot은 AudioStreamGenerator, Unity는 스트리밍 AudioClip 또는 Web Audio, Unreal은 USynthComponent를 사용한다.
- 뮤지션과 런타임은 같은 프로젝트 모델, 재생 스케줄러와 믹서를 사용한다. 음표, 샘플 루프와 릴리스, 채널 믹스, 템포와 횟수 지정 점프를 같은 방식으로 해석한다.
- 위치는 0부터 시작하는 박자다. 점프가 있는 곡은 재생 중 위치가 뒤로 갈 수 있다. 끝 위치는 타임라인의 박자이며 총 소요 시간과 다를 수 있다. 일시정지는 발음 중인 음과 곡의 위치를 보존한다. 정지는 처음으로 돌아간다. 탐색은 이전에 발음한 음을 끊고 해당 박자의 템포와 믹스를 복원한다.
- `runtime/include/amm.h`가 C ABI다. 메모리에서 곡 열기, 재생 제어, 상태 조회, 인터리브 스테레오 버퍼 채우기를 제공한다. 핸들 하나당 곡 하나를 독립적으로 재생한다. 호출자는 같은 핸들의 접근을 직렬화하고 사용 후 `amm_free`를 호출한다.

## 샘플 검증

- C ABI는 대상 컴파일러로 `engines/tests/pcm_smoke.c`를 `runtime/include`와 해당 AMM 라이브러리에 링크한 후 `examples/first-light.amm`을 인자로 넘겨 검사한다. Apple 수동 워크플로도 같은 곡을 사용한다.
- Rust에서는 저장소 루트에서 `cargo test --locked --workspace --all-targets`로 공통 재생기와 편집기 회귀 테스트를 실행한다.
- Godot은 에디터에서 한 번 가져온 뒤 `godot --headless --path engines/godot -- --smoke`로 PCM 피크, 일시정지와 탐색을 확인한다.
- Unity는 `Unity -batchmode -nographics -quit -projectPath "$PWD/engines/unity" -executeMethod AmmCheck.Run`으로 예제 씬과 스트리밍 PCM 콜백을 검증한다.
- Unreal은 샘플 에디터 타깃을 빌드한 뒤 `UnrealEditor-Cmd "$PWD/engines/unreal/AmmDemo.uproject" -game -nullrhi -AudioMixer -AllowCommandletAudio -AmmSmoke -unattended`로 오디오 콜백과 재생 제어를 검증한다. 샘플은 성공·실패를 로그와 종료 코드로 돌려준다.

## 외부 AMI로 연주하기 / Playing a linked AMM

게임의 리소스 로더로 AMI를 먼저 등록하고 AMM을 연다. 모음 이름이나 로드 순서가 달라도 악기 해시가 같으면 자동 연결된다. 모음은 여러 개 등록할 수 있다. 특정 채널에 다른 음색을 쓰려면 AMM을 열기 전에 로드한 악기 인덱스를 지정한다. 채널과 악기 인덱스는 0부터 시작한다. 악기 인덱스 `-1`은 자동 연결을 복원한다. 채널 대체는 그 채널의 음별 악기 지정에도 적용되며 같은 라이브러리에서 다음 곡을 열 때까지 설정이 유지된다. 열린 곡의 음색을 변경하려면 할당 후 곡을 다시 연다.

- **Godot** — `speaker.decoder.add_bank(FileAccess.get_file_as_bytes("res://music/strings.ami"))` → 필요하면 `speaker.decoder.assign_instrument(0, 2)` → `speaker.load_song("res://music/theme.amm")`. 패키지 내보내기 필터에 `*.ami, *.amm`을 포함한다.
- **Unity** — `player.AddBank(bank.bytes)` → 필요하면 `player.AssignInstrument(0, 2)` → `player.Load(song.bytes)`. TextAsset으로 가져오려면 Unity 프로젝트에서 파일명에 `.bytes`를 덧붙인다. `InstrumentCount`, `InstrumentName(i)`, `InstrumentHash(i)`로 대체할 대상을 고를 수 있다.
- **Unreal** — Blueprint에서 컴포넌트의 `Add Bank`에 읽을 수 있는 AMI 경로를 전달하고, 필요하면 `Assign Instrument` 후 `Load Amm`과 `Play Song`을 호출한다. 배포 빌드에 AMI와 AMM 모두를 스테이징한다.

**English.** Register one or more AMI banks before opening a linked song. Matching uses instrument content across all registered banks. To substitute a sound, assign a loaded instrument index to a zero-based channel before opening the song. Use index −1 to restore hash matching. Both bank registration and song loading report success. Check their return values before starting playback.

## 게임 음악 전환 실습

동봉한 디스코상어 씬은 상단 버튼으로 채널 음량을 바꾼다. 곡의 구간까지 바꾸려면 아래 명령으로 별도 실습 파일을 만든다. 저장소 루트에서 실행하며, 원본 파일과 기존 출력 파일은 그대로 보존한다.

```sh
cargo run --locked -p amm-runtime --example adaptive_stage -- stage.amm
```

실습용 `stage.amm`에는 악기와 세 장면이 내장된다. 각 플러그인의 README에서 시나리오별 코드 예제를 확인한다.

1. 파일을 열고 재생한 뒤 `Explore`를 호출한다. 선율이 중심인 16박 구간이 반복된다.
2. 전투가 시작될 때 한 번만 `Battle`을 호출한다. 4박 경계에서 2박 동안 페이드하며 전조된 구간으로 바뀐다. Intensity를 0.5 이하에서 0.6으로 올리면 네 선율 트랙이 들어온다.
3. 아이템을 얻으면 `Accent` 장면을 스팅어로 호출한다. 현재 장면을 유지하며 한 마디 동안 브라스와 클랩을 덧붙인다. 원래 악보로 돌아가려면 원하는 박으로 탐색한다.

장면과 채널 번호는 0부터 시작한다. 장면 이름으로 호출하면 대소문자가 일치하는 첫 번째 장면을 고른다. 장면 번호 -1은 정지, 채널 -1은 전체 채널이다. 채널 위치는 개별 채널에서만 지정한다. 예약은 박 단위로 처리한다. 0은 아직 렌더하지 않은 첫 시점, 양수는 해당 박 간격의 경계, -1은 진행 중인 클립의 끝을 가리킨다. 호출 성공은 예약이 접수됐다는 뜻이다. 게임의 매 프레임마다 호출하면 전환을 계속 다시 예약하므로 상태가 바뀔 때 한 번씩 호출한다.

채널 Gain은 0–2, Balance는 -1–1, Intensity와 Brightness는 0–1이다. Mute와 Solo는 0 또는 1, 장면 재생의 Tempo는 20–400 BPM, Instrument는 현재 곡의 악기 번호다. XYZ 좌표는 각 축 -1–1로 전달한다. Reset으로 채널 레이어와 수동 위치를 해제할 수 있다. 음량, 좌우 균형과 강도에는 아미고의 보간 방식 10가지를 사용할 수 있다. 순간 전환에는 Jump를 선택한다.

Linux에서 `libamm_runtime.so`를 빌드한 뒤 아래 명령으로 장면과 실제 PCM을 검증할 수 있다. `AMM_LIB`에 라이브러리가 있는 디렉터리의 절대 경로를 지정한다.

```sh
cc -Wall -Wextra -Werror -Iruntime/include engines/tests/stage_smoke.c \
  -L"$AMM_LIB" -Wl,-rpath,"$AMM_LIB" -lamm_runtime -lm -o stage_smoke
./stage_smoke stage.amm
```

게임의 주 루프에서는 `poll_event` 또는 `PollEvent`로 렌더가 완료된 박·마디·장면 전환을 꺼낸다. 연결된 스피커에 소리가 도착하는 시점은 오디오 버퍼만큼 늦을 수 있다. 여러 시스템이 이벤트를 활용할 때는 한곳에서 읽고 공유한다. 각 호출은 한 건을 소비하므로 화면 갱신이 느린 기기에서는 한 프레임에 여러 건을 읽는다. 디스코상어 상단의 네 점은 이 방법으로 4박 진행을 표시한다.

보간되는 효과 제어에는 EQ 게인(−12~12 dB), 컴프레서 비율(1~20), 딜레이 믹스·첫 센드(0~1)가 있다. 악기 주법은 0부터 시작하는 정수 번호를 사용한다. 채널 위치를 부드럽게 움직이려면 X·Y·Z 각 축에 목표값(−1~1), 전환 길이(박), 보간 방식을 따로 보낸다. 즉시 배치할 때는 기존의 XYZ 명령을 한 번만 사용해도 된다.
