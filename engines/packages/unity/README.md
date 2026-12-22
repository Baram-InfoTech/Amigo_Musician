# Amigo Audio for Unity 6

개발·관리 · 바람정보기술 유한책임회사 / Baram InfoTech LLC.

[프로젝트 / Project](https://github.com/Baram-InfoTech/Amigo_Musician)

**Assets / Asset Store** — Import the `.unitypackage` via **Assets → Import Package → Custom Package** or copy the supplied `Assets/AmigoAudio` directory into your project. UPM과 동시에 설치하지 않는다.

**UPM** — **Window → Package Management → Package Manager → + → Install package from tarball**에서 이 패키지의 `.tgz`를 선택한다. 프로젝트를 다른 컴퓨터에서도 열려면 tarball을 프로젝트의 `Packages/`에 보관하고 그 파일을 선택한다.

자신의 곡은 `theme.amm.bytes`로 프로젝트에 넣고 Inspector에서 `TextAsset`으로 연결할 수 있다. `AmmPlayer`에 바이트를 넘기면 재생을 시작할 수 있다.

```csharp
var player = gameObject.AddComponent<Amigo.Audio.AmmPlayer>();
if (player.Load(song.bytes)) player.Play();
```

`Pause()`, `Stop()`, `Seek(beat)`, `SetVolume(0–200)`으로 재생을 제어한다. Assembly Definition을 사용하는 게임 코드에서는 `Amigo.Audio`를 참조한다. 이번 패키지에 들어 있는 네이티브 대상은 `platforms.txt`에 있다.

외부 AMI 파일은 `strings.ami.bytes`처럼 들여온 뒤 `player.AddBank(bank.bytes)`로 등록한다. 선택적으로 `player.AssignInstrument(0, 2)`를 호출하고 `player.Load(song.bytes)`로 곡을 연다. 채널과 악기 번호는 0부터 시작한다. 악기 번호 -1을 지정하면 다음 곡 로드부터 해시 자동 연결을 사용한다.

곡을 연 뒤 `GetSongInfo()`로 `Title`, `Composer`, `Description`, 가사 원문 `Lyrics`, Base64 PNG `CoverPng`, 시작 명령 배열의 JSON 문자열 `InitialControlsJson`을 읽는다. `SongSeconds`는 템포와 반복 점프를 반영한 오디오 렌더 위치다. 게임이 출력 지연을 보정하는 경우 `GetLyricsAt(double seconds)`로 그 시각을 조회한다. 재생이나 탐색을 시작할 필요가 없다.

```csharp
var info = player.GetSongInfo();
var cue = player.GetCurrentLyrics();
if (cue != null)
    foreach (var line in cue.Lines)
        Debug.Log($"{line.Sung} | {line.Remaining}");
```

`Text`는 표식 없는 전체 구절이고 `StartSeconds`와 `EndSeconds`는 표시 구간이다. 동시에 나오는 행마다 `Enhanced`를 확인해 `Sung`을 강조색으로 그린다. 전주는 `null`, 가사를 지우는 구절은 빈 `Lines`다.

## 게임 상태와 장면 / Adaptive music

실습용 `stage.amm`을 TextAsset으로 불러와 재생한다. 각 줄은 독립적인 게임 이벤트에서 한 번 호출한다. 현재 장면과 채널은 `CurrentSceneIndex`, `SceneName(i)`, `ChannelName(i)`로 확인한다.

```csharp
// using Amigo.Audio;
// 전투 시작 / Enter combat on the next four-beat grid
player.SetMusicState("Battle", 4);
// 긴장도 상승 / Fade the melody in over two beats
player.ChannelControl(-1, AmmPlayer.Control.Intensity, 1f, 2, AmmPlayer.Curve.EaseInOut);
// 보상 획득 / Trigger a one-shot accent on the next beat
player.Stinger(2, 1);
```

Use `Launch(scene, track, grid)` for indexed clips and `ChannelXYZ(track, new Vector3(0.5f, 0f, 0f))` for a manual position. Indices start at zero. Use -1 for all tracks when launching, 0 for immediate scheduling. Stop and seek clear live changes. [Generate the exercise score](https://github.com/Baram-InfoTech/Amigo_Musician/blob/main/engines/README.md)

```csharp
// Update에서 이벤트를 읽는다. / Read in Update.
for (int i = 0; i < 64 && player.PollEvent(out var kind, out int index, out double beat); i++)
    if (kind == AmmPlayer.StageEventKind.Bar)
        Debug.Log($"Bar {index + 1} · {beat}");
// 아래 명령은 게임 상태가 바뀐 순간에 한 번만 실행한다. / Trigger once on a state change.
player.ChannelControl(0, AmmPlayer.Control.EqGain, -3f, 4, AmmPlayer.Curve.EaseInOut);
```

`Beat`, `Bar` (4/4), `Scene`은 렌더 시점에 발생합니다. `index`는 0부터 시작하며 장면 정지는 -1입니다. `beat`는 이벤트 발생 위치입니다. Each successful call consumes one event. `AmmPlayer.Control` supports EqGain (−12…12 dB), CompressorRatio (1…20), DelayMix and FirstSend (0…1), Articulation (integer ID 0…127), and PositionX, PositionY, PositionZ (−1…1).
