# 아미고 뮤지션과 AI로 편곡하기 / Amigo Musician MCP

데스크톱 뮤지션에서 연 곡을 대상으로 한다. AI가 만드는 시안은 검토 단계까지 사본에만 존재한다. 승인하면 **기록 → 편집 기록** 그래프에서 현재 시점을 부모로 하는 새 가지가 생긴다. 한 시안에 포함된 음표와 자동화는 한 번에 되돌릴 수 있다.

[ACE Music](https://acemusic.ai) V1 Flash · ACE-Step 1.5 Base (Lego) · 선택형 로컬 작곡 / Optional local composition

## 설치 패키지에서 연결하기

Linux와 Windows용 아미고 제품군에 서버, 스킬, 이 문서를 함께 설치한다. AI 연결은 기본으로 꺼져 있다. 설치 프로그램은 사용자의 MCP 설정이나 기존 스킬을 수정하지 않는다. 아래에서 설치한 패키지 하나에 해당하는 명령을 사용한다. 이미 등록한 경우에는 기존 경로를 먼저 확인한다.

**Debian / Ubuntu**

```sh
codex mcp add amigo-musician -- /usr/bin/amigo-mcp
mkdir -p "$HOME/.codex/skills"
ln -sT /usr/share/amigo-suite/skills/amigo-musician "$HOME/.codex/skills/amigo-musician"
```

**Flatpak**

```sh
codex mcp add amigo-musician -- flatpak run --command=amigo-mcp it.baram.suite.Amigo
mkdir -p "$HOME/.codex/skills"
app=$(flatpak info --show-location it.baram.suite.Amigo)
cp -Rn "$app/files/share/amigo-suite/skills/amigo-musician" "$HOME/.codex/skills/"
```

Flatpak 뮤지션에는 같은 Flatpak 안의 서버를 사용한다. 스킬을 복사한 경우 앱 업데이트 후 변경된 내용을 비교해 갱신한다.

**Windows MSI / 포터블 ZIP**

PowerShell에서 다음을 실행한다. 포터블 ZIP을 사용한다면 첫 줄의 경로를 압축을 푼 `Amigo Suite` 폴더로 바꾼다.

```powershell
$root = Join-Path $env:ProgramFiles 'Amigo Musician'
codex mcp add amigo-musician -- (Join-Path $root 'amigo-mcp.exe')
$skills = Join-Path $HOME '.codex\skills'
New-Item -ItemType Directory -Force -Path $skills | Out-Null
if (!(Test-Path (Join-Path $skills 'amigo-musician'))) {
    Copy-Item -Recurse (Join-Path $root 'skills\amigo-musician') $skills
}
```

등록 후 새 세션에서 **AI → 현재 곡 연결 허용**을 선택한다. Android 앱에는 데스크톱 편집기가 없으므로 이 서버를 설치하지 않는다.

## 소스에서 시작하기

1. 저장소에서 `cargo build --locked --bin amigo-musician --bin amigo-mcp`로 두 파일을 빌드한다. 기존 설치본에 AI 메뉴가 없다면 이 빌드의 뮤지션을 사용한다. 실행 중인 이전 버전은 먼저 종료한다.
2. MCP 클라이언트에 `target/debug/amigo-mcp`의 절대 경로를 **stdio** 서버로 등록한다. Windows에서는 `.exe`를 붙인다. 뮤지션과 같은 OS 계정과 사용자 데이터 경로를 사용하고 로컬 루프백 연결을 허용한다.
3. [전용 스킬](../skills/amigo-musician/SKILL.md) 폴더 전체를 클라이언트의 스킬 경로에 설치한다. 아래는 Linux의 Codex에서 처음 설정할 때의 예다. 등록한 실행 파일은 빌드 정리 후 다시 빌드하거나 별도의 사용자 실행 경로에 설치한다.

```sh
codex mcp add amigo-musician -- "$PWD/target/debug/amigo-mcp"
mkdir -p "$HOME/.codex/skills"
ln -sT "$PWD/skills/amigo-musician" "$HOME/.codex/skills/amigo-musician"
codex mcp get amigo-musician
```

4. 새 세션에서 뮤지션에 곡을 열고 상단 **AI → 현재 곡 연결 허용**을 누른다. 연결 중에는 **AI ●**로 표시된다.
5. 예를 들어 아래와 같이 요청한다.

> $amigo-musician 선택한 채널의 8~16박을 확인해 줘. 원본과 비교해 음량을 조금 키운 버전, 앙상블을 넓힌 버전 두 가지를 만들어 줘. 아직 적용하지 마.

## 듣고 고르기

- **AI → 시안 검토**에서 직접 열거나 클라이언트가 검토를 요청하면 창이 열린다. 시작 박을 정하고 **원본 듣기**와 **시안 듣기**를 번갈아 누른다. **거절** 또는 Esc는 악보를 그대로 둔다.
- **새 AI 브랜치에 적용**을 누르면 보라색 테두리 노드가 추가된다. 마우스를 올리면 작업 이름과 시각이 표시된다. 다른 시안도 남기려면 부모 노드를 눌러 원래 시점으로 돌아가서 두 번째 시안을 검토한다. 시점이 다른 시안은 적용할 수 없다.
- AMM은 현재 곡을 저장한다. 가지까지 다시 열려면 파일 메뉴에서 같은 이름의 [AMR 편집 기록](amr-format.md)도 저장한다. 검토 전 시안은 AMR에 포함되지 않는다.
- **AI → 현재 곡 연결 해제** 또는 다른 곡 열기로 세션을 끝낸다. 새 곡은 다시 연결해야 한다. 시안과 비교 WAV는 각각 최근 8개까지 세션에서만 보관한다. 비정상 종료로 남은 연결 정보는 다음 연결 때 바뀐다.

## 인터페이스와 범위

`amigo-mcp`는 [Rust MCP SDK](https://github.com/modelcontextprotocol/rust-sdk)를 사용한다. 클라이언트와는 JSON-RPC 표준 입출력으로, 편집기와는 임시 포트 및 토큰으로 보호되는 로컬 연결로 통신한다. 파일을 여는 단일 인스턴스 통신과 분리되어 있다. MCP 메시지와 내부 전송에는 엄격한 JSON을 사용한다.

- `get_project`, `list_tracks`, `list_instruments`, `list_history`는 각각 `amigo://project`, `amigo://tracks`, `amigo://instruments`, `amigo://history`로도 읽을 수 있다. 이력은 최근 100개 노드다. 곡명, 채널, 선택 음표, 악기 이름과 해당 악보의 데이터가 연결된 클라이언트에 전달될 수 있다.
- `get_region`은 지정한 채널의 겹치는 음표, 연결 구절과 전후 제어 명령을 조회한다. 시간은 0에서 시작하는 박 단위다. 편집과 구간 조회에는 같은 연결과 편집 시점을 가리키는 `revision`을 사용한다.
- `preview_edits`는 음표 추가·수정·삭제, 채널 볼륨, 앙상블 인원수, 두 속성에 대한 보간 지점을 검증한다. 0박은 시작 곡 제어가 된다. 자동화는 다음 지점까지 영향을 줄 수 있고 연결 구절은 함께 바뀐다. [도구 입력 예시](../skills/amigo-musician/references/arranging.md)를 참고한다.
- `render_preview`는 반복 점프를 제외하고 곡 처음부터 공통 엔진으로 계산해 최대 30초의 구간을 48 kHz 스테레오 float WAV로 쓴다. 결과는 로컬 경로, 선형 피크와 RMS, 선행 구간을 포함한 최대 보이스 수다. 렌더 작업 시간도 30초로 제한하므로 긴 곡 뒷부분에서는 시간 초과가 날 수 있다. 재생 장치나 실시간 모니터 플러그인의 출력은 포함하지 않는다.
- `apply_preview`는 검토 창을 열고 `pending`을 반환한다. 이후 `get_project`에서 `applied` 또는 `rejected`를 확인한다. 재생·녹음 중에는 새 시안 편집과 적용을 막는다. 원본 저장, 악기 자산 교체, 셸 실행, 플러그인 로드, 외부 업로드, 승인 버튼 조작 도구는 제공하지 않는다.

**공유 주의** · 현재 사용자 권한으로 세션 파일을 읽을 수 있는 로컬 프로그램은 연결 중에 요청할 수 있다. 신뢰하는 환경에서 필요한 곡만 연결한다. 연결한 AI 서비스가 조회 결과를 외부로 전달할 수 있다. 원본 샘플 바이트를 반환하는 도구는 없지만 비교 WAV에는 실제 연주가 담긴다.

## English

Desktop releases include the [ACE Music](https://acemusic.ai) V1 Flash and Lego integrations. No external CLI, Python environment or model is bundled. The Amigo integration is MIT-licensed. Third-party terms apply separately.

1. Open **AI → Setup and connection**. For Flash, install the [official CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases), review and accept the [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE), including Section 5 and Exhibit A, then authorize installation. The CLI fetches Flash directly. Start the local service. Flash arrangement also needs Python 3.14+, NumPy, abc2midi and FFmpeg. Select an AMI bank for a new song.
2. For Lego, choose a device and folder, review the [code](https://github.com/ACE-Music/ACE-Step-1.5/blob/main/LICENSE), [Base](https://huggingface.co/ACE-Music/acestep-v15-base) and [shared model](https://huggingface.co/ACE-Music/Ace-Step1.5) terms, accept them and authorize the download. The installer fetches and verifies the files. You can also connect an existing installation. A sandbox may limit which tools and devices are available.
3. Close setup, allow access to the current song, then call `get_ai_status`. Check each model’s `modes` and `reason`. Use `compose_by_ai` with the current revision to request `song` (Flash), `add` or `rewrite`. The user starts generation and reviews results in Musician. MCP cannot accept licenses, download models or approve results.

Flash can return an ABC score that spans more or fewer bars than the recording. Amigo follows the recorded tempo and duration. It omits notes beyond the audio and repeats a short score in whole bars to cover a long gap. The final mix check allows a quiet tail but still flags missing music. The original ABC and audio files stay unchanged.

Build both desktop binaries, register the absolute path of `amigo-mcp` as a stdio server and install the [companion skill](../skills/amigo-musician/SKILL.md). Use the same OS user and data directory. Open a song and choose **AI → 현재 곡 연결 허용** to enable access for that project. Local processes with access to the session file can query it. An AI client may forward the results to a remote service.

Read the current revision and track IDs before staging edits. Use beats from zero. Compare the same interval with and without a preview ID. The offline WAV is limited to 30 seconds and excludes repeat jumps. The server retains up to eight drafts and eight temporary files per session. **apply_preview** only requests review. Audition the alternatives and choose **새 AI 브랜치에 적용** to create a separate purple-ringed history node, or **거절** to reject. Return to the parent before accepting another alternative. Save the song and matching AMR separately to reopen the branches. Disconnect or change songs to end access.

## MCP로 작곡 요청하기

정식 데스크톱 배포판에는 두 연동이 들어 있습니다. 직접 빌드할 때는 `cargo build --locked --bin amigo-musician --bin amigo-mcp`를 사용합니다. 모델 설치와 현재 곡 접근 승인은 서로 독립적입니다. 일반 MCP 악보 편집에는 모델이 필요 없습니다.

- **Flash** — 뮤지션의 **AI → 설치 및 연결…** 메뉴에서 [공식 CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)를 지정합니다. [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)의 제5조와 부록 A를 포함한 약관을 수락하고 다운로드에 동의한 후 설치합니다. 공식 CLI가 사용자 기기에 직접 내려받습니다. 로컬 서비스를 시작하세요. Flash 편곡에는 Python 3.14 이상, NumPy, abc2midi와 FFmpeg가 필요하며 새 곡에는 AMI도 필요합니다.
- **Lego** — [코드](https://github.com/ACE-Music/ACE-Step-1.5/blob/main/LICENSE), [Base](https://huggingface.co/ACE-Music/acestep-v15-base), [VAE·Qwen](https://huggingface.co/ACE-Music/Ace-Step1.5)의 조건을 확인하세요. 장치와 설치 위치를 고르고 약관과 다운로드에 동의한 후 설치를 시작하면 공식 배포처에서 내려받은 모델의 SHA-256을 확인합니다. 기존 설치 폴더를 연결해도 됩니다. Flatpak에서는 샌드박스 안에서 실행 가능한 도구와 저장 위치가 필요합니다.

Flash가 생성한 ABC 악보와 음원의 길이가 다르면 음원의 박자와 길이에 맞춰 편곡합니다. 음원 끝을 넘는 음표는 그 지점에서 자르고, 악보가 짧아 긴 공백이 생기면 선율과 반주를 같은 마디 단위로 반복합니다. 최종 비교에서는 곡 끝의 긴 무음을 허용하고 연주가 누락된 경우에는 알려 줍니다. 원본 악보와 음원은 그대로 남습니다.

아미고 연동 코드의 MIT 라이선스와 외부 도구·모델의 라이선스는 별개입니다. 설정 창을 닫고 현재 곡 연결을 허용하세요.

두 명령은 모든 빌드에서 등록됩니다. 뮤지션 미연결, 작곡 기능이 없는 빌드, 모델 연결 실패, 사용 중인 편집기에서는 `status="unavailable"`, `ready=false`와 `reason`을 확인하세요. 상태 조회는 정상 응답으로, 실행할 수 없는 작곡은 MCP 도구 오류(`isError=true`)로 반환됩니다. 현재 곡에 연결하지 못하면 빌드 및 모델 정보는 생략합니다.

1. `get_ai_status`에서 현재 `revision`과 `ready`를 확인합니다. `models`에서 제공자(`provider`), 모델(`id`), 가능한 작업 목록(`modes`)과 모델별 `reason`을 확인합니다. Flash 연결, 약관 동의, 편곡 도구와 AMI가 준비되면 `song`을 사용할 수 있습니다. 그렇지 않으면 `song_reason`에 이유가 표시됩니다. `list_tracks`와 `list_instruments`에서 같은 시점의 채널과 악기 ID를 확인합니다.
2. `compose_by_ai`에 아래와 같이 요청합니다. `revision`을 실제 조회값으로 교체하세요. 시작과 끝은 0부터 센 박이며 끝 박은 제외합니다. 기존 채널의 경계에 걸친 음은 보존합니다.

```json
{"revision":"REV","prompt":"현악기에 답하는 조용한 선율","seed":42,"target":{"mode":"rewrite","engine":"lego","track":"T1","start":0,"end":4}}
```

새 채널에는 `{"mode":"add","engine":"flash","instrument":"I1"}`, 새 기악곡에는 `{"mode":"song","seconds":60,"jazz_quartet":true}`를 target으로 사용합니다. 새 곡은 30~180초이며 false는 목관과 어쿠스틱 기타입니다. 타악기는 파트 대상에서 제외됩니다.

3. `awaiting_generation`이면 뮤지션에서 설정을 확인하고 생성 버튼을 누르세요. 중간에 취소하려면 생성 전에 창을 닫습니다. MCP는 설치나 약관 동의, 작업 경로 지정, 생성 버튼 클릭, 최종 확정을 대신하지 않습니다.
4. `get_ai_status`는 패널 전체의 상태입니다. `busy`는 작업 중, `comparison_available`은 기존 결과를 포함한 비교 가능 여부입니다. 오류 상세는 로컬 창에서 확인하고 직접 비교·확정한 뒤 `get_project`로 새 시점을 읽으세요.
