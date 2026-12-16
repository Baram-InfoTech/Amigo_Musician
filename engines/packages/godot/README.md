# Amigo Audio for Godot 4.5+

개발·관리 · 바람정보기술 유한책임회사 / Baram InfoTech LLC.

[프로젝트 / Project](https://github.com/Baram-InfoTech/Amigo_Musician)

ZIP에서 `addons/amm` 폴더만 프로젝트로 복사해 `res://addons/amm/amm.gdextension`이 생기도록 한다. 에디터의 **AssetLib → Import**에서도 ZIP을 설치할 수 있다. 설치 후 에디터를 다시 열고 프로젝트에 재생할 AMM 파일을 추가한다.

씬에 `AmmAudioPlayer` 노드를 추가하고 `.amm` 파일의 리소스 경로를 넘긴다.

```gdscript
if $AmmAudioPlayer.load_song("res://music/theme.amm"):
    $AmmAudioPlayer.play_song()
```

`pause_song()`, `stop_song()`, `seek_beat(beat)`와 `decoder.set_volume(0–200)`을 사용할 수 있다. 내보내기 프리셋의 리소스 외 파일 포함 필터에 `*.amm`을 넣는다. 웹에서는 GDExtension 지원을 켜고 단일 스레드 템플릿을 사용한다. 포함된 네이티브 대상은 `platforms.txt`에 있다.

Godot 4.7.2의 새 프로젝트에서 첫 `--headless --import`가 종료 중 중단될 수 있다. CI에서는 첫 실행 전에 `.godot/extension_list.cfg`에 기존 항목을 유지하며 `res://addons/amm/amm.gdextension` 한 줄을 추가한다. 일반 에디터에서 프로젝트를 한 번 열어도 이 목록이 생성된다.

외부 AMI를 쓰는 곡은 먼저 `decoder.add_bank(FileAccess.get_file_as_bytes("res://music/strings.ami"))`로 모음을 등록한다. 내보내기 필터에 `*.ami`도 포함한다. 필요하면 `decoder.assign_instrument(0, 2)`로 첫 채널을 세 번째 등록 악기에 할당한 후 곡을 연다. 채널과 악기 번호는 0부터 시작한다. 악기 번호 -1을 지정하면 다음 곡 로드부터 해시 자동 연결을 사용한다.

곡을 연 뒤 `get_song_info()`로 `title`, `composer`, `description`, 가사 원문 `lyrics`, Base64 PNG `cover_png`, 시작 명령 배열의 JSON 문자열 `initial_controls_json`을 읽는다. `get_song_seconds()`는 렌더링된 악보 위치를 초로 돌려주므로 템포 변경과 반복 점프도 반영된다. 소리 출력 지연을 자체 보정하는 게임은 그 시각을 `get_lyrics_at(seconds)`에 전달할 수 있다. 조회는 재생 위치를 바꾸지 않는다.

```gdscript
var info := $AmmAudioPlayer.get_song_info()
var cue := $AmmAudioPlayer.get_current_lyrics()
if not cue.is_empty():
    for row in cue.lines:
        print(row.sung, " | ", row.remaining)
```

`cue.text`는 표식을 제거한 전체 구절이다. 표시 구간은 `start_seconds`부터 다음 구절의 `end_seconds`까지다. 같은 시각의 번역은 별도 행이고 `enhanced`가 참인 행은 `sung`을 강조색으로 표시한다. 전주에는 빈 사전, 가사를 지우는 시각에는 빈 `lines`를 가진 구절을 돌려준다.
