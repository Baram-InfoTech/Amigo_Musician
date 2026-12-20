# 아미고 파일 규격 1 / Amigo file formats 1

아미고가 저장하는 AMI·AMM·AML·AMR 파일은 모두 규격 **1**을 사용한다. 제품의 버전, 파일 규격 번호, 악기 모음의 발행 번호는 각각 독립적이다. 번호를 읽기 전에 먼저 형식을 식별한다.

**English.** Amigo writes all four formats at version **1**. Identify the format first. Application, file and sound library releases advance independently.

## 어떤 파일을 보내야 하나요? / What to share

- **한 곡만 듣기** — [내장형 AMM](amm-ami-format.md)은 악기와 연주를 모두 담는다. 예를 들어 [First Light](../examples/first-light.amm) 하나로 재생할 수 있다.
- **악기를 여러 곡에 공유하기** — [연결형 AMM](../examples/linked/first-light.amm)과 [AMI 모음](../examples/linked/first-light.ami)을 상대 경로가 유지되도록 함께 배포한다. 악기 이름이 같아도 내용 해시가 다르면 자동 연결되지 않을 수 있다.
- **곡을 순서대로 듣기** — [AML](aml-format.md)과 목록이 가리키는 곡을 보낸다. 연결형 곡이 사용하는 AMI도 함께 보낸다.
- **브랜치를 포함해 편집 이어가기** — [AMR](amr-format.md)을 같은 이름의 AMM 옆에 둔다. AMR은 악기 음원을 보관하지 않는다. 악보가 서로 다르면 불러올 때 차이를 새 편집으로 남길지 선택한다.

**English.** A self-contained AMM plays on its own. A linked AMM needs matching instruments, preferably in banks at the original relative paths. Include every listed song and its banks when sharing an AML. Add the same-stem AMR beside an AMM to resume editing with its history.

```text
concert/
├── concert.aml           → opening.amm, finale.amm
├── opening.amm           → song.json + samples/
├── finale.amm            → performance.json → banks/strings.ami
├── banks/strings.ami     → instruments.json + samples/
└── finale.amr            → finale.amm (optional)
```

## 판독기 구현 / Reader checklist

| 파일 / File | MIME 유형 / Media type                 | 식별 및 버전 / Identification         |
| ----------- | -------------------------------------- | ------------------------------------- |
| AMM         | audio/x-amigo-musician-module          | ZIP · song.json 또는 performance.json |
| AMI         | audio/x-amigo-musician-instruments     | ZIP · instruments.json                |
| AML         | application/x-amigo-musician-playlist  | JSON · version, paths                 |
| AMR         | application/x-amigo-musician-revision  | 41 4D 52 01 · 60바이트 헤더           |

### 판독 순서 / Read order

앱의 [공개 버전과 플랫폼 빌드 번호](../release.toml)는 파일 규격 번호와 별도로 관리한다. AMM의 곡 정보, AMI의 악기 정보, AML의 경로 목록은 각각 자기 파일의 버전만 검사한다. AMR의 슬롯 세대는 저장할 때마다 달라질 수 있다. 파일을 다시 저장할 때 세대 번호나 악기 번호를 규격 번호에 맞춰 바꾸지 않는다.

**English.** Check each file independently. Product releases, platform builds, AMR commit generations and instrument indices do not identify a file format.

AMM·AMI는 ZIP 루트의 매니페스트, AML은 UTF-8 JSON 루트 객체의 정수 `version`이 **1**이어야 한다. AMR은 네 번째 바이트가 **0x01**이다. 숫자 1의 ASCII 문자(`0x31`)와 다르다. 버전이 없거나 잘못된 파일은 확장자나 앱 버전으로 추정해서 읽지 않는다. 이 규격의 JSON 예제는 표준 JSON을 사용한다.

**English.** Require integer `version` 1 in the ZIP root manifest for AMM/AMI and in the root JSON object for AML. Check the AMR signature including byte 0x01. A missing or unsupported version is an error. Do not infer it from a filename or a product version.

<a id="newer-files"></a>

### 지원 범위를 넘는 파일 / Newer files

파일 규격이 지원하는 번호보다 높으면 “새 버전의 파일입니다. 앱을 업데이트해 주세요.”라는 안내를 표시한다. 예를 들어 `AMI v3 > v1`은 모음이 규격 3이고 앱이 지원하는 규격은 1이라는 뜻이다. 이미 읽을 수 있는 곡에 연결된 AMI가 원인일 수도 있다. 파일 안의 번호만 고쳐도 본문은 바뀌지 않으므로 지원 앱에서 다시 연다.

- 파일이 없거나 형식이 잘못된 경우와 구분한다. 번호 누락, 문자열 `"2"`, 손상된 압축 데이터만으로는 업데이트가 필요하다고 판단하지 않는다.
- AML 자체가 새 규격이면 현재 목록을 유지한다. 자동 재생 중 개별 곡이나 연결 악기를 열 수 없으면 목록에 경고와 사유를 남기고 다음 곡을 시도한다.
- AMR만 새 규격이면 AMM을 열고 이력을 복원하지 않는다. 해당 AMR은 덮어쓰지 않는다.

**English.** A recognized format number above the supported version prompts an app update. For example, `AMI v3 > v1` means a bank requires format 3 and the reader supports 1. A missing or invalid version is a different error. Keep the current queue if the playlist itself is newer. During automatic playback, mark an unreadable song or bank with a warning and try the next song. A newer AMR leaves its song usable and its original history untouched.

### 파일 사이의 관계 / Resolving references

1. **목록**을 열면 [AML의 경로](aml-format.md)를 등장 순서대로 해석한다. 똑같은 경로가 두 번 들어 있어도 두 번째 항목을 유지한다.
2. 각 **곡**의 ZIP 루트에서 [내장형 또는 외부 연결형](amm-ami-format.md)을 판별한다. 내장형은 음원을 읽고, 연결형은 곡 파일의 부모 경로와 악기 모음의 상대 경로를 합친다.
3. **악기 모음**에서 요청된 루트와 그 루트가 참조하는 패치·샘플을 따라간다. 여러 루트가 같은 음원을 참조할 수 있다. 외부 연결형 곡의 악기 슬롯, 모음의 패치 번호, 곡의 채널 번호는 서로 별개의 인덱스다.
4. 편집기에서만 같은 이름의 **이력**을 찾는다. [AMR의 선택 노드](amr-format.md)를 복원해 현재 악보와 비교한다. 이력이 없어도 재생과 편집을 시작할 수 있다.

**English.** Read AML in order including duplicates. Identify each AMM variant before loading audio. Resolve each bank relative to its own song and traverse the chosen root's dependencies. A song's instrument slot, a bank's patch index and a track index are separate namespaces. Only the editor uses the optional AMR. Do not infer any file version from the application version.

## 구현할 때 구분할 값 / Values with distinct meanings

- **곡과 음원** — [AMM과 AMI](amm-ami-format.md#storage)의 매니페스트는 ZIP 방식 93(Zstandard)으로 압축한다. 개별 음원의 저장 코덱은 `samples[i].codec`에서, 복원할 PCM 자료형은 `format`에서 읽는다. [`pcm_ref`](amm-ami-format.md#shared-pcm)가 있으면 해당 번호의 원본 멤버를 읽는다. FLAC 스트림은 ZIP 방식 0으로 저장한다. 악기의 해시는 ZIP 파일 전체의 체크섬과 다르다.
- **번호와 단위** — [연주 영역](amm-ami-format.md#zones)의 장치 번호와 MIDI 채널은 1부터, 트랙·악기·음원 배열의 인덱스는 0부터 시작한다. 음표 위치와 길이는 박 단위, 파형 좌표는 프레임 단위, [LRC 가사](amm-ami-format.md#enhanced-lrc-a2)는 곡 시작부터의 시간이다.
- **경로와 이력** — [AML](aml-format.md)은 재생 순서와 곡 경로를, [AMR](amr-format.md)은 악보 변경분과 편집 시점을 담는다. 재생 목록에 이력이나 악기 모음을 직접 추가하지 않는다. [다른 파일에서 변환하는 법](module-conversion.md)은 별도 문서에 정리했다.

**English.** ZIP storage, decoded PCM type and instrument identity serve different purposes. In version 1, follow an optional `pcm_ref` to the earlier sample that owns the audio member. Device and MIDI channel numbers are one-based. Array indices are zero-based. Notes use beats, waveform coordinates use frames and lyrics use elapsed time. Playlists carry paths and history files carry score edits.

<a id="checks"></a>

## 재현 가능한 검사 / Reproducible checks

저장소 루트에서 다음 명령을 실행한다. 첫 검사는 Python 3.14 이상의 ZIP Zstandard 지원이 필요하다. 파일 구조 검사와 렌더링 검사는 서로 다른 오류를 찾는다.

```sh
python3 -m unittest discover -s tools/tests -p test_file_formats.py
cargo test --locked -p amm-runtime --test format_examples
cargo test --locked --bin amigo-player aml_public_example
cargo test --locked --bin amigo-musician edit_history::archive
cargo run --locked -p amm-runtime --example seek_profile -- examples/first-light.amm
```

- 첫 명령은 Git에 등록된 AMM·AMI의 매니페스트와 샘플 항목, 캐럴 AML의 경로를 검사한다. FLAC은 ZIP 내부에 그대로 저장하고, PCM은 채널 수 × 프레임 수 × 값당 바이트 수가 압축 해제 후 길이와 일치해야 한다.
- `format_examples`는 이 문서 모음의 최소 AMM·AMI를 직접 만들고 네 프레임의 PCM이 모두 같게 복원되는지 확인한다. 연결형 AMM은 AMI를 넣기 전에는 열리지 않고, 예제 모음을 넣으면 첫 음의 MIDI 번호가 69여야 한다.
- `aml_public_example`은 문서의 세 경로에서 첫 곡이 두 번 유지되는지와 잘못된 입력을 거부하는지 확인한다.
- `edit_history::archive`는 AMR 문서의 길이 변경과 실행 취소를 실제 악보에 적용한다. 잘린 커밋, 잘못된 노드 참조, 악기 번호 재연결도 검사한다.
- 마지막 명령은 10만 음표를 사용한 탐색 시간과 예제의 PCM 해시를 따로 출력한다. 음원은 48 kHz 스테레오, 10 ms 블록 단위로 최대 30초만 비교한다. 동일 환경에서 블록 수와 SHA-256을 비교한다. 저장 방식이나 ZIP 항목 순서만 바뀌었다면 파일 전체 해시가 달라도 PCM은 같을 수 있다.

**English.** Run from the repository root. The Python test needs Python 3.14+ for ZIP method 93. The Rust tests load the published song, bank and playlist examples and apply the documented history edit in both directions. They also exercise recovery and rebinding. The example separately times synthetic seeks and hashes up to 30 seconds of rendered 48 kHz stereo float PCM. Compare the block count and digest on the same host. The digest is a regression check, not a file-format field.
