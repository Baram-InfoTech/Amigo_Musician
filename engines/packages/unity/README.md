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
