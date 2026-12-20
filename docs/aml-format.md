# AML 재생 목록 규격 1 / Amigo playlist format 1

[전체 규격](file-formats.md) · [AMM과 AMI](amm-ami-format.md) · [First Light 목록 예제](../examples/listen.aml)

`.aml`은 아미고 플레이어가 읽는 **UTF-8 JSON** 파일이다. MIME 유형은 `application/x-amigo-musician-playlist`이다. 곡의 순서와 경로만 저장한다. 오디오, 재생 위치, 반복과 섞기 설정, 경고 및 화면에 표시하는 곡 정보는 포함하지 않는다.

**English.** An AML is a UTF-8 JSON playlist. Only paths and their order travel with the file. Audio, playback position, repeat and shuffle settings, errors and display metadata stay outside it.

## 직접 작성하기 / Write a playlist

저장소의 `examples` 폴더에 아래 내용을 `listen.aml`로 저장하면 내장형과 연결형 First Light를 차례로 연주한다. 마지막 항목은 첫 곡을 한 번 더 재생한다.

```json
{
  "version": 1,
  "paths": [
    "first-light.amm",
    "linked/first-light.amm",
    "first-light.amm"
  ]
}
```

- 루트는 객체다. 필수 필드 `version`은 정수 1이다. 문자열 `"1"`이나 미지원 번호를 쓰면 안 된다.
- 필수 필드 `paths`는 순서가 있는 배열이다. `[]`는 빈 목록이다. 각 항목은 비어 있지 않은 문자열이어야 한다. 같은 파일을 여러 번 넣어도 각각 별도 항목이다.
- 음악 파일만 지정한다. 다른 AML은 대소문자에 관계없이 중첩할 수 없다. 파일이 없거나 악기 연결에 실패하면 자동 재생 중 해당 곡에 경고를 표시하고 다음 곡을 시도한다.
- 작성기는 큰따옴표와 표준 JSON 이스케이프를 사용한다. BOM, 주석, 후행 쉼표는 생략한다. 데스크톱은 JSON5도 읽을 수 있다. 두 앱 모두 UTF-8 BOM을 허용하며 루트 객체에 버전과 경로 목록이 있어야 한다.

**English.** Save the example as `examples/listen.aml`. It plays both First Light variants and repeats the first entry. Require integer `version` 1 and an ordered `paths` array of nonempty strings. An empty array is valid. Preserve duplicates. Reject nested playlists regardless of case. Write standard JSON without BOM. Readers accept a BOM. A bare array is invalid. Desktop additionally accepts JSON5.

## 오류 처리 / Failure handling

예를 들어 `{"version":2,"paths":[]}`은 규격 1 플레이어에서 [업데이트 안내](file-formats.md#newer-files)를 표시한다. 빈 목록으로 교체하지 않는다. 반대로 규격 1 목록 안에서 개별 AMM만 더 높은 규격이면 자동 재생 시 그 곡에만 경고가 붙는다.

**English.** A newer AML prompts an update and leaves the existing playlist intact. If only a song in a supported playlist is newer, automatic playback flags that entry and continues.

`{"version":1,"paths":["a.amm","b.AML"]}`은 목록을 중첩하므로 전체가 잘못된 입력이다. 반면 `{"version":1,"paths":["a.amm","b.amm"]}`에서 첫 파일만 찾을 수 없는 경우 목록 자체는 유효하다. 이때 두 번째 곡의 위치는 처음부터 두 번째로 유지한다.

**English.** Reject a nested playlist at parse time. Keep a valid list intact when resolving one of its songs fails. Preserve the original indices for playback and diagnostics.

## 경로와 권한 / Paths and permissions

목록을 연 **폴더**를 기준으로 상대 경로를 해석한다. 위 두 번째 곡은 `examples/linked/first-light.amm`이고 이 곡의 악기는 `examples/linked/first-light.ami`다. 공유할 때는 폴더 전체를 복사하고 경로 구분자는 `/`를 권장한다.

- **데스크톱**에서는 절대 경로도 사용할 수 있다. 다른 컴퓨터로 옮기면 경로를 다시 지정해야 할 수 있다. Flatpak에서 포털이 목록만 전달한 경우 읽을 수 있는 원래 위치를 확인하고, 필요하면 음악 폴더 접근을 요청한다.
- **Android**에서는 외부 저장소 문서 제공자(`com.android.externalstorage.documents`)의 같은 볼륨에 있는 파일에 상대 경로를 사용할 수 있다. 다른 제공자의 `content://` 주소는 기기와 접근 권한에 의존한다. 곡이 보이지 않으면 해당 음악 폴더에 읽기 권한을 부여한다.

**English.** Resolve paths against the playlist directory. Each linked song resolves its own banks from its own directory. Prefer slash-separated relative paths for sharing. Desktop absolute paths and Android content URIs may work only on the originating device. Android relative paths require the external storage document provider on the same volume. Grant folder access when a single-document permission is insufficient.

### 경로를 두 번 해석하는 예 / Two relative paths

목록과 악기 모음의 기준 폴더가 다르다. 파일을 복사할 때는 다음 두 경로를 각각 확인한다.

```text
concert/lists/show.aml    paths[0]            = ../songs/intro.amm
concert/songs/intro.amm   instruments[0].bank = banks/strings.ami
concert/songs/banks/strings.ami
```

첫 경로는 `lists/`에서, 둘째 경로는 `songs/`에서 시작한다. 목록만 다른 폴더로 옮기면 첫 경로만 다시 계산한다. 곡과 악기 모음을 같은 상대 배치로 옮기면 곡에 저장된 악기 경로를 유지할 수 있다. AML에서 AMI를 직접 연주 항목으로 넣지 않는다.

**English.** Resolve each playlist entry against the playlist directory. Resolve a bank against the song directory. Moving only the playlist changes the first relative path. List playable songs, not instrument banks.

## 불러오기와 다시 저장 / Round trip

예제에서 첫 번째 곡을 재생한 뒤 같은 파일이 목록 뒤쪽에도 남는지 확인한다. 두 번째 곡의 AMI가 없으면 그 항목의 연결 문제를 해결한다. 누락된 경로를 자동으로 지우면 나중에 폴더를 다시 연결해도 원래 재생 순서를 되찾을 수 없다. 목록을 다른 위치에 저장할 때는 새 부모 폴더를 기준으로 같은 파일을 가리키는지 확인한다.

AML에는 앱이 계산한 제목·재생 시간·파일 크기, 오류 메시지, 재생 위치나 임의 섞기 상태를 기록하지 않는다. 폴더 접근 권한도 전송되지 않는다. 정수 버전이 다른 객체, 경로 대신 다른 AML을 넣은 목록, 빈 문자열 경로는 유효하지 않다.

**English.** Preserve missing entries and duplicates so that reconnecting a bank or music folder restores the intended sequence. When saving elsewhere, check that relative entries still resolve to the same files. Display metadata, playback position, shuffle state, diagnostics and folder permissions are local. Reject other versions, nested playlists and empty path strings.
