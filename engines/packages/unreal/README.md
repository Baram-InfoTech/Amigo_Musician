# Amigo Audio for Unreal Engine 5.8

개발·관리 · 바람정보기술 유한책임회사 / Baram InfoTech LLC.

[프로젝트 / Project](https://github.com/Baram-InfoTech/Amigo_Musician)

프로젝트의 `Plugins/`에 ZIP을 풀면 `Plugins/AmigoAudio/AmigoAudio.uplugin`이 생긴다. **Edit → Plugins → Audio → Amigo Audio**를 활성화하고 에디터를 다시 연다. 번들 에디터 모듈의 플랫폼과 Build ID는 포함된 경우 `editor-build.txt`에 있다. 다른 에디터 빌드에서는 C++ 툴체인으로 프로젝트의 Editor 타깃을 빌드한다. Blueprint 전용 프로젝트에 빌드 타깃이 필요하면 에디터에서 C++ 클래스를 하나 추가할 수 있다.

액터 Blueprint에 **Amm Synth Component**를 추가한다. **Event BeginPlay → Load Amm**을 연결하고 로드가 성공했을 때 같은 컴포넌트의 **Play Song**을 호출한다.

자신의 곡은 예를 들어 프로젝트의 `Content/Music/`에 넣는다. **Load Amm**에 실제 파일 경로를 전달하고 패키징 설정의 **Additional Non-Asset Directories to Package**에 `Music`을 추가한다. **Pause Song**, **Stop Song**, **Seek Beat**, **Set Song Volume**으로 재생을 제어한다. C++에서는 `AmigoAudio` 모듈의 `UAmmSynthComponent`를 사용한다. 네이티브 대상은 `platforms.txt`에 있다.

외부 AMI를 쓰는 곡은 **Add Bank**로 모음을 등록한 뒤 **Load Amm**을 호출한다. 대체 음색은 **Instrument Name**과 **Instrument Hash**로 찾아 **Assign Instrument**에 채널과 악기 인덱스를 전달한다. AMI도 패키징 대상에 추가한다. 채널과 악기 번호는 0부터 시작한다. 악기 번호 -1을 지정하면 다음 곡 로드부터 해시 자동 연결을 사용한다.

**Get Song Info → Break Amm Song Info**에서 제목, 작곡가, 설명, 가사 원문, Base64 PNG 표지, 시작 제어 명령의 JSON 배열 문자열을 읽는다. **Get Current Lyrics → Break Amm Lyric Cue**에서 전체 구절과 시작·종료 초, 동시에 표시할 행 배열을 받는다. 각 행의 **Enhanced**가 켜져 있으면 **Sung**을 강조색으로, **Remaining**을 기본색으로 표시한다. 전주에는 조회 결과가 거짓이고, 빈 구절에서는 참이며 행 배열이 비어 있다.

**Get Song Seconds**는 템포와 점프를 반영한 오디오 렌더 위치를 초로 반환한다. 게임이 출력 지연을 보정한 시점이나 임의 시점의 가사는 **Get Lyrics At**의 **Seconds**에 전달한다. C++에서는 같은 컴포넌트의 `GetSongInfo(Info)`, `GetCurrentLyrics(Cue)`, `GetLyricsAt(Seconds, Cue)`를 사용한다.

## 게임 상태와 장면 / Adaptive music

실습용 `stage.amm`을 열고 재생한다. Blueprint의 **AMM → Live**에서 전투 시작에는 **Set Music State**, 긴장도 변화에는 **Channel Control**, 보상 획득에는 **Trigger Stinger** 노드를 각각 한 번 연결한다. 현재 장면과 채널은 **Get Current Scene Index**, **Get Scene Name**, **Get Channel Name**으로 확인한다.

```cpp
// 전투 시작 / Enter combat on the next four-beat grid
Song->SetMusicState(TEXT("Battle"), 4.0);
// 긴장도 상승 / Fade the melody in over two beats
Song->ChannelControl(-1, EAmmControl::Intensity, 1.f, 2.0, EAmmCurve::EaseInOut);
// 보상 획득 / Trigger a one-shot accent on the next beat
Song->TriggerStinger(2, 1.0);
```

Use `LaunchScene(Scene, Track, Grid)` for indexed clips and `ChannelXYZ(Track, FVector(0.5, 0, 0))` for a manual position. Indices start at zero. Use -1 for all tracks when launching, 0 for immediate scheduling. Stop and seek clear live changes. [Generate the exercise score](https://github.com/Baram-InfoTech/Amigo_Musician/blob/main/engines/README.md)

```cpp
// Tick에서 이벤트를 읽는다. / Read in Tick.
EAmmStageEventKind Kind;
int32 Index;
double Beat;
for (int32 I = 0; I < 64 && Song->PollEvent(Kind, Index, Beat); ++I)
    if (Kind == EAmmStageEventKind::Bar)
        UE_LOG(LogTemp, Log, TEXT("Bar %d at %.3f"), Index + 1, Beat);
// 아래 명령은 게임 상태가 바뀐 순간에 한 번만 실행한다. / Trigger once on a state change.
Song->ChannelControl(0, EAmmControl::EqGain, -3.f, 4.0, EAmmCurve::EaseInOut);
```

Blueprint의 **Poll Event** 노드가 참이면 **Kind** 값을 기준으로 **Beat**, **Bar** (4/4), **Scene**을 구분합니다. Index는 0부터 시작하며 장면 정지는 -1입니다. Beat 출력은 렌더한 이벤트의 박 위치입니다. Each successful call consumes one event. `EAmmControl` supports EqGain (−12…12 dB), CompressorRatio (1…20), DelayMix and FirstSend (0…1), Articulation (integer ID 0…127), and PositionX, PositionY, PositionZ (−1…1).
