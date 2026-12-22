# AMR 악보 편집 이력 규격 1 / AMR score history format 1

`연습곡.amm`은 현재 연주할 곡이고, 같은 폴더의 `연습곡.amr`은 뮤지션에서 선택해 저장한 편집 이력이다. 악보를 되돌린 뒤 새로 편집하면 한 부모에서 여러 자식으로 분기한다. 저장된 현재 시점은 가장 최근에 만든 노드와 다를 수 있다. 악기 패치와 PCM은 AMM 또는 연결된 AMI에서 공급한다. [전체 규격](file-formats.md) · [AMM·AMI 규격](amm-ami-format.md)

**English.** AMR is an optional companion for the Musician editor. It stores branching score edits and a selected node. Playback uses the AMM and any banks it references. The fourth byte is binary 0x01. The first three bytes are ASCII AMR.

장면과 클립 구성이 달라지면 `Scenes` 변경으로 장면 배열을 기록한다. 라이브 모드에서 **편곡에 추가** 를 선택하면 추가한 음표와 제어가 한 편집 시점에 들어간다. 실행 대기열과 채택하지 않은 공연은 저장하지 않는다.

**English.** `Scenes` records a replacement scene list. Appending a performance stores its notes and controls in one edit. Queued launches and uncommitted takes are transient.

믹서의 경로·그룹·추가 효과 변경은 `Console` 델타로 기록한다. 기본 효과 곡선은 곡 제어 목록에 포함하고 트랙 추가 효과의 도착점과 고정 트랙 참조는 `Console`에 포함한다. 구절 연결 변경은 `Phrases`로, 연결된 음표 변경은 기존 트랙 편집으로 보관한다. 자동 복구본은 AMR과 독립된 음원 내장 AMM이다. 파형 변경 전 PCM은 현재 세션에서 실행 취소할 수 있으며 AMR에는 넣지 않는다.

**English.** A `Console` change stores mixer routing, groups and inserts. Insert curves and frozen track references belong to `Console`. Base curves use the control list. `Phrases` stores editor links. Recovery snapshots are separate self-contained AMM files. Earlier PCM buffers remain available for in-session undo only.

리눅스에서는 `application/x-amigo-musician-revision`으로 등록하며, 파일 헤더로 같은 확장자를 쓰는 AMR 음원(`audio/AMR`)과 구분한다.

**English.** On Linux, the `application/x-amigo-musician-revision` MIME type uses the file signature to distinguish revision histories from AMR audio (`audio/AMR`).

## 1. 공개 규격 1 헤더와 커밋 / Header and commits

파일은 60바이트 헤더로 시작한다. 오프셋은 파일 처음부터 센 바이트 수이며, 헤더의 모든 정수는 리틀엔디언이다. 이후의 데이터 블록과 색인은 각각 독립된 Zstandard 프레임이다. 현재 작성기는 압축 레벨 3과 프레임 체크섬을 사용한다.

| 바이트 / Bytes | 길이 / Size | 내용 / Contents                    |
| -------------- | ----------- | ---------------------------------- |
| 0–3            | 4           | 매직 / Magic `41 4D 52 01`         |
| 4–31           | 28          | 커밋 슬롯 0 / Commit slot 0        |
| 32–59          | 28          | 커밋 슬롯 1 / Commit slot 1        |
| 60 이후        | 가변        | 압축 블록과 색인 / Frames, indices |

각 슬롯은 순서대로 `generation: u64`, `offset: u64`, `len: u64`, `crc32: u32`이다. CRC-32/IEEE는 앞의 24바이트에 대해 계산한다. `offset`과 `len`은 압축된 **색인**의 위치와 길이다. 첫 세대는 1이고 작성기는 `generation % 2` 슬롯에 기록한다. 사용하지 않은 슬롯은 0으로 채운다.

1. **읽기.** CRC가 맞고 `generation > 0`, `offset >= 60`, `len > 0`, `offset + len <= 파일 길이`인 슬롯을 큰 세대 번호부터 검사한다. 덧셈에서 오버플로가 나면 후보에서 제외한다.
2. **색인 선택.** 지정 범위를 zstd로 풀어 UTF-8 JSON 색인을 읽는다. 각 블록에 대해 `offset >= 60`, `compressed > 0`, `raw > 0`, `offset + compressed <= 색인 시작 위치`를 확인한다. 덧셈 오버플로도 실패로 처리한다. 압축 해제, JSON 판독 또는 이 범위 검사가 실패하면 이전 후보를 시도한다. 이후 발견된 잘못된 노드나 손상된 데이터 블록은 복원 오류로 처리한다.
3. **저장.** 기존 블록을 재사용하거나 새 프레임을 덧붙이고, 새 색인까지 디스크에 동기화한 뒤 해당 슬롯과 CRC를 쓰고 다시 동기화한다. 이 순서 덕분에 쓰기가 중단돼도 먼저 확정된 색인을 열 수 있다. 같은 루트 체크포인트를 가진 이력은 증분 저장할 수 있다. 뮤지션은 오래된 색인이 많이 누적되거나 루트가 달라지면 새 파일에 다시 묶는다.

**English.** Read the four magic bytes and two 28-byte little-endian slots. The reference writer emits checksummed Zstandard frames at level 3. Each slot holds three u64 values (generation, absolute index offset, compressed index length) and the IEEE CRC-32 of those 24 bytes. Try valid slots in descending generation order. Select the first decodable index whose extents lie between byte 60 and the index start. A writer flushes immutable frames and the index before publishing and syncing the alternating slot. Later node and payload validation can still fail.

### 복구 판정 예 / Recovery example

검사는 세 단계로 나뉜다. 먼저 헤더의 규격 바이트를 검사하고, 다음으로 두 슬롯에서 사용할 수 있는 색인을 고른다. 마지막으로 선택한 노드의 악보를 현재 AMM과 비교한다. 슬롯의 세대가 더 높아도 사용자가 실행 취소한 과거 노드가 선택되어 있을 수 있다.

**English.** Validate the format byte, choose a recoverable index and then compare its selected score to the AMM. A later save can point to an earlier node after undo.

파일 크기가 1,000바이트이고 두 슬롯의 CRC가 모두 맞다고 가정한다. 세대 9의 색인이 오프셋 900에서 160바이트를 요구하면 끝이 1,060이므로 건너뛴다. 세대 8의 색인이 오프셋 740에서 100바이트라면 그 범위를 풀고 블록 경계를 검사한다. 유효하면 세대 8의 `current`로 복원한다. 두 슬롯이 모두 무효이면 이력을 적용하지 않고 원래 AMM을 유지한다.

**English.** In a 1,000-byte file, reject generation 9 at [900, 1060) even with a valid slot CRC. Try generation 8 at [740, 840), validate its index and extents, then use its selected node. Keep the song intact when neither slot is usable.

## 2. 색인과 이력 노드 / Index and nodes

색인은 `{"extents":[…],"nodes":[…],"current":0}` 형태다. 블록 ID와 노드 ID는 각각 배열의 0 기반 인덱스다. `current`는 저장할 때 선택한 노드다.

- **블록 위치** `extents[i]`에는 `offset`, `compressed`, `raw`, `digest`가 들어간다. 앞 세 정수는 파일상의 시작 위치, 압축 바이트 수, 복원 바이트 수다. 두 길이는 양수다. `digest`는 복원 바이트의 SHA-256을 **0–255 정수 32개로 쓴 JSON 배열**이다. 읽을 때 복원 길이와 해시를 모두 확인한다. 여러 블록 ID가 같은 파일 범위를 가리킬 수 있다.
- **분기** `nodes[i]`의 `parent`는 루트에서 `null`, 나머지에서 `i`보다 작은 부모 ID다. `preferred_child`는 다시 실행할 직계 자식 ID 또는 `null`이다. `lane`은 그래프에 그릴 0 기반 열 번호, `at`은 Unix epoch 기준 밀리초, `label`은 작업 이름이다. `ai`는 승인된 AI 시안이면 `true`인 불리언이며 생략 시 `false`다. 시안마다 별도 열을 쓰며 검토 중인 시안과 임시 WAV는 저장하지 않는다.
- **악보 위치** `checkpoint`는 해당 노드의 전체 악보 블록 ID 또는 `null`이다. `delta`는 변경분 위치 `{"block":i,"start":s,"len":n}` 또는 `null`이다. `start`는 **블록을 푼 뒤**의 바이트 오프셋이고, 양수인 `len`은 해당 JSON 한 건의 바이트 길이다. 한 블록에 여러 JSON이 구분자 없이 이어질 수 있으므로 지정된 범위만 파싱한다.
- **악기 슬롯** `slots`는 해당 시점의 패치 이름 배열이다. 생략하거나 `null`이면 부모의 목록을 상속한다. 루트 노드 0에는 `checkpoint`와 `slots`가 있어야 하고 `parent`와 `delta`는 `null`이다. 소리만 바뀌고 악보와 슬롯 목록이 같은 노드는 파일로 내보낼 때 접힌다.

**English.** The index contains `extents`, `nodes` and `current`. An extent points to a compressed frame by absolute offset and stores both lengths and a 32-element SHA-256 byte array over the raw payload. A delta span addresses bytes inside a decompressed frame. Nodes record a parent, preferred redo child, display lane, Unix millisecond timestamp, label, optional checkpoint and delta, and an inherited patch-name catalogue. An optional boolean `ai` (default false) marks an approved AI branch node. Pending previews and temporary audio are excluded. The root supplies a full checkpoint and catalogue.

## 3. 악보와 변경분 / Checkpoints and edits

체크포인트는 UTF-8 JSON 객체다. `title`, `bpm`, `controls`, `tracks`는 AMM과 같은 의미다. `info`는 AMM의 `song_info`, `end`는 `tracker_end`(박 또는 `null`), `muted`는 `mute_all_channels`에 대응한다. 일반 재생에 쓰는 악기 슬롯을 참조하며 음원 바이트는 체크포인트에 들어가지 않는다.

변경분 객체에는 `forward`와 `undo` 배열이 있다. 각각 부모에서 자식, 자식에서 부모로 갈 때 **기록된 배열 순서대로** 적용한다. 예를 들어 채널 0의 첫 음 길이를 반 박에서 한 박으로 바꾸면 다음 한 건으로 표현할 수 있다.

```json
{
  "forward": [{"Note": {"channel": 0, "index": 0, "fields": [{"Length": 1.0}]}}],
  "undo":    [{"Note": {"channel": 0, "index": 0, "fields": [{"Length": 0.5}]}}]
}
```

- `Title`, `Composer`, `Description`, `Lyrics`, `Cover`, `Tempo`, `End`, `Mute`는 각 필드를 새 값으로 교체한다.
- `InitialControls`와 `Controls`는 `{index, remove, insert}`로 목록 일부를 바꾼다. 전자는 시작 명령 배열, 후자는 박 위치가 있는 제어 이벤트 배열에 적용한다.
- `{"Channel":[i,track]}`은 기존 채널의 설정을 바꾸거나 현재 채널 수와 같은 인덱스에 채널을 추가한다. 이때 `track.notes`는 빈 배열로 기록하고, 기존 채널의 음표는 유지한다. `{"Truncate":n}`은 앞의 n개 채널을 남긴다.
- `Splice`는 `{channel, index, remove, insert}`로 음표 배열의 한 구간을 바꾼다. `Note`는 이미 있는 음표의 `Beat`, `Length`, `Key`, `Strength`, `Patch`, `Articulation`, `PitchCurve` 중 바뀐 필드만 담는다. `PitchCurve`는 AMM 음표의 `pitch_curve` 배열을 교체하며 `null`이면 제거한다. 모든 인덱스는 앞선 변경을 적용한 **직후**의 목록 기준이다.

특정 노드를 복원하려면 부모 방향으로 가장 가까운 체크포인트를 찾아 읽은 뒤 대상 노드까지의 `forward`를 시간순으로 적용한다. 바로 이전 시점은 현재 노드의 `undo`로 복원할 수 있다. 뮤지션은 현재 256건 또는 1 MiB를 기준으로 변경분을 묶고, 한 가지에서 1,024단계마다 체크포인트를 만든다. 다른 판독기도 색인에 기록된 실제 길이와 체크포인트 위치를 사용해야 한다.

**English.** A checkpoint stores the score as `title, info, bpm, end, muted, controls, tracks`. Each edit contains ordered forward and inverse operations. The note field `PitchCurve` replaces the AMM pitch point array or clears it with `null`. Apply `undo` in stored order. List indices refer to the state after preceding operations. To restore an arbitrary node, walk to its nearest ancestor checkpoint and replay the forward deltas towards the target. Chunk sizes and checkpoint intervals are writer choices.

## 4. AMM과 함께 열기 / Pairing and recovery

뮤지션은 AMM과 이름이 같은 `.amr`을 먼저 찾는다. 없으면 같은 폴더에서 확장자의 대소문자를 무시해 하나를 찾는다. 이력의 **선택 시점**을 복원하고 악기 슬롯을 현재 AMM에 연결한 뒤 악보를 비교한다. 슬롯 번호와 이름이 같으면 그 번호를 쓴다. 번호가 바뀌었으면 같은 이름이 유일한 악기에 연결한다. 복원할 채널이나 음표가 참조하는 악기 이름이 누락되거나 모호하면 자동 연결할 수 없다.

차이가 있으면 **차이를 기록에 추가**로 현재 AMM을 한 번의 새 편집으로 연결하거나 **AMM만 열기**로 새 이력을 시작한다. 이때 비교 대상은 메타데이터·채널·음표·제어 명령을 포함한 악보다. 외부 AMI 악기를 식별하는 소리 해시와 AMR의 패치 이름 목록은 각각 독립적으로 사용한다.

예를 들어 헤더가 `41 4D 52 02`이면 규격 1 뮤지션은 [업데이트를 안내](file-formats.md#newer-files)하고 AMM만 연다. 새 편집 기록을 저장하려면 다른 파일 이름을 사용한다. 상위 규격의 AMR 위에 새 이력을 기록하지 않는다.

**English.** For a header such as `41 4D 52 02`, a v1 editor prompts an update and opens the AMM without its history. Save new history under a different name to preserve the newer AMR.

헤더의 매직과 규격 번호가 맞지 않거나 유효한 색인이 없으면 해당 이력은 열지 않는다. AMM의 음표나 악기 데이터는 이력 파일에 의존하지 않는다.

**English.** Match the AMM against the restored *selected* score. Prefer a matching name at the original patch index, otherwise require a unique name among the available patches for each referenced slot. A mismatch can become a new history node or the user can open the song alone. Write magic `41 4D 52 01` and two slots. Reject unknown versions and files without a valid committed index.

## 5. 분기 복원 예 / Branch example

```text
0  C4
└── 1  C4 E4
    ├── 2  C4 E4 G4
    └── 3  C4 E4 A4
```

노드 2에서 실행 취소 후 A4를 추가하면 노드 3이 된다. 다시 2를 선택한 채 저장하면 색인의 `current`는 2다. 노드 3도 유지한다. 2에서 3으로 이동할 때는 2의 변경을 취소해 공통 부모 1로 돌아가고 3의 변경만 적용한다. AMM과 대조할 때도 선택된 2의 G4를 기준으로 한다.

**English.** Undo from node 2 and add A4 to create node 3. Reselect 2 before saving to persist `current = 2` while keeping both children. To move from 2 to 3, undo 2 and apply 3 from their common parent. Compare the AMM with node 2 when it is selected.
