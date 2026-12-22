# AMM·AMI 파일 규격 1 / AMM and AMI specification 1

AMM은 악기를 내장하거나 외부 AMI 모음에 연결해 연주만 저장한다. AMI v1은 악기 정의와 샘플을 담는다. 파일의 종류와 버전은 ZIP 루트 매니페스트로 구분한다.

**English.** AMM supports embedded songs and performances linked to external instrument banks. Identify the variant by its root ZIP member. AMI v1 stores reusable instruments. [Importing other formats](module-conversion.md)

파일 연결에서 사용하는 MIME 형식은 `.amm`이 `audio/x-amigo-musician-module`, `.ami`가 `audio/x-amigo-musician-instruments`다.

**English.** File associations use `audio/x-amigo-musician-module` for `.amm` and `audio/x-amigo-musician-instruments` for `.ami`.

[전체 규격 / All formats](file-formats.md) · [재생 목록 / Playlist](aml-format.md)

## 구현자용 길잡이 / Implementation guide

- **악기 가져오기** — [샘플 저장](#storage), [악기와 매핑](#patches), [루트 목록](#bank)을 순서대로 읽는다.
- **곡 재생** — [연결형 판정](#linked), [곡과 트랙](#song), [가사 시각](#enhanced-lrc-a2)을 확인한다.
- **편집기 개발** — [연주 영역](#zones)과 [AMR 이력](amr-format.md)을 참고한다. 장치별 단축키와 매크로는 PC 설정에 두며 곡을 열 때 가져오지 않는다.
- **구현 검증** — [최소 파일](#fixtures)을 만든 다음 [검사 순서](file-formats.md#checks)에 따라 음원 복원과 연결을 확인한다.

**English.** For bank import, follow sample storage, patches and roots. For playback, resolve song type before interpreting track indices and lyrics. Editor input zones and AMR history are distinct from local shortcut and macro preferences.

### 파일을 여는 순서 / Format identification

| 파일 용도 / Purpose | 컨테이너와 식별자 / Identifier | 저장판 / Write | 읽는 판 / Read |
| ------------------- | ------------------------------ | -------------- | -------------- |
| 내장 악기 곡 / Song | ZIP · `song.json`              | 1              | 1              |
| 외부 악기 곡 / Song | ZIP · `performance.json`       | 1              | 1              |
| 악기 모음 / Bank    | ZIP · `instruments.json`       | 1              | 1              |
| 편집 이력 / History | 매직 / Magic `41 4D 52 01`     | 1              | 1              |

AMM의 ZIP 루트에는 내장형 `song.json`과 연결형 `performance.json` 중 하나만 있어야 한다. 둘 다 있거나 둘 다 없으면 재생 시간 조회, 악기 요구 목록 조회, 실제 열기가 모두 실패한다. 파일을 하나만 배포해 연주하려면 내장형으로, 여러 곡에서 같은 악기 모음을 공유하려면 연결형으로 저장한다. 선택 사항인 AMR은 뮤지션이 편집을 이어갈 때 사용한다. [AMR 1판의 바이너리 규격](amr-format.md)

**English.** Include exactly one song manifest at the ZIP root. Summary, requirements and playback readers reject both ambiguous and missing manifests. Distribute an embedded song on its own or ship a linked song with its AMI banks at the recorded relative paths. The companion AMR stores editor history separately. File versions are independent of the application release.

악기 패치의 선택 필드 `keyboard_q_octave`는 컴퓨터 키보드의 Q에 배정한 도의 옥타브(정수 2~8)다. 생략하면 뮤지션은 현재 주법의 연주음을 가장 많이 칠 수 있는 Q 옥타브를 고른다. 동점이면 Q 자체를 연주할 수 있는 배치, 그다음에는 기본 키 배치와 가까운 옥타브를 우선한다. 외부 악기 AMM은 악기 슬롯에 같은 필드를 저장해 AMI 설정을 덮어쓸 수 있다. 이 연주면 설정은 악기의 소리 해시 계산에서 생략한다.

**English.** The optional patch field `keyboard_q_octave` (integer 2–8) sets the octave of C played by Q. Without it, Musician fits the keyboard to the playable notes of the active technique. A linked AMM can override the bank setting per instrument slot. Omit the field when fingerprinting the instrument.

<a id="linked"></a>

### 외부 악기 AMM / Linked performances

외부 악기 AMM에는 Zstandard로 압축한 `performance.json` 하나가 들어간다. 아래 한 채널 예제는 저장소의 `first-light.ami`와 같은 폴더에서 열 수 있다.

<!-- performance.json -->
```json
{
  "version": 1, "title": "Andante", "bpm": 76, "mute_all_channels": false,
  "instruments": [{"bank":"first-light.ami","name":"Bell keys","hash":"d85baafee8be833df6e406b9203c9190b34e1fdb535c867c13674cb593bdae71"}],
  "tracks": [{"name":"Bells","patch":0,"notes":[{"at":0,"len":1,"key":69,"strength":0.8,"patch":null}],"mute":false}],
  "controls": []
}
```

- `tracks[].patch`와 개별 음의 `patch`는 이 파일의 `instruments` 슬롯 인덱스다. 채널 믹스, 공간 배치, 음별 세기, 템포·컨트롤러 이벤트의 의미는 내장형과 같다. 가져오기 원본의 부가 자료인 `details`는 외부 악기 AMM에서 생략한다.
- `bank`는 AMM이 위치한 폴더를 기준으로 한 UTF-8 상대 경로다. 구분자는 `/`이며 상위 폴더는 `..`로 표시한다. 절대 경로, 드라이브 접두사, 역슬래시는 사용하지 않는다. AMM과 AMI의 상대 배치를 유지하면 함께 이동할 수 있다.
- 파일이 없거나 필요한 해시가 빠졌으면 뮤지션·플레이어는 해당 경로와 사용된 악기 이름을 표시한다. 같은 악기가 든 AMI를 선택하면 재생할 수 있다. 뮤지션에서 다시 저장하면 새 위치를 기준으로 경로를 기록한다. 게임 런타임은 등록된 모든 AMI의 루트 악기에서 해시를 검색한다.
- 해시는 SHA-256 소문자 16진수다. 루트 패치에서 너비 우선으로 의존성을 모으고 패치와 샘플을 최초 방문 순서로 재번호화한다. 각 패치의 `keymap`은 키 번호 오름차순, 다음으로 `regions`는 배열 순서로 순회한다. 패치 이름을 빈 문자열로 설정하고 `keyboard_q_octave`를 생략하며 `auxiliary`를 false로 정규화한다. 해시 입력은 ASCII `amigo-instrument-v1`과 NUL, 정규화 패치 배열 JSON의 바이트 길이(u64 LE)와 UTF-8 바이트, 이어서 샘플별 레이트(u32 LE), 채널 수(u16 LE), 인터리브 F32 LE PCM의 SHA-256 원시 32바이트다. I16은 저장된 정수값을 32768로 나눠 F32로 변환한다. 패치 JSON은 참조 구현의 필드 순서, 기본값 생략 규칙, 숫자 직렬화와 일치해야 한다. 파일명·샘플 출처·압축 방식은 해시에 들어가지 않는다. [참조 구현](../runtime/src/linked.rs)

실제 검증용 [연주 파일](../examples/linked/first-light.amm)과 [악기 모음](../examples/linked/first-light.ami)은 같은 디렉터리에 둔다. 예제의 `Bell keys` SHA-256은 `d85baafee8be833df6e406b9203c9190b34e1fdb535c867c13674cb593bdae71`이다.

**English.** A linked AMM contains a single Zstandard ZIP member, `performance.json` version 1. Track and note patch indices address its instrument slots. Each slot identifies a root instrument by lowercase SHA-256 and carries a display name and a UTF-8 bank path relative to the song directory. Keep both files in the same relative arrangement when moving them. The desktop apps offer to locate a missing or mismatched bank. Engines resolve by content across registered banks and can override an entire zero-based channel before opening the song. Instrument identity uses the canonical reachable patch graph and decoded audio. Use the reference encoder for the exact hash preimage.

## 1. 컨테이너 / Container

두 형식은 **ZIP**이다. 매니페스트와 원시 PCM 멤버는 각각 **Zstandard 방식 93**, AMM·AMI v1의 FLAC 멤버는 **Stored 방식 0**으로 저장한다. 일반 ZIP 도구를 사용할 때도 이 방식의 지원 여부를 확인한다. 파일 이름은 아카이브 루트에 상대적인 경로이고 대소문자를 구별한다. 필수 멤버 이름은 한 번씩만 쓴다. 저장 순서는 자유다.

Both formats are ZIP archives. Use ZIP method 93 (Zstandard) for manifests and raw PCM, and method 0 (Stored) for FLAC members. Member paths are case-sensitive, relative to the archive root, and unique. Readers locate them by name in any order.

```text
song.amm                          instruments.ami
├── song.json                     ├── instruments.json
├── samples/0.flac                ├── samples/0.flac
├── samples/1.pcm                 ├── samples/1.pcm
└── …                             └── …
```

- 매니페스트는 UTF-8 표준 JSON 객체다. 필드명과 열거값은 대소문자를 구별한다. 작성기는 세 매니페스트 모두 정수 `version`을 1로 쓴다. 판독기는 다른 번호를 거부한다. **English.** Write case-sensitive UTF-8 JSON with integer `version` 1. Reject unsupported versions.
- `song.json`, `performance.json`, `instruments.json`의 최상위 `version`이 지원 범위보다 높으면 [앱 업데이트를 안내](file-formats.md#newer-files)한다. 외부 모음의 버전은 그 모음을 열 때 확인한다. 상위 규격의 AMI를 경로 누락으로 취급하지 않는다.
- **English.** Check the root version of each manifest independently. Report a newer linked bank as requiring an app update, even if it was found at the correct relative path.
- `pcm_ref`가 없는 샘플 배열의 인덱스 `i`마다 코덱에 따라 `samples/{i}.pcm` 또는 `samples/{i}.flac`이 필요하다. 번호는 0부터 시작하는 십진수이며 앞에 0을 붙이지 않는다. 모든 트랙·패치·샘플 참조도 해당 파일 **안의** 배열 인덱스다. **English:** Provide one audio member per sample array entry without `pcm_ref`. Use unpadded decimal indices. Track, patch and sample references are zero-based and local to the archive.
- AMI·AMM에는 파일 크기, 매니페스트 크기, 복원 PCM 합계에 대한 별도의 상한이 없다. ZIP의 32비트 크기·오프셋이나 16비트 엔트리 개수로 표현할 수 없으면 ZIP64를 사용한다. 열 수 있는 규모는 기기의 주소 공간, 메모리와 임시 디스크 여유에 따라 달라진다. 라이선스나 크레디트는 별도 멤버에 넣을 수 있다. 재생에는 필요하지 않으며 편집 후 저장할 때 임의의 부가 멤버가 유지된다는 보장은 없다. **English:** AMI and AMM impose no fixed archive, manifest or aggregate PCM size cap. Use ZIP64 when a member size, offset or entry count exceeds classic ZIP fields. Readers are subject to available address space, memory and storage. Optional credits and license files do not affect playback. Editors may omit extra members on resave.

<a id="shared-pcm"></a>

**중복 PCM 공유 / Shared PCM**

`pcm_ref`는 **규격 1**의 선택 필드다. 이 필드를 사용해도 `version`은 1이다. AMI와 내장형 AMM은 샘플의 출처와 논리 인덱스를 유지하면서 같은 PCM을 한 번만 저장할 수 있다. 같은 파일에서 `rate`, `channels`, `format`, `frames` 및 모든 PCM 값의 비트가 일치하면 처음 등장한 샘플에만 음원 멤버를 쓰고, 이후 샘플에 그 인덱스를 선택 필드 `pcm_ref`로 기록한다. `source`, 패치의 기준음·반복점·엔벌로프 등은 공유 대상이 아니다.

```json
[
  {"rate":44100,"channels":1,"format":"I16","frames":44100,"codec":"flac","source":"A.wav"},
  {"rate":44100,"channels":1,"format":"I16","frames":44100,"codec":"flac","source":"B.wav","pcm_ref":0}
]
```

위 두 항목의 실데이터는 `samples/0.flac` 하나다. 두 번째만 불러오더라도 첫 번째의 데이터를 읽고 두 번째의 출처와 설정을 적용한다. 참조 `j`는 `0 ≤ j < i`인 정수여야 하며 대상에 `pcm_ref`가 있거나 두 항목의 `rate`, `channels`, `format`, `frames`, `codec` 중 하나라도 다르면 거부한다. 앞선 파일처럼 참조가 없는 항목은 자기 인덱스를 사용한다. 같은 규격 번호라도 `pcm_ref` 도입 전의 판독기는 참조된 멤버를 찾지 못할 수 있다. 이 경우 구형 앱에서 규격 번호만으로 업데이트 필요 여부를 감지할 수 없다.

**English.** The format number stays at 1 with or without shared PCM. In AMI and embedded AMM, an optional integer `pcm_ref` on sample `i` points directly to the first identical PCM entry `j` in the same file. Require `0 ≤ j < i`, no reference on `j` and identical `rate`, `channels`, `format`, `frames` and `codec`. Reject invalid references. Compare PCM bit for bit before sharing. Store only member `j`. Decode it even if only `i` was selected. Preserve the logical index, source label and all patch settings separately. Entries without this field own their audio. Older readers may fail to load archives with shared PCM.

**음원별 무손실 판정 / Lossless selection per sample**

`format`은 복원할 PCM 자료형이고 `codec`은 저장 방법이다. 예를 들어 `F32`인 샘플도 모든 값이 16비트 정수 격자 위에 있으면 16비트 FLAC으로 저장하고 읽을 때 다시 `F32`로 복원한다. 한 파일에서 샘플마다 다른 조합을 쓸 수 있다.

1. FLAC으로 표현할 수 있는 프레임 수·채널 수·샘플레이트인지 확인한다. 참조 저장기는 정수 PCM에 16비트를 사용한다.
2. 부동소수점 샘플은 모든 값에 대해 `x × 2^(b−1)`이 부호 있는 b비트 정수로 정확하게 표현되는 가장 작은 b를 16, 24, 32 순으로 찾는다. 예를 들어 `[0, 2^-23, -0.5]`에는 24비트가 필요하다.
3. 유한한 값 중 하나라도 위 조건을 만족하지 않거나 음의 0을 포함하면 전체 샘플의 원시 PCM을 Zstandard로 압축한다. 양의 1은 정수 범위 밖이고 음의 1은 범위 안이다. NaN과 무한대는 거부한다.

**English.** Keep the decoded PCM format separate from its storage codec. Choose the smallest signed FLAC grid (16, 24 or 32 bits) that preserves every value. Use Zstandard over raw little-endian PCM when FLAC cannot preserve the sample, including negative zero or positive one. Reject non-finite data.

**판독 순서 / Reader order.** 먼저 예상하는 매니페스트의 이름·압축 방식·크기를 확인하고 버전을 읽는다. PCM을 할당하기 전에 샘플별 프레임 정렬과 길이 계산의 정수 오버플로를 검사한다. 재생 전에 인덱스 범위, 음높이·세기 범위, 구간 순서를 검증한다. 필수 필드가 빠지거나 참조가 끊어진 파일은 오류로 처리한다. 저장기는 부동소수점 필드에 유한한 값만 쓴다.

Check the expected manifest name, compression, size and version first. Check frame alignment and guard size arithmetic against overflow before allocation. Validate all references, ranges and segment boundaries before playback. Reject missing required fields and invalid references. Use finite numbers for all floating-point fields.

<a id="storage"></a>

### AMM·AMI v1 샘플 저장 / Sample storage

내장형 AMM v1과 AMI v1에서는 각 샘플에 문자열 `codec`과 정수 `frames`(채널당 프레임 수)가 필수다. `format`은 복원할 논리 PCM 형식이다. 아래 `i`는 참조를 해석한 실제 멤버 번호다. `codec: "flac"`은 헤더를 포함한 네이티브 FLAC 스트림을 `samples/{i}.flac`에 ZIP Stored(방식 0)로 담는다. `codec: "zstd"`는 아래에 정의된 인터리브 PCM을 `samples/{i}.pcm`에 ZIP 방식 93으로 담는다. 복원할 바이트 수는 두 코덱 모두 `frames × channels × 논리 값당 바이트`로 계산한다. FLAC의 채널·레이트·디코딩 프레임 수는 매니페스트와 일치해야 한다.

I16은 16비트 FLAC을 쓴다. F32는 모든 값에 대해 16, 24, 32비트 중 가장 작은 공통 정밀도에서 부호 있는 정수로 변환한 뒤 같은 F32 비트로 복원되는지 검사한다. 디코딩은 정수 × 2^(1−비트 수)다. 음의 0, 정수 격자 밖의 값, FLAC 범위 밖의 채널 수·레이트, 빈 샘플은 zstd 경로를 쓴다. 현재 작성기가 FLAC을 선택하는 샘플 범위는 1–8채널, 1–1,048,575 Hz, 1 이상 2³⁶ 미만 프레임이다. 각 샘플을 독립적으로 읽을 수 있다.

**English.** Every v1 sample declares `codec` and `frames` (per channel). For example, `{"rate":44100,"channels":2,"format":"F32","frames":44100,"codec":"flac"}` represents one second of stereo. Store native FLAC with ZIP method 0 or raw logical PCM with method 93. Match decoded frame count, rate and channels. Calculate each sample’s logical size as frames × channels × bytes per value. FLAC uses signed 16-bit integers for I16 and the smallest exact common signed 16/24/32-bit grid for F32, normalized by 2^(bits−1). Use raw Zstandard for values or dimensions FLAC cannot reproduce exactly, including negative zero. The current encoder accepts 1–8 channels, rates up to 1,048,575 Hz and 1 through 2³⁶−1 frames for FLAC.

## 2. 샘플과 파형 좌표 / Samples and frame coordinates

`samples[i]`에는 `rate`(Hz, 양의 32비트 부호 없는 정수), `channels`(정수 1–32), `format`이 필수다. 선택 문자열 `source`는 출처 표기다. 예를 들어 원본이 24비트 WAV여도 실제 PCM은 `format`을 읽어 해석한다. 한 곡 안에서 샘플마다 레이트·채널 수·정밀도가 달라도 된다.

Every sample requires `rate` in Hz (1 through 4,294,967,295), `channels` (1–32) and `format`. The optional `source` string describes provenance. Each sample has its own rate, channel count and encoding.

| format | 값당 바이트 / Bytes | 리틀엔디언 인코딩 / Little-endian encoding                            |
| ------ | ------------------- | --------------------------------------------------------------------- |
| I16    | 2                   | 부호 있는 정수 / Signed integer. Decode as value / 32768.             |
| F32    | 4                   | 유한한 단정도 실수 / IEEE 754 binary32. All stored values are finite. |

PCM에는 헤더가 없다. 한 프레임의 채널 값을 연달아 쓴 뒤 다음 프레임을 쓴다. 스테레오라면 `L0 R0 L1 R1 …` 순서다. 프레임 수는 `복원된 PCM 바이트 수 ÷ (channels × bytes_per_value)`이며 나머지는 0이어야 한다. PCM 채널 수와 곡의 악기 트랙 수는 별개다.

PCM is headerless and interleaved by frame. Divide the decoded logical PCM byte count by channels times bytes per value to obtain an integral frame count. PCM channels describe a recording. Song tracks describe performances.

<a id="patches"></a>

## 3. 공통 악기 모델 / Shared instrument model

`patches[i]`가 실제 악기 정의다. 같은 샘플을 가리키는 두 패치는 서로 다른 기준음, 구간, 주법을 가질 수 있다. 다음 필드는 필수다.

Each patch can configure its own tuning, segments and articulation even when sharing PCM. The table lists the required fields.

| 필드 / Field | JSON type | 의미 (한국어)                      | Meaning                                             |
| ------------ | --------- | ---------------------------------- | --------------------------------------------------- |
| name         | string    | 화면에 표시할 악기 이름            | Display name                                        |
| family       | string    | 건반·타악기·현악기·관악기          | Keys, Drums, Strings, Wind                          |
| sample       | integer   | PCM을 찾을 샘플 인덱스             | Index into samples                                  |
| root         | integer   | 녹음된 원음의 높이                 | Original sample pitch, MIDI key 0–127 (60 = C4)     |
| mode         | string    | 한 번 재생·게이트·루프             | OneShot, Gate, Loop                                 |
| points       | array     | 시작·반복 시작·반복 끝·종료 프레임 | Four frame indices [start, loopStart, loopEnd, end] |
| gain         | number    | 선형 음량 배율 (1은 원래 크기)     | Linear amplitude multiplier, 1 = unity              |
| attack       | number    | 소리가 커지는 시간 (초)            | Attack time in seconds                              |
| release      | number    | 키를 놓은 뒤 감쇠 시간 (초)        | Release fade duration in seconds                    |

`points`는 작은 값부터 나열한 0 이상의 정수 네 개다. `0 ≤ start ≤ loopStart ≤ loopEnd ≤ end ≤ frames`, `start < end`를 만족한다. 끝점은 포함하지 않는다. `root`에서 원래 속도로 재생하고 반음 12개를 올리면 두 배 속도로 읽는다. 어택과 릴리스는 초 단위로 0 이상을 사용한다.

Use ordered nonnegative frame offsets with an exclusive end, as shown above. At the root key the sample plays at its recorded rate. Transposing up an octave doubles the rate. Author attack and release in nonnegative seconds.

```text
start              loopStart            loopEnd              end
  |---- attack -------|==== sustain =======|----- tail --------|
                      ^                    |
                      +--------------------+    key held (Loop)
                                           ---> key released
```

- `OneShot`은 샘플 끝까지 한 번 재생한다. `Gate`는 키를 놓으면 릴리스를 시작한다. `Loop`는 키를 누르는 동안 반복한다. 뮤지션의 일반 루프에서 키를 반복 시작 전에 놓으면 도입부를 마치고 반복 끝에서 꼬리를 재생한다. 반복 중 놓으면 현재 회차를 마친 뒤 꼬리로 이어진다. **English:** OneShot normally plays through. Gate releases on key-up. For a native Musician loop, early key-up finishes the attack and skips the sustain segment. Key-up within a loop finishes the current pass and continues into the tail.
- 선택 필드 `fade_on_release`는 모든 모드에서 키를 놓은 뒤 페이드 사용 여부를 정한다. 생략 또는 `null`이면 Gate에서만 기본으로 켜진다. 일반 Loop의 릴리스 페이드는 꼬리에 진입할 때 시작하며, 꼬리가 없으면 키를 놓은 시점부터 루프에서 감쇠한다. 선택 정수 `crossfade`는 루프 경계 혼합 길이(프레임)이며 기본 0, 유효 최대값은 루프 길이의 절반이다. **English:** Optional `fade_on_release` overrides the mode default. A native loop fades on entering the tail, or immediately while looping if it has no tail. Optional `crossfade` is measured in frames, defaults to zero, and is capped at half the loop length.
- `default_level`은 초기 음 볼륨(0–1, 기본 1), `auxiliary`는 보조 패치 표시(기본 false)다. `keymap`은 입력 키 번호 문자열을 대상 **패치 인덱스**에, `note_map`은 입력 키를 실제 발음할 **음 번호**에 연결한다. 두 맵은 기본 빈 객체다. 부모가 페이드를 명시하면 매핑된 음성에도 부모의 페이드와 릴리스 시간이 적용된다. **English:** Optional `default_level` defaults to 1, `auxiliary` to false. The optional maps use decimal MIDI key strings such as `"60"`. A keymap selects a patch, a note map transposes the played note. Mapped voices inherit an explicitly configured parent release override.

### 음색 엔벌로프와 변조 / Voice envelope and modulation

AMI 및 AMM 패치에 선택 객체 `tone`을 쓸 수 있다. 루트 악기의 객체가 있으면 하위 샘플의 객체 전체를 대체한다. 양쪽 모두 생략하면 종전의 어택·릴리스와 필터 우회 동작을 사용한다. 어택과 릴리스 시간은 기존 패치 필드를 사용한다. 새 제어 이름을 읽으려면 이 확장을 지원하는 재생기가 필요하다.

**English.** Optional patch object `tone` extends the existing manifests. A root tone replaces the target voice's entire tone, including on release-triggered samples. Otherwise the target tone applies. Missing members take the defaults below. Older players may ignore tone or reject songs using new control names.

```json
{
  "tone": {
    "delay": 0, "hold": 0.025, "decay": 0.56, "sustain": 0.94,
    "cutoff_hz": 8800, "q": 0.72,
    "sweep_octaves": 0.12, "sweep_seconds": 0.17,
    "brightness_source": "Brightness", "brightness_octaves": 1.4,
    "vibrato_source": "Wheel", "vibrato_hz": 5.39, "vibrato_cents": 15
  }
}
```

- **음량.** `delay`, `hold`, `decay`는 각각 0–60초, 기본 0이다. 지연 후 기존 `attack` 동안 선형으로 1까지 상승하고 홀드·감쇠를 거쳐 `sustain`(0–1, 기본 1)에 도달한다. 페이드가 적용되면 키를 놓은 순간의 레벨에서 기존 `release` 동안 0으로 감쇠한다. 샘플 끝과 루프 규칙은 그대로 적용된다. **English.** Delay, attack, hold, decay and sustain determine linear gain before note-off. A fading release starts from the instantaneous envelope level.
- **필터.** `cutoff_hz` 기본 0은 우회, 활성 범위는 20–24000 Hz. 2차 저역 통과의 `q`는 0.1–12, 기본 0.7071이다. `sweep_octaves`(−8…8, 기본 0)의 초기 차단 주파수 편차는 `sweep_seconds`(0–60초, 기본 0) 동안 옥타브 단위로 선형 감소한다. 0초이면 스윕을 적용하지 않는다. `brightness_octaves`(0–8, 기본 1)는 밝기 컨트롤 양 끝에서의 ±옥타브 폭이다. **English.** Multiply cutoff by 2 raised to the sum of sweep and brightness offsets. Brightness at 50% adds zero octaves. Clamp the cutoff below Nyquist for the output rate.
- **변조.** `vibrato_hz`(0–20, 기본 5)와 `vibrato_cents`(0–200, 기본 0)는 사인 LFO의 주파수와 휠 최대 깊이다. 각 음의 위상은 0에서 시작한다. **English.** Instantaneous pitch offset in cents is bend plus `sin(2π × vibrato_hz × voice_seconds) × vibrato_cents × vibrato_input`. Filter and pitch modulation continue on sounding voices. Both modulation inputs are selectable.

- **입력 연결.** `vibrato_source`의 기본은 `Wheel`, `brightness_source`의 기본은 `Brightness`다. 두 대상에 각각 `Wheel`, `Brightness`, `Dynamics`, `Expression`, `Pressure`, `Velocity` 중 하나를 지정한다. 입력값은 0–1이고, 필터는 `(입력 × 2 − 1) × brightness_octaves`를 쓴다. `Velocity`는 발음 시점의 노트 세기, 나머지는 해당 채널의 현재값이다. **English.** Pick an independent source for vibrato depth and cutoff offset. Velocity is latched at note-on. All other sources follow the live or recorded channel value.

### 사운드폰트 보이스 · SoundFont voices

AMI와 AMM의 패치는 선택 객체 `soundfont`를 가질 수 있다. SF2와 SF3 가져오기는 각 샘플 영역의 설정을 하위 패치에 저장한다. 같은 프리셋의 레이어들도 서로 다른 전송량과 배타 그룹을 가질 수 있다. 루트 패치에 이 객체를 지정하면 하위 패치의 설정을 대체한다.

```json
{
  "soundfont": {
    "chorus": 140,
    "reverb": 70,
    "exclusive_class": 0,
    "generators": [[22, 0]],
    "routes": [
      {"source": 159, "destination": 8, "amount": 1200, "secondary": 0, "transform": 0}
    ]
  }
}
```

- `chorus`와 `reverb`는 0~1000이며 1000이 100% 전송이다. 믹서는 각 보이스의 전송 신호를 합산하고 스테레오 코러스와 리버브를 한 번씩 처리한다. 음표가 끝난 뒤에도 잔향을 재생한다.
- `exclusive_class`는 0이면 비활성, 1~127이면 배타 그룹이다. 같은 채널과 같은 프리셋에서 다음 음이 시작되면 그 그룹의 이전 보이스를 10 ms 동안 감쇠한다. 같은 음표가 동시에 시작한 레이어는 함께 울린다.
- `generators`에는 추가 기본 생성기 값이 `[연산자 번호, 값]`으로 들어간다. `routes`는 가져오기에서 해석한 최종 라우팅 목록이다. 악기 로컬 영역의 같은 경로가 글로벌 경로를 대체하며, 프리셋 단계의 기여는 악기 단계에 더해진다. 입력·대상·보조 입력·변환이 같으면 같은 경로다. 0인 양도 기본 경로를 끌 수 있다.
- 예제는 CC31을 올리면 필터 컷오프를 최대 한 옥타브 올린다. 주 입력과 보조 입력은 SF의 부호 없는 16비트 소스 연산자이며 CC 플래그, 방향, 극성, 곡선을 보존한다. 두 입력과 부호 있는 양을 곱한 뒤 변환 0(선형) 또는 2(절댓값)를 적용한다. AMM은 일반 CC와 개별 건반 압력을 각각 `{"MidiCc":31}`, `{"KeyPressure":60}` 같은 제어 대상으로 기록한다.
- 공유 Rust 엔진은 음높이, 음량, 패닝, 필터, 볼륨·변조 엔벌로프, LFO, 샘플 시작·끝·루프 주소 및 효과 전송을 반영한다. 주소 변조는 노트 시작 시 평가한다. 모듈레이터를 다른 모듈레이터에 연결하는 링크 입력과 제조사 고유 연산의 재생은 지원 범위 밖이다. 코러스·리버브 음색은 엔진의 효과 구현에 따라 달라진다.

**English.** Optional patch object `soundfont` stores resolved voice modulation routes, extra generator values, permille chorus/reverb sends and a 7-bit exclusive class. Routes retain the SF source, destination, signed amount, secondary source and transform. Local routes override matching global routes at each hierarchy level. Preset contributions add to instrument contributions. The native mixer sums post-fader sends into shared stereo effects and plays their tails. A new note fades older voices with the same nonzero class, channel and preset over 10 ms. Simultaneous layers of the new note survive. Sample address modulation is evaluated at note-on. Linked modulators and vendor-specific operators are unsupported.

### 트래커 보이스 / Tracker voices

AMM·AMI 패치의 선택 필드 `tracker`는 `next_note` (Cut, Continue, Off, Fade), `fade_per_tick` (0–1), `volume` (시간순 [틱, 0–1 레벨] 배열), `sustain`과 `repeat` (양 끝을 포함하는 틱 범위 또는 null)를 가진다. 엔벌로프 지점 사이의 레벨은 선형 보간한다. 키를 누르는 동안 서스테인 범위가 일반 반복 범위보다 우선한다. 페이드가 활성화되면 매 틱 남은 게인에서 `fade_per_tick`을 뺀다.

선택 필드 `tracker.period_mode`가 `Linear` 또는 `Amiga`이면 구형 ModPlug 방식의 정수 주기로 발음한다. 생략하면 기존 음정 계산을 사용한다. 패치의 선택 필드 `sample_loops`는 `normal_ping_pong`(불리언), `sustain`(원본 PCM의 [시작 프레임, 제외되는 끝 프레임] 또는 null), `sustain_ping_pong`(불리언)을 가진다. 일반 루프의 경계는 `points[1..=2]`를 쓴다. 키를 해제하면 서스테인 구간을 빠져나와 일반 루프 또는 샘플 끝으로 진행한다. **English.** Optional period mode selects the legacy integer pitch register. Sample sustain and normal loops have independent directions and end-exclusive bounds in original PCM frames.

AMM 음표의 선택 필드 `articulation`은 `offset` (시작 위치에서 더할 PCM 프레임 수), `pitch` (발음 후 [틱, 원음 대비 반음] 배열), `end` (명시적인 종료 동작 또는 null)를 갖는다. 피치 값은 다음 지점까지 유지한다. null은 패치의 다음 음 동작을 사용한다. 프로젝트의 선택 필드 `tracker_end`는 마지막 행 끝의 박 위치다. 이 필드가 있으면 1박을 24틱으로 나누고 출력 샘플레이트에서 틱 길이를 정수 프레임으로 내린다. 편집으로 추가된 음과 제어는 이 위치를 넘어 연주할 수 있다.

**English.** Optional patch tracker settings store per-voice volume envelope points, inclusive sustain/repeat tick ranges, fade decrement and new-note action. Optional note articulation specifies a PCM frame offset, stepped pitch in semitones relative to attack, and an optional end-action override. Tracker song timing uses 24 ticks per quarter note and floors frames per tick at the output rate.

#### IT 중복음과 변조 / Duplicate voices and modulation

- `tracker.duplicate`는 선택적인 두 원소 배열이다. 첫 값은 `Note`, `Sample`, `Instrument` 중 하나이고 둘째 값은 `Cut`, `Off`, `Fade` 중 하나다. 같은 트랙·같은 악기의 이전 보이스를 검사한다. `Note`는 키 매핑 전 입력음, `Sample`은 발음에 선택된 샘플을 비교한다. 예를 들어 `["Note","Fade"]`는 같은 건반을 다시 누르면 이전 보이스의 페이드를 시작한다.
- `tracker.pan_env`, `pitch_env`, `filter_env`는 선택적인 독립 엔벌로프다. 각각 `points`에 시간순 `[틱, 값]`을 1개 이상 저장한다. 값은 −32…+32이고 지점 사이는 선형 보간한다. `sustain`과 `repeat`는 양 끝을 포함하는 틱 범위 또는 null이다. `carry`가 참이면 같은 채널에서 직전 악기가 이어질 때 해당 엔벌로프의 위치를 이어받는다. 기본값은 거짓이다.
- 패닝은 현재 팬에서 가까운 스테레오 경계까지의 거리를 기준으로 좌우로 움직인다. 피치 엔벌로프 1단위는 반음의 절반이다. `tracker.filter`는 선택적인 `[컷오프, 공명]`이며 각 레지스터는 0…127이다. 필터 엔벌로프만 있으면 초기값은 `[127,0]`이다. 필터는 보이스마다 좌우 채널의 이력을 따로 유지한다.
- `articulation.vibrato`는 `[틱, 반음 변위]`를 저장한다. 값은 다음 지점까지 유지되고 포르타멘토와 피치 엔벌로프에 더해진다. `articulation.retrigger`에는 샘플을 처음부터 다시 읽을 틱을 저장한다. `articulation.tail`은 잔향 보이스에 적용할 `[틱, Cut|Off|Fade]` 배열이다. 세 배열의 기본값은 빈 배열이며, 틱은 발음 시점 기준으로 엄격히 증가한다. 재시작과 잔향 명령은 1틱부터 가능하다.

**English.** Duplicate checks are scoped to one source track and instrument, including its detached voices. Signed panning, pitch and filter envelopes have independent tick cursors, inclusive sustain and ordinary loops, and optional carry. Pitch uses 50 cents per envelope unit. A filter register pair contains 7-bit cutoff and resonance. Stepped note vibrato is in semitones. Retrigger events restart the live sample cursor. Tail events cut, release or fade lingering voices. All event times are relative to note onset.

### 샘플 영역과 주법 / Regions and articulations

`techniques`는 주법 이름 배열(최대 101개), `switches`는 건반 번호 문자열을 주법 인덱스에 연결하는 객체다. 기본 주법은 0이며, 이름이 없어도 0번을 사용할 수 있다. `regions`는 샘플 영역 배열이다. 세 필드는 모두 생략 가능하며 기본은 빈 배열 또는 빈 객체다.

Optional `techniques`, `switches` and `regions` default to empty. Technique zero is the default even for unnamed techniques. Keyswitches select a technique. At most 101 names are supported.

| 영역 필드 / Field | Type              | 의미 (한국어)                    | Meaning                                                   |
| ----------------- | ----------------- | -------------------------------- | --------------------------------------------------------- |
| target            | integer           | 대상 패치                        | Local patch index supplying the sample voice              |
| keys              | [integer,integer] | 입력 음역 (양 끝 포함)           | Inclusive input MIDI key range, 0–127                     |
| strength          | [number,number]   | 입력 강도 범위 (양 끝 포함)      | Inclusive input strength range, 0–1                       |
| technique         | integer           | 활성 주법 번호                   | Required technique index                                  |
| sequence          | [integer,integer] | 1부터 세는 순번과 전체 순환 길이 | [one-based position, cycle length], 1 ≤ pos ≤ len ≤ 65535 |
| trigger           | string            | 누름·첫 음·레가토·놓음           | Attack, First, Legato, Release                            |
| interval          | integer or null   | 레가토 음정 차 (반음)            | Optional signed 16-bit legato interval in semitones       |
| gain              | number            | 레이어 음량 배율                 | Nonnegative multiplier applied to the target patch gain   |
| dynamic           | array or null     | 강약 레이어의 하한·정점·상한     | Optional [low, peak, high], ordered in 0–1                |

영역의 `interval`·`dynamic`은 생략할 수 있다. 영역이 비어 있으면 `keymap`으로 음성을 선택하고 매핑이 없으면 현재 패치를 쓴다. 영역이 있으면 입력 키·강도·주법·순번·트리거 조건이 맞는 **모든** 영역을 재생한다. 하나도 맞지 않으면 발음하지 않는다. 대상 패치에서 영역을 재귀적으로 다시 고르지 않는다.

The two nullable region fields may be omitted. Without regions, a keymap hit selects a voice, otherwise the root patch supplies it. With regions, every match supplies a layer, with silence if none match. A target supplies its sample voice directly.

`First`는 같은 트랙·악기에 다른 눌린 키가 없을 때, `Legato`는 이전 키가 눌려 있을 때 선택한다. 후자의 `interval`은 새 키 번호에서 이전 번호를 뺀 값이다. `Release`는 키를 누를 때 골라 놓기 시점에 한 번 재생한다. `sequence`는 트랙·악기·입력 키·주법별로 순환한다. `dynamic`은 강약 컨트롤의 하한·최대 음량 지점·상한이다.

First matches the first held note and Legato an overlapping note on the same track and instrument. Legato can require a signed pitch interval. Release layers are selected on note-on and fired once at release, subject to the sustain pedal. Round robin advances per track, instrument, input key and technique. The dynamics controller weights a layer using its low, peak and high values.

<a id="song"></a>

### 내장 신디사이저 / Built-in synthesizer

AMI와 AMM 모두 패치의 선택 필드 `synth`를 읽는다. 생략하면 기존 샘플 재생 경로를 사용한다. `clip`과 함께 지정하지 않는다. 내장 또는 연결된 PCM의 길이는 최소 8프레임이고 4의 배수다. 편집기는 기준음 MIDI 69와 전체 길이의 반복을 지정한다.

```json
{"engine":"Fm","start":0.85,"end":0.2,"seconds":0.6,"curve":"EaseOut","detune":7,"width":0.42,"ratio":2,"index":3}
```

- `engine`은 `Analog`, `Fm`, `Wavetable` 중 하나다. 매 음표의 발음 시각부터 `seconds`(0.001~30초) 동안 `curve`로 `start`에서 `end`까지 이동한다. 음색은 0~1로 제한한다. 이후 종료 값을 유지한다.
- `detune`(−50~50센트)과 `width`(0.05~0.95)는 두 번째 발진기의 음정 차이와 펄스 폭이다. `ratio`(0.125~16)와 `index`(0~12)는 FM 주파수 비율과 최대 변조 지수다. 모드 전환을 위해 사용하지 않는 값도 기록한다.
- 웨이브테이블은 전체 PCM의 첫 채널을 같은 길이의 네 주기로 나눈다. 음색에 3을 곱한 위치에서 이웃한 두 파형과 각 주기 내 표본을 선형 보간한다.

## 4. AMM 곡 / Song manifest

`song.json`의 필수 필드는 `version`, `title`(문자열), `bpm`(10–999), `samples`, `patches`, `tracks`, `controls`와 `details`다. 악기와 트랙은 각각 하나 이상이어야 하며 무음 트랙과 빈 제어 목록은 허용한다. `details`는 가져오기 부가정보를 담는 임의의 JSON 값으로, 없으면 작성기는 `null`을 쓴다. 선택 필드 `mute_all_channels`의 기본값은 false다.

The required song members are listed above. Supply at least one instrument and one track. Silent tracks and an empty controls array are valid. Supply JSON null for unused import metadata. Optional `mute_all_channels` silences all tracks independently of their faders and defaults to false.

**트랙과 노트 / Tracks and notes**

- 트랙에는 `name`, `patch`, `notes`, `mute`가 필수다. 선택 필드 `volume`은 0–200 정수(기본 100, 200은 2배 증폭), `solo`와 `use_channel_patch`는 기본 false다. 음소거한 트랙은 솔로 상태여도 들리지 않는다. 솔로가 하나라도 있으면 다른 트랙은 들리지 않는다. **English:** Each track requires a name, default patch index, note array and mute flag. Optional volume ranges from 0 to 200 and defaults to 100. Solo and channel-patch override default to false. Mute takes precedence over solo.
- `position`을 주면 `[오른쪽, 앞, 위]` 순서의 좌표 세 개를 각각 −1에서 1 사이로 쓴다. 생략하거나 `null`이면 청자 위치 `[0,0,0]`이다. 재생 장치의 스피커 구성은 파일 밖에서 선택한다. **English:** Optional position is [right, forward, up] in normalized listener coordinates. Missing or null means the listener origin. The output layout is selected at playback.
- 노트에는 `at`(시작 ≥ 0), `len`(길이 > 0), `key`(0–127 정수), `strength`(0–1 실수)가 필수다. 시간 단위는 4분음표 한 박이며 소수 위치와 화음을 허용한다. `patch`를 생략하거나 `null`로 쓰면 트랙 악기를 사용한다. `use_channel_patch=true`면 모든 노트가 트랙 악기를 사용한다. **English:** Notes require start and length in quarter-note beats, MIDI pitch and normalized strength. Fractional beats and overlapping notes are valid. An optional note patch overrides the track patch unless the track forces its own patch.

같은 박에 시작하는 음표는 트랙 배열 순서, 같은 트랙 안에서는 음표 배열 순서로 발음한다. 해당 박까지 종료할 음표의 키 해제를 먼저 처리한다. 이 순서는 같은 건반을 다시 누르거나 배타 그룹 악기를 연주할 때 결과에 영향을 준다.

**English.** Release notes due through the onset beat before starting the next note. Resolve simultaneous onsets in track order, then in their original order within each track.

**음표별 음높이 곡선 / Per-note pitch curves**

음표의 선택 필드 `pitch_curve`는 한 번 시작한 샘플의 음높이를 바꾸는 도착점 배열이다. 곡선이 없으면 필드를 생략한다. 아래 예시는 C4를 4박 유지하고, 6박까지 E4로 이동한다.

```json
{
  "at": 0, "len": 32, "key": 60, "strength": 1,
  "pitch_curve": [
    {"beat": 4, "semitones": 0, "easing": "Linear"},
    {"beat": 6, "semitones": 4, "easing": "Ease"}
  ]
}
```

- 배열에는 지점이 하나 이상 있어야 한다. `beat`는 음표 시작 이후의 유한한 양수 박이며 엄격히 증가한다. `semitones`는 시작음 대비 −127…+127의 정수다. 암묵적인 시작점은 0박, 0반음이다. 음표를 옮기거나 이조해도 상대 위치와 음정은 유지된다.
- 각 도착점의 `easing`을 앞 지점부터 적용한다. 값은 `Linear`, `Ease`, `EaseIn`, `EaseOut`, `EaseInOut`, `Spring`, `Elastic`, `Bounce`, `Back`, `Jump` 중 하나다. `Jump`는 도착 박에서 즉시 바뀐다. 중간 변위는 ±127반음으로 제한한다.
- 발음 당시 선택된 샘플과 엔벌로프를 유지하고, 기존 변조에 반음 변위를 더한다. 읽기 속도 배율은 2의 (반음 변위 / 12)승이다. 마지막 값은 소리가 끝날 때까지 유지된다. 원샷을 위해 `len` 뒤의 지점도 허용하지만 이미 끝난 소리는 다시 시작하지 않는다.

**English.** Omit `pitch_curve` for ordinary notes. Otherwise provide a nonempty array of strictly increasing finite positive quarter-note offsets from note onset, with signed integer semitones relative to the original key (−127…127). Each destination selects the easing from the previous point, starting at (0, 0). Jump changes only on arrival. Pitch is added to other modulation and changes sample reading speed without reselecting a region or restarting the envelope. The last pitch holds while the voice sounds. Points after key release can affect a continuing one-shot but cannot revive an ended voice.

**앙상블 / Ensemble**

AMI와 AMM의 악기(`patches[]`) 및 AMM 채널(`tracks[]`)에서 선택 필드 `ensemble`에 같은 구조를 쓴다. 채널 설정이 있으면 악기 설정 전체를 대체한다. 둘 다 없으면 독주다. 명시적으로 `{"players": 1}`을 지정해 악기의 합주를 해제할 수 있다. 빈 객체는 아래의 4인 기본값을 사용한다.

```json
{
  "players": 4, "detune_cents": 5, "delay_ms": 12, "level_percent": 8,
  "vibrato_cents": 2, "spread": 0.6, "sum": "Natural",
  "alternate": true, "stable": true
}
```

- 인원은 정수 1–16, 음정 편차는 0–50센트, 시작 지연은 0–80ms, 음량 편차는 0–50%, 비브라토 깊이는 0–30센트, 공간 분산은 0–1이다. `alternate`는 순환 샘플을 나눠 쓰고 `stable`은 같은 채널과 자리의 연주자 특성을 음표 간에 유지한다.
- `Raw`는 단순 합산이다. `Natural`은 한 음표의 연주자별 출력 에너지 합을 합주 출력 에너지로 나눈 값의 제곱근을 최대 1까지 적용한다. 에너지는 공간 배치 후 80ms 시정수로 평활하며 무음이나 위상 상쇄를 증폭하지 않는다. `Matched`는 여기에 유효 인원수의 제곱근을 추가로 나눠 독주 음량에 가깝게 한다.
- `Ensemble` 명령의 `tracks`는 하나 이상의 대상 채널이다. 처음에는 0박의 채널 또는 악기 설정에서, 이후에는 직전 명령에서 도착점까지 위의 열 가지 방식으로 보간한다. 같은 박에서는 마지막 명령이 우선한다. 연주 도중 인원은 개별 연주자의 음량으로 연속 전환한다. 발음 지연과 샘플 선택, 연주자 특성은 음표 시작 때 정한다.

**English.** The optional `ensemble` object on a track replaces the entire patch setting. Omit both for solo playback. Set `players` to 1 to override an ensemble with a solo. Missing object members use the defaults above. Ranges in field order are 1–16 players (integer), 0–50 cents, 0–80 ms, 0–50 percent, 0–30 cents and 0–1 spread. The two flags distribute round-robin samples and keep player traits across notes. Raw sums directly. Natural attenuates a note only when combined power exceeds the sum of individual powers, using the square root of their inverse ratio with 80 ms smoothing. Matched additionally divides by the square root of the effective player count. An Ensemble action interpolates from the previous target or beat-zero defaults on each addressed track. The last target at a beat wins. Players fade in and out on sustained notes. Delay, sample choice and player traits are fixed at onset.

**곡 제어 / Song controls**

각 항목은 `{"beat": 0, "action": …}` 꼴이다. `beat`는 0 이상이며, 같은 박의 명령은 배열 순서로 처리하므로 순서를 보존한다. 화면의 **00 곡 제어**는 이 목록을 보여준다. 명령이 가리키는 트랙 번호 0은 첫 번째 악기 트랙이다.

Controls execute at nonnegative beat positions in stable order. The UI's control lane has no index in the track array. Track index zero addresses the first instrument track. An action has exactly one of these forms:

```json
[
  {"beat": 0, "action": {"Tempo": 120}},
  {"beat": 2, "action": {"Mix": {"tracks": [0, 1], "parameter": "Volume", "percent": 75}}},
  {"beat": 6, "action": {"Equalizer": {"tracks": [0, 1], "eq": {"enabled": true, "db": [-2, 1, 0]}}}},
  {"beat": 7, "action": {"Compressor": {
    "tracks": [0, 1], "easing": "EaseInOut",
    "compressor": {"enabled": true, "threshold_db": -18, "ratio": 3, "attack_ms": 10, "release_ms": 120, "makeup_db": 2}
  }}},
  {"beat": 8, "action": {"Delay": {
    "tracks": [0, 1], "easing": "Linear",
    "delay": {"enabled": true, "delay_ms": 180, "feedback": 0.3, "wet": 0.2}
  }}},
  {"beat": 8, "action": {"Ensemble": {
    "tracks": [0, 1], "settings": {"players": 4, "sum": "Natural"}, "easing": "Ease"
  }}},
  {"beat": 8, "action": {"Jump": {"target": 4, "times": 2}}},
  {"beat": 12, "action": {"Position": {
    "tracks": [0], "position": {"azimuth": 90, "distance": 0.8, "height": 0.25}, "easing": "EaseInOut"
  }}}
]
```

`Tempo`는 새 BPM(10–999), `Jump`는 목표 박(0 이상)과 이 명령이 분기할 최대 횟수(정수 0–65535)다. 예시의 분기는 8박에서 4박으로 두 번 돌아간 뒤 통과한다. `Mix.tracks`는 단일 대상일 때도 비어 있지 않은 인덱스 배열이다. 위 믹스 예시는 악기 트랙이 둘 이상인 곡에서 사용한다.

Tempo sets BPM. Jump takes its branch at most the specified number of times per playback, including zero. Mix targets a nonempty array of valid track indices even for a single destination. The example Mix requires two tracks.

`Position`은 `tracks`의 각 채널이 이 박에 도착할 위치를 설정한다. `position.azimuth`는 −180…180°이며 정면이 0°, 오른쪽이 +90°다. `distance`는 수평 거리 0…√2이고 `height`는 −1…1이다. 곡 시작의 기본 채널 위치 또는 앞선 위치 명령부터 보간하고, 방위각은 가장 짧은 방향으로 돈다. 같은 박에 한 채널을 여러 번 지정하면 실행 순서상 마지막 값이 남는다. 마지막 위치는 다음 명령까지 유지하며, 탐색과 반복은 도착한 악보 위치에서 좌표를 다시 계산한다.

**English.** `Position` specifies the destination at this beat for each index in `tracks`. Azimuth is −180 to 180 degrees with zero in front and +90 to the right. Horizontal distance is 0 to √2 and height is −1 to 1. Each segment starts at the preceding position or the channel's initial placement. Angular interpolation takes the shortest arc. The last action for a channel wins at a shared beat. Playback holds the final pose and evaluates the score location on seek or repeat.

`easing`은 `Linear`, `Ease`, `EaseIn`, `EaseOut`, `EaseInOut`, `Spring`, `Elastic`, `Bounce`, `Back`, `Jump` 중 하나다. `Jump`는 해당 박까지 직전 위치를 유지하고 그 박에 즉시 이동한다. 튕김이 있는 곡선의 최종 XYZ 값은 공간 범위인 −1…1 안으로 제한한다. **English.** `Jump` holds the preceding pose until the key beat. Overshooting curves are constrained to the room's XYZ bounds. Position automation requires a runtime that recognizes this action.

| 매개변수 / Parameter | 초기값 / Initial | 의미 (한국어)               | Meaning of percent                             |
| -------------------- | ---------------- | --------------------------- | ---------------------------------------------- |
| Volume               | 100              | 채널 자동화 볼륨            | Channel automation, multiplied by manual fader |
| NoteVolume           | patch level¹     | 악기 기본 음 볼륨 덮어쓰기  | Override the instrument's note-level register  |
| Pan                  | 50               | 좌우 위치 (50은 중앙)       | Left (0) through centre (50) to right (100)    |
| Dynamics             | 80               | 강약 레이어 제어            | Layer dynamics control                         |
| Expression           | 100              | 표현 음량                   | Expression gain                                |
| Pedal                | 0                | 서스테인 (50 이상에서 작동) | Sustain on at 50 or above                      |
| Technique            | 0                | 주법 인덱스 (반올림)        | Rounded technique index                        |
| Pressure             | 0                | 채널 애프터터치             | MIDI channel pressure, normalized to percent   |
| Wheel                | 0                | 휠 비브라토 깊이            | Modulation wheel, fraction of maximum depth    |
| Brightness           | 50               | 필터 차단 주파수            | Bipolar cutoff offset around 50 percent        |
| Bend                 | 50               | 음높이 ±2반음               | Pitch bend, centre 50, ends −200/+200 cents    |

채널 볼륨 명령은 0–200%, 나머지 매개변수는 0–100%다. **English:** Volume accepts 0–200%, all other Mix parameters accept 0–100%.

연주 중 값의 변화는 활성 트랙 번호와 해당 시점의 4분음표 박을 가진 `Mix` 이벤트로 기록한다. 기본값은 다음 명령까지 유지하며, 같은 박은 배열 순서로 적용한다. 예를 들어 2박 길이의 음에서 `{"beat":1.25,"action":{"Mix":{"tracks":[0],"parameter":"Wheel","percent":72.5}}}`는 이미 눌린 음의 도중에 비브라토를 더한다. 뮤지션의 겹쳐 녹음은 기존 음표를 유지하고, 같은 채널에서 같은 음높이와 시작 박이 겹친 음표를 갱신한다. 같은 박·매개변수의 자동화는 다시 기록한 채널만 갱신한다. 탐색과 점프는 도착 지점 이전의 제어값을 복원한다. 14비트 MIDI 벤드의 0·8192·16383은 각각 0·50·100%다.

**English.** Record normalized controller changes as floating-point percent values at fractional quarter-note beats. By default, values are held until replaced. Overdubbing updates matching attacks and replaces automation only for re-recorded channels at the same beat and parameter. Seeking and jumps restore preceding control values.

시작 명령을 포함해 같은 박에 여러 템포가 적용되면 마지막으로 실행한 값이 이후 구간에 유효하다. 예를 들어 120 BPM에서 시작해 4박에 60 BPM이 되면 8박의 악보 시각은 6초다. 뒤로 점프해 8박을 다시 지날 때 가사도 같은 6초 위치를 읽는다. 유효한 점프가 실행되면 그 자리의 뒤쪽 명령보다 목적지 처리를 먼저 시작한다.

**English.** The last tempo executed at a beat controls the next interval. Score time integrates these tempo segments. Repeated visits to a beat use the same lyric time even as listening time advances. A taken jump immediately transfers control to its target.

¹ 음 볼륨 명령이 없으면 패치의 `default_level`을 사용한다. 주법 번호는 백분율로 재조정하지 않고 정수로 반올림한다. **English:** Before a NoteVolume override the patch supplies its default level. Technique uses the rounded numeric value directly.

#### 연속 제어 곡선 / Continuous mix controls

`Mix.easing`은 공간 위치의 열 가지 보간 방식과 같은 이름을 쓴다. 생략 시 `Jump`다. 예를 들어 `{"beat":8,"action":{"Mix":{"tracks":[0],"parameter":"Volume","percent":0,"easing":"EaseIn"}}}`은 직전 볼륨 명령부터 8박까지 감쇠한다. 같은 트랙·매개변수의 직전 명령이 없으면 0박의 초기값에서 출발한다. 음 볼륨의 첫 보간은 100%에서 출발한다. 반동으로 범위를 넘으면 허용 범위로 제한한다. `Pedal`, `Technique`, MIDI CC 64–69와 96–101은 `Jump`만 허용한다.

**English.** Optional `Mix.easing` uses the spatial curves and defaults to `Jump`. Interpolate in beats from the preceding key on that track and parameter, or from its initial value at beat zero (100% for the first NoteVolume ramp). Clamp overshoot to the parameter range. Pedal, technique and CC 64–69 and 96–101 require Jump.

### 트랙과 마스터 효과 / Track and master effects

`tracks[i].effects`와 `song_info.master_effects`는 아래 기본값을 공유한다. 필드 생략 시 기본값을 사용한다. `order`에 세 단계를 각각 한 번씩 넣고 켜진 단계만 왼쪽부터 처리한다. 트랙 효과는 채널 음량·공간 배치 뒤에 적용한다. SoundFont 전송 신호는 별도 버스에서 처리하며, 마스터 효과는 이를 합친 뒤 최종 출력 음량과 리미터 앞에서 동작한다.

```json
{
  "order": ["Eq", "Compressor", "Delay"],
  "eq": {"enabled": false, "db": [0, 0, 0]},
  "compressor": false, "threshold_db": -18, "ratio": 3,
  "attack_ms": 10, "release_ms": 120, "makeup_db": 0,
  "delay": false, "delay_ms": 250, "feedback": 0.3, "wet": 0.2
}
```

각 명령은 비어 있지 않은 `tracks` 배열의 트랙에 적용한다. 번호는 0부터 시작한다. `Equalizer.eq`, `Compressor.compressor`, `Delay.delay`는 서로 독립적이며 트랙·효과·박이 모두 같으면 마지막 명령이 우선한다. 각 객체의 `enabled: false`는 해당 효과만 끈다.

`easing`은 공간 위치와 같은 열 가지 방식이며 효과 명령에서는 생략 시 `Jump`로 해당 박에서 즉시 변경한다. 나머지 방식은 트랙마다 직전 동일 효과 명령에서 이번 명령까지 박 위치를 기준으로 각 수치를 보간한다. 첫 명령은 0박의 체인 설정에서 출발한다. 꺼진 상태는 EQ 0 dB, 압축비 1과 보상 0 dB, 딜레이 효과음 비율 0으로 계산한다. 보간 결과는 각 필드 범위로 제한한다. 탐색·점프 시 도착 박의 값을 다시 계산한다.

- `eq.db`는 200 Hz 저역 셸프, 1 kHz 피킹(Q 1), 5 kHz 고역 셸프 순으로 각각 −18…18 dB다. 중심 주파수는 샘플레이트의 45%를 넘지 않는다.
- 컴프레서는 모든 출력 채널에 공통 피크 검출기를 사용한다. 임계값 −60…0 dB, 비율 1…20, 어택 0.1…200 ms, 릴리스 5…2000 ms, 보상 0…18 dB다.
- 딜레이는 1…1000 ms이며 피드백은 0…0.85, 효과음 비율은 0…1이다. 지연 버퍼와 필터 상태는 저장하지 않는다.

**English.** Optional track `effects` and `song_info.master_effects` use the defaults above. Each stage occurs once in `order`. Process enabled stages in sequence after track level and spatial placement. SoundFont sends use a separate bus. Process the combined master before output level and limiting. Each `Equalizer`, `Compressor` or `Delay` action targets a nonempty array of zero-based track indices. The last key at the same beat wins independently per track and stage. The respective `eq`, `compressor` or `delay` object includes `enabled` and the stage parameters shown above.

Effect keys accept the same ten `easing` values as spatial positions. The default, `Jump`, switches at the target beat. Other curves interpolate from the preceding key of that stage on the same track, or from its chain setting at beat zero. For disabled stages, use zero EQ gain, a 1:1 ratio with zero makeup, or zero wet mix. Clamp to the parameter ranges below. Recompute values at a seek or jump destination.

EQ gains are −18 to +18 dB for a 200 Hz low shelf, 1 kHz peak (Q 1) and 5 kHz high shelf. Cap frequencies at 45% of sample rate. Linked peak compression accepts a −60 to 0 dB threshold, ratio 1–20, attack 0.1–200 ms, release 5–2000 ms and makeup 0–18 dB. Delay accepts 1–1000 ms, feedback 0–0.85 and wet fraction 0–1. Filter state and delay buffers are transient.

### 믹서 경로 / Mixer routing

`song_info.console`은 선택 항목이다. 배열은 모두 생략 시 비어 있고, 트랙 배열이 짧으면 나머지는 마스터로 직접 출력한다. 다음 예시에서 첫 트랙은 그룹 0으로 가며 효과를 거친 신호의 20%를 공유 리턴에 추가한다. 컴프레서는 두 번째 트랙의 효과 처리 전 피크를 검출한다.

```json
{
  "tracks": [
    {"group":0, "sidechain":1, "send":0.2, "inserts":[{"Peak":{"hz":1200,"q":1.2,"db":2}}]}
  ],
  "groups":[{"name":"Strings","level":0.8,"inserts":[{"HighPass":60}]}],
  "aux":[{"Room":{"decay":1.8,"wet":1}}],
  "master":[{"Limit":-1}]
}
```

- 트랙마다 기본 체인 → 추가 효과(`inserts`) → 그룹 또는 마스터 순으로 처리한다. `group`과 `sidechain`은 각각 그룹과 다른 트랙의 0 기반 번호다. 생략하거나 null이면 직접 출력과 자체 검출을 사용한다. `send`는 0–1이며 기본 0이다. `aux`가 비면 센드는 꺼진다. 그룹과 리턴 간 재귀 연결은 없다. 그룹 효과 뒤에 `level`(0–2)을 곱하고 합산한다. 마스터 기본 체인 뒤에 `master` 배열을 처리한다.
- 그룹은 최대 64개, 이름은 UTF-8 최대 512바이트다. 추가 효과는 배열마다 최대 32개이며 중복 가능하다. 전체 추가 효과의 지연 예산은 32,000 ms다. Delay는 실제 설정 ms, Room은 180 ms, Chorus와 Flanger는 각각 50 ms로 계산한다.
- `Peak`는 20–20000 Hz, Q 0.1–12, ±24 dB다. `HighPass`와 `LowPass`는 20–20000 Hz다. `Compressor`와 `Delay`의 본문은 대응하는 명령의 설정 객체와 같다. `Room`은 decay 0.1–6초, wet 0–1이다. `Chorus`와 `Flanger`는 0–1, `Width`는 전방 스테레오 폭 0–2, `Saturation`은 1–12, `Gate`와 `Limit`은 −80–0 dB, `Crush`는 정수 2–16비트다. 트랙·그룹·리턴·마스터의 추가 효과에 같은 방식으로 곡선을 지정할 수 있다.

**English.** Optional `song_info.console` contains ordered insert arrays. Missing routes use direct output, self detection and zero send. After track effects and inserts, send a copy to the shared auxiliary chain if enabled, then route to a group or master. Sidechain indices identify other tracks before effects. Apply each group level after its inserts and master inserts after the base chain. Arrays allow repeated effects, up to 32 per chain and 64 groups. Existing automation addresses the base effects. The tracker and pattern grid use ordinary notes. Slices use ordinary regions and share a sample index.

### 트랙 곡선과 리턴 / Insert curves and returns

- 트랙 경로의 `sends`는 B·C·D 전송량 세 개로 각각 0–1, 기본 0이다. A는 `send`다. `console.extra`는 B·C·D 효과 배열 세 개다. 비어 있는 리턴은 끈다. 단, `console.impulse`에 악기 인덱스가 있으면 D에서 해당 샘플의 시작·종료 지점 사이 첫 2초까지를 출력 주파수로 변환해 컨볼루션한 다음 D의 효과를 처리한다. 처음 두 채널까지 쓰고 단일 채널은 공유한다. 블록 길이는 256프레임이며 효과 신호는 한 블록 지연된다. 외부 AMI 연결 저장 시 인덱스는 악기 참조 번호다.
- 트랙 경로와 그룹의 `curves`는 `inserts`와 같은 순서의 배열이다. 마스터는 `console.master_curves`, 리턴은 A–D 순서의 네 배열인 `console.return_curves`를 쓴다. 비어 있거나 생략된 뒤쪽 열은 고정값이다. 열 안의 점은 0 이상인 박 순으로 중복 없이 저장한다. 각 점의 `value`는 같은 슬롯 효과의 전체 설정이며 `curve`는 해당 박까지의 보간이다. 최초 출발값은 0박의 슬롯 설정이다. 자동화된 딜레이는 지연 예산에서 1000 ms를 예약한다.
- 예를 들어 `{"inserts":[{"Width":0}],"curves":[[{"beat":4,"value":{"Width":2},"curve":"EaseIn"}]]}`은 2박에 폭이 0.5다.
- `frozen_to`는 고정 원본 트랙의 경로에 기록하는 결과 트랙 인덱스다. 원본보다 큰 인덱스여야 한다. 원본을 음소거한 동안 그 음표는 발음하지 않는다. 결과는 일반 스테레오 샘플과 음표로 저장한다. 플러그인 경로와 스크립트를 기록하지 않는다.

**English.** Track routes send to A via `send` and B–D via `sends`. Return chains use `aux` and three `extra` arrays. Optional `impulse` references a patch for D, with up to two seconds of audio and a 256-frame wet delay. Track and group inserts use `curves`, master inserts use `master_curves` and returns use four `return_curves` arrays in A–D order. Each `curves` lane corresponds to the insert at that index. Points contain strictly increasing nonnegative beats, a full same-type insert value and an arrival curve. Automated delays reserve 1000 ms. Optional `frozen_to` points to a later rendered track. Skip muted frozen originals. Playback uses ordinary samples and notes.

### 이펙트 노드와 대역별 압축 / Insert routing and dynamics

`song_info.console`의 채널 경로와 그룹은 `graph`, 마스터는 `master_graph`, 네 리턴은 `return_graphs`를 사용한다. 각 그래프는 부호 없는 64비트 정수 배열이다. 생략하거나 빈 배열이면 기존 직렬 처리와 같다. 인서트가 N개(최대 32개)면 명시적 배열 길이는 N+1이다. 마지막 항목은 최종 출력의 입력이다. 0부터 세는 항목 i의 비트 0은 원음, 비트 1~i는 앞의 효과 출력이다. 범위 밖 비트와 0 마스크를 거부한다. 선택된 입력은 합한 뒤 입력 개수로 나눈다. 효과 두 개의 직렬은 `[1,2,4]`, 병렬은 `[1,1,6]`이다.

인서트 `{"Gain":-3.0}`은 −60~24 dB 범위의 증폭이다. `Multiband` 값은 `low`(20~18000 Hz), `high`(low+1~20000 Hz), `bands`(저·중·고 순의 Compressor 객체 세 개)로 구성한다. 두 종류 모두 같은 형식의 자동화 도착점과 기존 열 가지 보간 방식을 지원한다. 마스터링 측정값과 CLAP 연결은 세션에만 남으며 적용한 게인과 고정된 PCM은 곡에 저장한다.

### 오디오 클립과 테이크 / Audio clips and takes

편곡 모드의 오디오 클립은 기존 트랙의 음표와 AMM 또는 AMI 악기의 선택 필드 `clip`으로 표현한다. 이 필드가 없으면 기존 악기다. 추가 재생 목록이나 별도 오디오 파일을 요구하지 않는다. 가져올 때 원샷 악기를 만들고 기준음으로 발음한다. 음표의 `at`은 시작 박이며 원음 구간은 샘플의 `[points[0], points[3])` 프레임이다. 편곡 화면은 현재 템포 맵에서 구간의 초 길이를 박으로 환산한다. 복사 후 구간이나 페이드를 변경하면 악기 설정만 분리하고 PCM은 공유한다.

- `take_group`은 부호 없는 64비트 정수다. 기본 0은 그룹 없음이다. 같은 녹음의 같은 입력에서 나온 테이크들이 동일한 0 이외의 값을 갖는다. 각 테이크는 독립 악기이며 음표의 `patch`가 현재 선택을 지정한다.
- `fade_in`, `fade_out`은 원본 샘플레이트 기준 프레임 수다. 기본 0은 비활성이다. `in_curve`, `out_curve`는 기존 열 가지 보간 열거형이며 기본은 `Linear`다.
- 페이드 안의 프레임 위치를 첫 프레임 0, 마지막 1로 정규화한다. 시작은 보간값, 끝은 1에서 보간값을 뺀 값으로 각각 0~1로 제한하고 두 이득을 곱한다. 크로스페이드는 겹치는 시간을 각 샘플의 프레임 수로 반올림해 두 악기에 같은 곡선을 기록한다. 양쪽 클립 사이에 별도 참조는 없다.

**English.** An optional AMI/AMM patch object `clip` identifies an audio clip. A root-pitch one-shot note places the source frame interval `[points[0], points[3])` at the note start. Nonzero unsigned 64-bit `take_group` values group alternative patches per input. The note selects one patch. The default group is zero. The original-rate frame counts `fade_in` and `fade_out` default to zero. The easing fields `in_curve` and `out_curve` default to `Linear`. Multiply the clamped incoming gain and complementary outgoing gain. A crossfade writes the same curve to both edges with the overlap rounded independently at each source rate.

### 구절 및 악기 매크로 / Phrases and instrument macros

`song_info.phrases`는 편집용 연결 목록이다. 각 원소는 UTF-8 최대 512바이트의 `name`, 양수인 `beats`, 하나 이상의 `slots`를 가진다. 각 위치는 0부터 세는 `track`과 시작 박 `at`이다. 한 트랙에서 구간은 서로 겹치지 않는다. 음표의 시작이 [at, at + beats) 안에 있으면 포함하며 길이는 자르지 않는다. 실제 음표는 각 트랙에 저장하므로 재생할 때 펼치지 않는다.

AMI와 AMM의 악기에는 선택 필드 `macro_fx`가 있다. `drive`, `warmth`, `mix`는 0–1, `width`는 0–2, `depth`는 −1…1이다. `source`는 기존 음색 변조 입력이고 `curve`는 열 가지 보간 중 하나다. 혼합량은 `clamp(mix + depth × curve(input), 0, 1)`이며 입력 1은 끝값에 도달한다. 부모 악기의 설정이 있으면 하위 샘플들에 적용한다.

**English.** Each editor-only phrase has a name, positive beat length and one or more non-overlapping track/start slots. Link note starts in the half-open span and preserve note tails. Play the stored notes once. Optional AMI/AMM `macro_fx` applies stereo width (0–2), drive and warmth (0–1) per voice. Blend by the mix plus depth (−1 to 1) times the mapped source, clamped to 0–1. A parent macro overrides its children.

### 앨범 정보와 시작 곡 제어 / Album metadata and startup commands

내장 악기형 `song.json`과 외부 AMI 연결형 `performance.json` 모두 선택 필드 `song_info`를 사용한다. 곡 이름은 기존 최상위 `title`에 한 번만 저장한다. 아래는 표지가 없는 곡의 예다.

```json
{
  "title": "달빛 소품집",
  "song_info": {
    "composer": "김아미고",
    "description": "현악 합주를 위한 작은 연습곡",
    "lyrics": "[00:02.00]첫 줄\n[00:06.50]다음 줄",
    "initial_controls": [
      { "Tempo": 96 },
      { "Mix": { "tracks": [0, 1], "parameter": "Volume", "percent": 85 } }
    ]
  }
}
```

- `composer`, `description`, `lyrics`는 UTF-8 문자열이다. 가사는 LRC의 절대 재생 시각과 본문을 줄별로 저장한다. 예를 들어 `[00:06.50]`은 6.5초다. 시간 없는 일반 가사, 같은 줄의 복수 시각, 메타데이터 태그도 보존한다. 생략한 텍스트의 기본값은 빈 문자열이다.
- 선택 필드 `cover_png`에는 가장 긴 변이 512픽셀 이하인 PNG의 표준 Base64 문자열을 담는다. 데이터 URI 접두사는 붙이지 않는다. 뮤지션은 PNG와 JPEG를 읽어 종횡비를 보존하며 축소한다. 이미지와 모든 텍스트는 AMM에 포함된다. 현재 프로젝트 검증기는 `cover_png` 문자열을 최대 2 MiB로 제한한다.
- `initial_controls`는 기존 `Action` 객체 배열이고 기본값은 빈 배열이다. 모두 0박에서 배열 순서대로 실행한 뒤 같은 박의 타임라인 명령을 실행한다. `Mix.tracks`의 0은 첫 악기 채널이다. 녹음, 탐색, 반복 점프는 같은 재생 순서를 사용한다.
- 뮤지션의 시작 명령 표에서 한 행은 명령 하나다. 시작 위치는 0박으로 고정되며, 곡의 다른 위치에서 실행할 명령은 타임라인에 둔다.

**English.** Both AMM manifests accept the optional `song_info` object. The existing top-level `title` is authoritative. Composer, description and lyrics default to empty strings. The lyrics string accepts line-timed LRC in minutes and seconds, multiple timestamps per line, metadata tags and untimed text. Optional `cover_png` is plain Base64 of a PNG up to 512 pixels on its longest side. The project validator limits the encoded string to 2 MiB. The ordered `initial_controls` actions run at beat zero before timeline controls at the same beat. The default is an empty list. Missing metadata in older files is accepted.

<a id="input-zones"></a>

<a id="zones"></a>

### 공연 장면 / Live scenes

`song_info.scenes`는 최대 1,024개 장면의 배열이다. 생략하면 빈 배열로 읽는다. 인덱스는 0부터 세고 시간은 박 단위다. [라이브 공연과 게임 음악](live.md)에서 실행한 장면은 원래 편곡이나 음원을 교체하지 않는다.

```json
{
  "name": "Explore",
  "clips": [
    {"track": 0, "start": 16, "beats": 8, "repeat": true, "gain": 0.8, "pan": 0, "threshold": 0.4}
  ],
  "fade": 2,
  "easing": "EaseInOut",
  "equal_power": true,
  "cycles": 2,
  "follow": 0,
  "alternate": null
}
```

- `name`은 공백만으로 구성할 수 없고 UTF-8 기준 최대 512바이트다. 한 장면의 `clips`에서 각 채널은 한 번만 사용한다. 각 칸은 해당 트랙의 [start, start + beats) 구간에서 시작하는 음표와 오디오 클립을 읽는다. `start`는 0~100,000,000, `beats`는 1/64~1,000,000이다.
- `gain` 0~2와 `pan` −1~1은 채널 배치에 더하는 공연용 조절값이다. `threshold` 0~1은 레이어가 제 음량에 도달하는 긴장도다. 0은 항상 참여한다.
- `fade` 0~1,024박에 공통 `easing` 10종을 사용한다. 선택 항목 `equal_power`의 기본값은 false다. `cycles`는 1~65,535다. 가장 긴 칸의 길이에 횟수를 곱한 시간이 지나면 `follow`의 장면으로 이동한다. null이면 수동 전환한다. 선택 항목 `alternate`가 [기준 긴장도, 장면 번호]이면 기준 이상에서 기본 후속 장면을 대신한다. 생략하거나 null일 수 있다.
- 대기 중인 전환, 장치 권한, 페이더 상태는 파일에 저장하지 않는다. 공연을 편곡으로 채택하면 일반 음표와 곡 제어에 기록한다. 장면을 실행하지 않는 환경은 원래 악보를 재생한다.

**English.** The optional `song_info.scenes` array defaults to empty. Each scene references unique tracks by zero-based index and reads note starts from half-open beat ranges. Repeating and one-shot clips share the original samples. At the end of `cycles` times the longest clip, `follow` selects the next scene unless the intensity reaches the threshold in `alternate`. Both transitions and continuous controls use the shared easing curves. Ordinary playback follows the original arrangement. Appending a performance writes regular notes and controls.

### 연주 영역 / Input zones

내장형과 외부 연결형 AMM 모두 선택 항목 `song_info.input_zones`에 연주 배정을 저장한다. 다음은 키보드 2의 Z·X·C·V를 네 번째 채널에 배정한 배열의 예다.

```json
[
  {
    "name": "드럼", "device": { "kind": "Keyboard", "number": 2 },
    "keys": ["Z", "X", "C", "V"], "range": [0, 127],
    "layout": "Drums", "base": 36, "transpose": 0, "strength": 1.0,
    "notes": {}, "targets": [{ "Track": 3 }]
  }
]
```

- 장치 번호는 종류별로 1부터 시작하는 부호 없는 64비트 정수다. 배열의 위치를 번호로 사용하지 않는다. `Keyboard`·`Gamepad`는 비어 있지 않은 키 이름 목록, `Midi`·`Phone`(아미고 인스트루먼트)은 양 끝을 포함한 음역을 사용한다. 음 번호는 0~127이다.
- `Midi` 영역에서 선택 필드 `midi_channel`은 1~16 정수다. 생략하면 모든 MIDI 채널을 받는다. 예를 들어 `"device":{"kind":"Midi","number":1},"midi_channel":10`은 첫 번째 포트의 10번 채널이다. 키·페달·표현 입력 모두에 필터를 적용한다. 배정한 포트에서 일치하는 영역이 없으면 무시한다. 포트별 MIDI Learn 기능과 실제 장치명은 로컬 프로필에만 기록한다.
- `Piano`는 건반 배치나 입력 음높이, `Chromatic`은 기준음부터 순서대로 반음, `Drums`는 악기에서 연주 가능한 음을 사용한다. `notes`는 키 이름 또는 십진수 음 번호 문자열별 출력 음이다. `Custom`은 명시한 음만, `Shortcuts`는 음 없이 로컬 기능만 사용한다. 반음 단위 `transpose` 적용 후 음역을 벗어나면 무시한다. `strength`는 0~1의 입력 세기 배율이다.
- `Phone`의 `Piano`·`Drums` 영역에서 선택 필드 `layout_locked`가 없거나 `false`이면 연결 중인 인스트루먼트의 배치를 따른다. `true`이면 `layout`으로 고정한다. 기기가 배치를 보내지 않으면 저장된 `layout`을 사용한다. 연결 중 선택한 악기 종류와 패드 목록은 AMM에 저장하지 않는다.
- `targets`는 하나 이상이다. `"Selected"`는 현재 선택, `{"Track":0}`은 첫 채널, `{"Patch":0}`은 첫 악기다. 외부 연결형의 악기 번호는 `instruments`를 참조한다. 음표가 없어도 영역에서 참조한 악기는 저장한다. 같은 입력에서 동일 채널·악기·음의 중복은 첫 배정만 적용한다. 장치 고유 식별자와 실행 명령은 AMM에 넣지 않는다.

예를 들어 네 번째 채널에 첫 인스트루먼트를 배정하고 폰에서 악기를 바꿀 때마다 피아노와 드럼 배치를 따라가게 하려면 다음 원소를 쓴다. 뮤지션에서 드럼으로 고정할 때만 `"layout_locked": true`를 추가한다.

```json
{
  "name": "리듬", "device": { "kind": "Phone", "number": 1 },
  "keys": [], "range": [0, 127], "layout": "Drums",
  "base": 36, "transpose": 0, "strength": 1.0, "notes": {},
  "targets": [{ "Track": 3 }]
}
```

**English.** This element follows the first phone's surface on the fourth track. Add `"layout_locked": true` to force the stored drum layout.

**English.** A `Midi` zone may specify `midi_channel` (integer 1–16). Omit it for all channels. The filter applies to notes, pedals and expression. Unmatched messages on a zoned port do not fall back to the selected track. Device-specific MIDI Learn assignments are local settings.

**English.** Optional `song_info.input_zones` maps one-based unsigned 64-bit device slots with possible gaps to one or more targets. Keyboard and gamepad zones list key names. MIDI and Instrument zones use inclusive note ranges. Per-key overrides precede transposition and velocity scaling. Selected follows the active instrument or track. Track and Patch indices start at zero. Linked Patch targets reference `instruments`, including patches used only for live input. Device identities and application commands remain local. Playback needs no input hardware.

For `Phone` zones with `Piano` or `Drums`, the optional boolean `layout_locked` defaults to `false`. These zones follow the connected Instrument surface unless locked. The stored layout applies when no surface is available. The live surface type and pad list are never serialized.

#### MIDI 채널 분할 예 / MIDI channel split

한 포트에서 MIDI 10번 채널의 드럼만 네 번째 트랙에 보낼 때 `song_info.input_zones`에 아래 원소를 넣는다. `device.number`는 논리 포트 번호, `midi_channel`은 그 포트의 신호 채널이다. 두 값 모두 1부터 시작한다. 반면 `Track`은 0부터 시작하므로 이 예제에는 트랙이 네 개 이상 있어야 한다.

```json
{
  "name": "Kit", "device": {"kind": "Midi", "number": 1},
  "keys": [], "range": [36, 51], "midi_channel": 10,
  "layout": "Drums", "base": 36, "transpose": 0,
  "strength": 1.0, "notes": {}, "targets": [{"Track": 3}]
}
```

**English.** This zone accepts notes 36 through 51 on MIDI channel 10 of logical port 1 and routes them to track index 3. Device slots and MIDI channels start at one. Track indices start at zero. The song must contain at least four tracks.

<a id="enhanced-lrc-a2"></a>

### 확장 LRC와 노래방 강조 / Enhanced LRC (A2)

`song_info.lyrics`에 UTF-8 원문을 저장한다. 대괄호는 줄 시작, 꺾쇠는 뒤에 오는 글자나 단어의 시작 시각이다. 시각은 곡 처음부터 센 분·초이고 소수점 아래 1~3자리를 지원한다. 마지막에 둔 빈 표식은 직전 단어가 끝나는 시각이다. [A2 표기 예](https://amll.dev/en/guides/lyric/formats#lrc-a2)

```lrc
[00:12.00]<00:12.50>푸른 <00:13.50>하<00:14.00>늘<00:15.00>
[00:12.00]<00:12.50>Blue <00:13.50>sky<00:15.00>
[00:16.00]
```

두 줄 모두 12초에 표시되고 12.5초에 강조가 시작된다. 아미고는 두 표식 사이에 여러 글자가 있으면 그 시간에 균등하게 배분한다. 한글 조합 문자나 이모지 한 개는 통째로 칠한다. 마지막 단어에 끝 표식이 없으면 다음 줄의 시작이나 곡 끝까지 배분한다. 같은 줄에 여러 시작 시각을 적으면 첫 시작과 단어 간의 간격이 반복에도 적용된다. `[offset:100]`은 줄과 단어를 모두 100ms 앞당긴다. 일반 LRC는 줄 단위로 표시하고, 시각만 있는 빈 줄에서 가사를 지운다.

**English.** Store the original UTF-8 lyrics in `song_info.lyrics`. Square brackets start a cue. Angle brackets give the absolute start of the following text. A trailing tag ends the last word. Amigo highlights Unicode grapheme clusters in sequence between explicit timestamps. Without a closing tag the last group uses the next cue or the score end. Simultaneous rows have independent timing. Repeated line timestamps reuse word offsets, and a global LRC offset applies to both lines and words. A timed empty line clears the display. Plain text and line-timed LRC remain readable.

뮤지션에서 시간 열의 `8.5`나 본문의 `<8.5>`는 곡 처음부터 센 박 위치다. 편집기가 위의 템포 표를 적용해 `[mm:ss.mmm]` 또는 `<mm:ss.mmm>`로 저장한다. 같은 대괄호 시각의 한국어·영어 줄은 입력 순서로 함께 표시한다. 시각만 있는 줄을 구절 사이에 두면 그 구간 동안 가사와 다음 줄 미리보기가 비워진다.

**English.** Beat notation is editor input. Files contain LRC timestamps in score time. Use consecutive rows at the same timestamp for synchronized translations and a timestamp-only cue for silence between captions.

<a id="bank"></a>

## 5. AMI 악기 모음 / Bank manifest

`instruments.json`의 필수 필드는 `version`, `roots`, `patches`, `samples`다. `roots`는 사용자가 고를 수 있는 악기들의 패치 인덱스로, 하나 이상이며 중복이 없다. 내보낼 때 선택한 루트에서 `keymap`과 `regions[].target`을 따라 필요한 패치와 PCM을 모두 담고 인덱스를 새로 매긴다. 여러 악기가 공유하는 샘플은 한 번만 담는다. 가져올 때는 대상 프로젝트의 인덱스에 맞춰 모든 참조를 바꾼다.

A bank requires version, roots, patches and samples. Roots is an ordered, nonempty list of distinct patch indices offered to the user. An exporter follows mapped and regional targets transitively, assigns local indices and includes shared samples once. An importer must remap these references when appending to an existing project. Roots determine which patches are exposed.

### 슬롯과 샘플의 예 / Index example

예를 들어 `roots: [2, 0]`이면 선택 창의 첫 항목은 `patches[2]`이다. 그 악기의 영역이 `patches[1]`을 사용한다면 첫 항목만 가져오더라도 두 패치를 복사하고 영역의 참조를 새 번호로 다시 쓴다. 두 패치가 같은 `samples[0]`을 사용하면 음원은 한 번만 복사한다. 연결형 곡은 연결된 모음의 패치 순서가 바뀌어도 악기의 내용 해시로 대상을 찾는다.

**English.** With `roots: [2, 0]`, the first visible choice is patch 2. If its region uses patch 1, importing only that choice still requires both patches and rewritten indices. Copy a shared sample once. Linked songs resolve instruments by content hash, independently of the bank's ordering.

<a id="fixtures"></a>

## 6. 직접 만들 수 있는 예제 / Complete minimal examples

두 예제 모두 v1이며 같은 `samples/0.pcm`을 사용한다. 16진수 **`00 00 00 40 00 00 00 C0`** 값은 모노 네 프레임 `[0, 0.5, 0, -0.5]`을 나타낸다. 아래 객체 하나를 해당 이름의 매니페스트로 저장하고 PCM과 함께 ZIP 방식 93으로 압축한다. 이 예제는 작성 기본값인 FLAC 대신 판독기가 지원하는 원시 PCM 경로를 시험한다. 네 프레임은 구현 확인용이며, 들으며 비교하려면 맨 아래의 연주 예제를 사용한다.

For either fixture, pack the four-frame PCM payload above and the corresponding UTF-8 manifest using method 93. These fixtures deliberately use the valid raw PCM path. The default writer chooses FLAC for these exact I16 values. The linked song and cello bank provide audible examples.

**song.json → minimal.amm**

<!-- song.json -->
```json
{
  "version": 1, "title": "Pulse", "bpm": 120,
  "samples": [{"rate": 8000, "channels": 1, "format": "I16", "codec": "zstd", "frames": 4}],
  "patches": [{"name": "Pulse", "family": "Keys", "sample": 0, "root": 60,
               "mode": "OneShot", "points": [0, 0, 4, 4], "gain": 1, "attack": 0, "release": 0}],
  "tracks": [{"name": "Melody", "patch": 0, "mute": false,
              "notes": [{"at": 0, "len": 1, "key": 60, "strength": 0.8}]}],
  "controls": [], "details": null
}
```

**instruments.json → minimal.ami**

<!-- instruments.json -->
```json
{
  "version": 1, "roots": [0],
  "samples": [{"rate": 8000, "channels": 1, "format": "I16", "codec": "zstd", "frames": 4}],
  "patches": [{"name": "Pulse", "family": "Keys", "sample": 0, "root": 60,
               "mode": "OneShot", "points": [0, 0, 4, 4], "gain": 1, "attack": 0, "release": 0}]
}
```

**재생 검증용 예제 / Playback fixtures**

- [새벽의 분기선](../samples/modules/switchyard-at-dawn.amm)과 [시차 엽서](../samples/modules/parallax-postcard.amm)는 채널별 음표와 FLAC 악기를 한 파일에 담는다. [징글벨](../samples/modules/jingle-bells-banjo-steel.amm)의 `song_info.lyrics`에는 한 시각에 영어와 한국어 두 줄이, [사탕요정의 춤](../samples/modules/sugar-plum-fairy.amm)에는 구절별 해설이 들어 있다.
- First Light의 내장형과 연결형, Cello Study 악기 모음은 모두 공개 규격 1을 사용한다. 연결형은 같은 폴더의 악기 모음과 함께 연다. [내장형 AMM](../examples/first-light.amm) · [AMI](../examples/cello-study.ami) · [연결형 AMM](../examples/linked/first-light.amm) · [동반 AMI](../examples/linked/first-light.ami)

**English.** Switchyard at Dawn and Parallax Postcard are self-contained v1 songs with FLAC instruments. Jingle Bells pairs English and Korean lyrics at the same timestamps. Dance of the Sugar Plum Fairy uses the same field for timed commentary. First Light (both variants) and Cello Study use public version 1. Keep the linked song and its bank together.
