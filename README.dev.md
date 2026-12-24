# 아미고 개발과 배포

[앱 사용법](README.md) · [제품군 버전 정책](docs/release-version.md) · [게임 엔진 플러그인](engines/README.md) · [MCP 서버와 전용 스킬](docs/ai-integration.md)

명령은 저장소 루트에서 실행합니다. 아래의 패키지 제작 절차는 Linux 호스트 기준입니다. 개발 중에는 필요한 앱만 실행하고, 설치본을 만들 때 해당 플랫폼의 준비 단계를 추가하세요.

[앱별 빌드](#앱별-빌드) · [플랫폼별 설치본](#패키지-만들기) · [엔진별 패키징](#엔진별-패키징) · [서명과 GitHub 릴리스](#서명과-github-릴리스)

## 데스크톱 AI 연동과 배포

[ACE Music](https://acemusic.ai) V1 Flash와 ACE-Step 1.5 Base의 Lego 연동은 기본 Cargo 기능입니다. `ace-flash`가 `ace-lego`를 포함합니다. DEB, Flatpak, AppImage, Windows MSI·포터블, Steam Linux의 뮤지션과 MCP는 같은 설정을 사용합니다. Android에는 뮤지션이 없습니다.

- 기본 빌드는 `cargo build --locked --bins`입니다. 패키징은 두 기능을 명시하고 실행 파일에서 두 연동을 확인합니다.
- 연동 없는 개발 빌드는 `cargo build --locked --bins --no-default-features`, Lego만 쓸 때는 여기에 `--features ace-lego`를 붙입니다. 패키지 스크립트에서 각각 `AMIGO_ACE_FLASH=0`, `AMIGO_ACE_FLASH=0 AMIGO_ACE_LEGO=1`을 사용하면 `build/local-packages/` 아래로 분리합니다. Flatpak store 프로필은 전체 연동만 허용합니다.
- 공식 CLI, 모델, 외부 Python 환경을 동봉하지 마세요. [설치 절차](docs/ai-integration.md)는 사용자 동의와 직접 다운로드를 전제로 합니다. Flatpak 안에서 실행할 수 있는 도구와 쓰기 가능한 경로가 필요합니다. 호스트의 CLI나 GPU가 자동으로 보인다고 가정하지 마세요.
- `python3 tools/public_source.py --check-payload 경로`로 패키지 트리를 검사하고, 커밋 후 `python3 tools/public_source.py 공개본.zip`으로 공개 소스를 검사합니다. 파일명 검사와 별개로 배포 파일 목록과 외부 의존성을 검토하세요.
- [Flash 약관 제3조](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)에 따라 생성·재생 화면과 앱 정보, README, 다운로드·스토어 페이지에 [ACE Music](https://acemusic.ai)을 표시합니다. 링크를 지원하지 않는 곳에는 전체 주소를 적습니다. 아미고 뮤지션의 Steam 상점 설명에는 [별도 표기 방식](#steam-attribution)을 적용합니다. 다른 스토어에서 주소도 금지하면 먼저 별도 서면 승인을 받으세요.

## 공통 언어팩

번역을 추가할 때 [음악 용어 기준과 언어별 참고 자료](docs/music-terminology.md)를 확인하세요.

[언어팩](android/assets/languages.js)은 웹 화면에서 직접 읽고 Rust와 Android에서도 파싱합니다. `window.AmigoPacks = ` 뒤에는 표준 JSON 객체와 마지막 세미콜론만 둡니다. `languages` 첫 항목은 한국어, 다음은 영어입니다. `strings`의 키는 한국어 원문이며 배열은 영어부터 같은 순서로 넣습니다. 모든 언어 열에 비어 있지 않은 문자열을 넣습니다. 누락된 값은 실행 중 영어로 대체되지만 검증 단계에서 오류가 납니다. 키가 없으면 원문을 표시합니다. 악기 이름과 단축키처럼 사용자 입력과 조합하는 문구는 고정된 부분만 번역합니다.

새 언어는 목록 끝에 추가하고 전체 번역 행의 마지막 열도 채우세요. 오른쪽에서 왼쪽으로 쓰는 언어는 `rtl`에도 등록합니다. 곡이나 악기 이름처럼 사용자가 편집한 값은 번역 함수에 넘기지 않습니다.

```sh
cargo test -p amigo-musician --bin amigo-musician i18n::
cargo test -p amigo-musician --bin amigo-musician --bin amigo-player language_layouts -- --ignored
node tools/test-languages.cjs
```

실제 앱을 초기화하는 두 번째 검사는 별도 테스트 사용자 환경에서 실행하세요. 마지막 검사는 Playwright와 Chromium이 필요합니다.

## 로컬 개발

Rust와 Cargo, Python 3.11 이상을 준비합니다. Ubuntu의 네이티브 의존성은 [Ubuntu 빌드](#ubuntu) 절을 참고하세요.

```sh
make version-check
cargo run --locked --bin amigo-musician
cargo run --locked --bin amigo-player -- examples/first-light.amm
cargo run --locked --bin amigo-instrument
```

세 실행 명령 중 하나를 선택합니다. 인스트루먼트는 기본 브라우저에서 열립니다. 실행 중인 플레이어에 곡을 추가하려면 설치된 프로그램으로 `amigo-player --enqueue "첫 번째.amm" "두 번째.amm"`을 실행합니다.

Linux에서 소스로 실행하려면 libopenmpt 런타임이 필요합니다(Ubuntu의 `libopenmpt0t64` 또는 `libopenmpt0`). Flatpak, Player AppImage와 Windows MSI 빌드에는 디코더가 포함됩니다. 처음 패키징할 때 공식 libopenmpt 소스를 받아 SHA-256을 검증하고 이후 빌드에서 재사용합니다. [libopenmpt 공식 배포본](https://lib.openmpt.org/libopenmpt/download/)

### 앱별 빌드

필요한 명령만 실행합니다. Linux의 기본 출력 폴더는 `target/release/`입니다.

```sh
cargo build --locked --release --bin amigo-musician    # 뮤지션
cargo build --locked --release --bin amigo-player      # 플레이어
cargo build --locked --release --bin amigo-instrument  # 인스트루먼트
cargo build --locked --release --bin amigo-mcp         # 뮤지션 MCP 서버
cargo build --locked --release --bins                  # 위 네 실행 파일 모두
```

다른 PC에는 아래의 통합 설치본을 전달합니다. 설치한 뮤지션에서 연주를 녹음하고 AMM을 저장한 뒤 플레이어에서 열어 봅니다. 인스트루먼트는 단독 연주와 뮤지션 연결을 모두 확인하고, MCP는 [연결 안내](docs/ai-integration.md)를 따라 점검합니다. Android에서는 인스트루먼트와 플레이어가 한 패키지에 두 런처로 설치됩니다. 뮤지션과 MCP는 데스크톱 전용입니다.

## 변경 검증

```sh
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
python3 -m unittest discover -s tools/tests
python3 -m unittest discover -s engines/tests -p test_plugin_packages.py
python3 tools/file_associations.py --check
make version-check
```

[제작 기능 검증](docs/production-roadmap.md) · [CPU와 GPU의 성능 및 출력 비교](docs/gpu-acceleration.md) · [탐색 체크포인트](docs/seek-checkpoints.md)

## 릴리스 준비

모든 앱과 플러그인은 [release.toml](release.toml)의 버전을 공유합니다. `main` 머지 전에 전체 변경을 한 번 분류하고 [버전 정책](docs/release-version.md)에 따라 `make version-plan`으로 확인한 뒤 같은 인자로 `make version-next`를 실행합니다. 패키징과 재빌드에서는 확정된 버전을 그대로 사용합니다.

DEB와 PPA는 아래 두 환경변수가 모두 필요합니다. `make deb`, `make ppa-source`, `make packages`, `make release` 전에 설정하세요. 한쪽이 비어 있으면 빌드를 중단합니다.

- `AMIGO_PUBLISH_EMAIL`은 일반 DEB와 PPA의 `Maintainer`, PPA 변경 이력과 `Changed-By`에 사용합니다. Launchpad에 등록한 서명 키의 이메일과 일치시키세요.
- `AMIGO_SUPPORT_EMAIL`은 앱 정보, 매뉴얼, 개인정보 처리방침과 Flatpak AppStream의 문의처에 사용합니다. PPA도 이 주소를 `debian/rules`에서 앱 빌드로 전달합니다.

두 주소는 배포 결과물에서 열람할 수 있습니다. GitHub의 **Settings → Secrets and variables → Actions → Secrets** 에 위 이름 그대로 저장소 Secret 두 개를 등록하세요. 개발 계정이나 메일 비밀번호는 입력하지 않습니다.

서명 없이 Android 산출물을 확인할 때는 `make apk-unsigned`와 `make aab`를 사용하세요. 실제 주소와 서명키는 저장소에 넣지 않습니다.

## 패키지 만들기

공개할 커밋에서 새로 빌드하세요. `tools/release-paths.sh`가 경로를 컴파일러 옵션에 넣으므로 공백 없는 빌드 경로를 권장합니다. 클론 경로에 공백이 있으면 **커밋 후** 아래처럼 해당 커밋만 별도 경로에 풀 수 있습니다. 미커밋 파일은 포함되지 않습니다.

```bash
set -eo pipefail
revision=$(git rev-parse HEAD)
work=$(mktemp -d "$HOME/amigo-build.XXXXXXXX")
git archive "$revision" | tar -x -C "$work"
printf '%s %s\n' "$revision" "$work"
cd "$work"
make version-check
read -rp 'DEB·PPA 배포 담당 이메일 입력 > ' AMIGO_PUBLISH_EMAIL
read -rp '앱과 설명서의 기술지원 이메일 입력 > ' AMIGO_SUPPORT_EMAIL
export AMIGO_PUBLISH_EMAIL AMIGO_SUPPORT_EMAIL
```

Git 이력이 필요한 검사와 태그 작업은 원래 클론에서 수행합니다. 기본 출력 위치는 `dist/`입니다. 앱 설치본은 `AMIGO_DIST_DIR`로 출력 위치를 지정할 수 있습니다. 아래에서 원하는 패키지의 준비 단계를 확인한 뒤 해당 명령을 실행하세요.

```sh
make deb              # Ubuntu DEB
make flatpak          # Linux Flatpak
make appimage         # Linux x86_64 앱별 3종
make msi              # Windows x64 MSI와 포터블 ZIP
make apk              # Android 통합 APK, 키 미지정 시 로컬 시험용
make apk-unsigned     # 외부 서명용으로 정렬한 APK
make aab              # Google Play 업로드 키로 서명하기 전의 번들
make packages         # DEB, Flatpak, AppImage, MSI·ZIP, APK
make steam-linux      # Steam Runtime 4 SDK에서 별도 실행
make engine-packages  # 기본값은 호스트용 Godot, Unity, Unreal 런타임
make release          # 앱과 엔진 패키지
```

`make packages`와 `make release`는 GitHub에 업로드하지 않습니다. `AMIGO_DIST_DIR`는 앱용이며 엔진 출력 경로는 `ENGINE_PACKAGE_ARGS="--output-dir 경로"`로 지정합니다.

<a id="steam-attribution"></a>

### Steam 상점의 출처 표기 / Steam listing credit

2026년 12월 20일에 받은 서면 승인은 **아미고 뮤지션의 Steam 상점 설명**에서만 주소를 생략하도록 허용합니다. 다른 제품이나 포크, 다른 스토어에 이 예외를 적용하지 마세요. [Flash 이용 조건](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)과 다운로드 전 동의 절차는 그대로 유지합니다. 승인 메일 원본은 저장소 밖에서 보관합니다.

1. [Steamworks 상점 설명 지침](https://partner.steamgames.com/doc/store/page/description)에 따라 긴 설명의 작곡 기능 소개에 `ACE Music` 이름을 그대로 넣습니다. 아래 인용문 중 해당 언어의 문장만 사용하세요. 본문이나 홍보 이미지에는 URL, 도메인, QR 코드를 넣지 않습니다.
2. 공식 웹사이트(Website) 입력란에는 `https://baram-infotech.github.io/Amigo_Musician/`을 지정합니다. 제품 페이지 첫 화면의 [ACE Music](https://acemusic.ai) 링크가 공식 사이트로 직접 연결되어야 합니다.
3. 심사 요청 전에 Steam 미리보기에서 웹사이트를 열어 위 경로를 확인합니다. 실제 배포 빌드의 생성 및 재생 화면과 앱 정보, README, 매뉴얼에서도 링크를 확인합니다. 이 승인은 Valve의 상점 심사와 별개입니다. [콘텐츠 설문](https://partner.steamgames.com/doc/gettingstarted/contentsurvey)에는 실제 빌드의 선택형 로컬 생성 기능을 반영하세요.

**한국어**

> 아미고 뮤지션은 ACE Music V1 Flash를 이용한 로컬 작곡 기능을 선택 사항으로 제공합니다. 모델은 앱에 포함되지 않으며, 이용 조건에 동의한 뒤 별도로 내려받을 수 있습니다.

**English**

> Amigo Musician offers optional local music generation with ACE Music V1 Flash. The model is not bundled with the app. You can download it separately after accepting its license terms.

### Steam Linux용 디렉터리

Steam Linux Runtime SDK는 빌드용이며 [Steamworks SDK](https://partner.steamgames.com/doc/sdk)는 업로드와 Steam 기능 연동에 사용합니다.

#### Docker에서 빌드

x86-64 Linux PC에서 아래 명령으로 SDK 이미지를 준비합니다. [Valve 공식 배포본](https://repo.steampowered.com/steamrt4/images/4.0.20261110.268882/)의 SHA-256을 확인한 후 가져옵니다.

```sh
(
  set -eu
  cd "$(mktemp -d)"
  sdk=com.valvesoftware.SteamRuntime.Sdk-amd64,i386-steamrt4-sysroot.tar.gz
  curl -fLSs "https://repo.steampowered.com/steamrt4/images/4.0.20261110.268882/$sdk" -o "$sdk"
  echo "fe641e0281df1e7187c7b256a367f932fd9f8a2a99ca162211ed0f67dddadb57  $sdk" | sha256sum -c -
  docker import --change 'ENV PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin' "$sdk" amigo/steamrt4-sdk:4.0.20261110.268882
)
```

저장소 루트에서 호스트의 Rust와 Cargo 캐시를 준비합니다. [도커 빌드 스크립트](tools/steamrt4-docker.sh)는 툴체인과 소스를 읽기 전용으로 연결합니다. 컨테이너는 네트워크 없이 동작합니다. 처음 빌드할 때 호스트에서 검증된 libopenmpt 소스가 없으면 내려받습니다.

```sh
cargo fetch --locked --target x86_64-unknown-linux-gnu
bash tools/steamrt4-docker.sh check
bash tools/steamrt4-docker.sh build
```

`check`는 전체 앱 컴파일 검사만 수행합니다. `build`는 실제 실행 파일을 링크하고 SDK 내부의 공유 라이브러리 의존성을 확인합니다. `AMIGO_STEAMRT_IMAGE`와 `JOBS`로 이미지와 병렬 작업 수를 지정할 수 있습니다.

#### SDK 컨테이너 안에서 직접 빌드

[Valve Steam Runtime 4 SDK](https://github.com/ValveSoftware/steam-runtime) x86_64 환경에 Rust와 Cargo, Python 3.11 이상, C/C++ 빌드 도구와 아래 Ubuntu 절의 개발 라이브러리를 준비합니다. SDK 안에서 저장소 루트의 `make steam-linux`를 실행하세요. 일반 Ubuntu에서 빌드한 실행 파일은 SDK보다 새 glibc 심볼을 요구할 수 있어 이 명령에서는 호스트 빌드를 차단합니다.

성공 시 출력되는 `dist/amigo-suite-<버전>-steamrt4-<식별자>/` **한 디렉터리의 내용만** Linux depot에 사용합니다. 뮤지션·플레이어·인스트루먼트·MCP, 공통 라이선스 자료, 스킬과 `lib/libopenmpt.so.0`를 포함합니다. 추가 음원과 악곡, 엔진 플러그인은 들어가지 않습니다. Steamworks에서 Linux 실행 파일을 `amigo-musician`으로 설정하고 Linux Runtime은 4.0을 선택합니다.

이 명령은 로컬 빌드와 의존성 검사까지만 수행합니다. Steam 업로드 전에는 실제 플레이 환경에서 출력 장치 변경, AMM·트래커 재생, 파일 선택과 내보내기를 점검하고 서드파티 고지를 검토합니다. [Steamworks 다운로드](https://partner.steamgames.com/downloads/list)에서 계정으로 직접 로그인하고 필요한 약관을 확인한 뒤 SDK ZIP을 저장소 밖에 보관하세요. `sdk/public/steam`, `sdk/redistributable_bin`, `sdk/tools/ContentBuilder`가 있는지 확인합니다. 파트너 사이트에서 제품과 App ID를 준비하고 Linux Runtime 4.0을 지정합니다. [창작마당 설정](https://partner.steamgames.com/doc/features/workshop/implementation)과 [빌드 계정의 권한](https://partner.steamgames.com/doc/sdk/uploading)을 별도로 관리하세요. 로컬 개발용 `steam_appid.txt`, 계정 비밀번호와 Steam Guard 정보는 커밋하거나 배포하지 않습니다.

### Ubuntu

Ubuntu 26.04 LTS amd64에서 빌드 및 검증했습니다. 다른 Ubuntu 릴리스에 배포하려면 대상 릴리스에서 빌드해 해당 시스템 라이브러리 버전으로 의존성을 계산하세요. 네이티브 빌드용 Rust와 Cargo(검증 버전 1.100)를 준비하고 다음 도구를 설치합니다.

```sh
sudo apt install build-essential curl zip unzip pkg-config libasound2-dev libudev-dev libopenmpt0t64 dpkg-dev binutils desktop-file-utils python3
make deb
dpkg-deb --info dist/amigo-suite_*.deb
```

`make deb`는 `Cargo.lock`을 사용해 release 바이너리를 만들고, 실행 파일과 한글 메뉴 항목, 아이콘, 프로젝트 MIME 등록 파일, 내장 음원·폰트 라이선스를 패키징합니다. 실제 바이너리에서 공유 라이브러리 의존성을 계산합니다. FFmpeg는 가져온 모듈의 원음 듣기에 쓰이는 권장 패키지입니다.

### Launchpad PPA · Ubuntu 24.04 및 26.04

GitHub 릴리스 공개 후 Launchpad에서 `amigo-suite`를 빌드할 수 있습니다. 같은 원본을 쓰는 두 소스 패키지를 만들고 Ubuntu 24.04 LTS(noble)와 26.04 LTS(resolute)의 amd64 컨테이너에서 각각 네트워크 없이 DEB를 재빌드합니다. 두 빌드가 모두 성공해야 서명을 요청합니다. 기존 GitHub 릴리스 자산과 서명은 독립적으로 유지됩니다.

#### 최초 설정

1. [Launchpad 계정](https://launchpad.net/)의 이메일을 확인하고 [OpenPGP 키 등록](https://ubuntu.com/docs/launchpad/user/how-to/import-openpgp-key/)을 마치세요. 암호가 설정된 PPA 전용 키와 메일 확인에 쓸 암호화 서브키를 권장합니다. 개인키는 공개 키 서버에 올리지 마세요.
2. [PPA 만들기와 업로드](https://ubuntu.com/docs/launchpad/user/how-to/packaging/build-deb-packages-in-launchpad/)에 따라 공개 PPA를 만들고 서명자 계정에 업로드 권한을 부여하세요. 두 배포판에서 amd64, Universe와 Updates의 `rustc-1.97`, `cargo-1.97`을 사용할 수 있어야 합니다. 소스 업로드에 사용하는 `AMIGO_PUBLISH_EMAIL`과 앱의 기술지원용 `AMIGO_SUPPORT_EMAIL`은 모두 수신 가능한 주소로 설정하세요.
3. GitHub **Settings → Environments** 에서 `launchpad-ppa`를 만듭니다. 배포 대상을 `main` 브랜치로 제한하고 Required reviewers에 승인자를 지정합니다. 단독 운영자가 직접 승인한다면 Prevent self-review는 끕니다. [환경 보호 규칙](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)을 먼저 설정한 뒤 이 환경에만 아래 값을 추가하세요.
   - 환경 변수 `PPA_GPG_FINGERPRINT`에 공백 없는 대문자 40자리 기본 키 지문을 입력합니다.
   - 환경 시크릿 `PPA_GPG_PRIVATE_KEY`에는 바이너리 비밀 키 내보내기를 Base64로 인코딩해 넣습니다. `PPA_GPG_PASSPHRASE`에는 해당 암호를 넣습니다. 아래 명령은 내용을 터미널이나 파일에 출력하지 않습니다. 전용 키의 오프라인 백업을 보관하세요.

```bash
set -o pipefail
gh repo view --json nameWithOwner
read -r -p 'Launchpad key fingerprint: ' fingerprint
gpg --list-secret-keys "$fingerprint"
gh variable set PPA_GPG_FINGERPRINT --env launchpad-ppa --body "$fingerprint"
gpg --export-secret-keys "$fingerprint" | base64 -w0 | gh secret set PPA_GPG_PRIVATE_KEY --env launchpad-ppa
gh secret set PPA_GPG_PASSPHRASE --env launchpad-ppa
```

4. **Actions → Launchpad PPA → Run workflow** 에서 `main`과 기본값을 선택해 무서명 시험을 합니다. 마지막으로 **Settings → Secrets and variables → Actions → Variables** 에 저장소 변수 `PPA_TARGET`을 `소유자ID/PPA이름` 형식으로 설정하면 자동 요청이 활성화됩니다. `ppa:`와 `~`는 생략합니다. 변수를 제거하면 자동 요청과 새 업로드를 끌 수 있습니다.

#### 배포와 재시도

- GitHub 릴리스를 공개하면 `release-ppa.yml`이 `main`의 `ppa.yml`을 요청합니다. `X.Y.Z`와 `vX.Y.Z` 형식의 정식판은 항상 대상입니다. 단순 태그 푸시와 초안은 제외하며 릴리스 커밋은 `main` 이력에 있어야 합니다.
- **1.0 이상 정식판을 처음 공개하기 전**에는 GitHub에서 프리릴리스로 표시한 `-alpha`, `-beta`도 자동으로 요청합니다. `0.2.2-alpha`, `v1.0.0-beta.1`처럼 번호도 붙일 수 있습니다. `-rc`는 수동 배포만 가능합니다.
- **1.0 이상 정식판을 공개한 후**에는 자동·수동 모두 정식판만 업로드합니다. 공개된 릴리스 전체 이력을 기준으로 판단하므로 기준이 되는 정식 릴리스를 유지하세요. 승인 대기 중 정식판이 공개되면 대기하던 시험판도 서명 전에 중단합니다. `upload`를 끈 무서명 시험은 계속 가능합니다.
- 수동 실행이나 부분 재시도 시 `release_tag`에 공개한 태그를 입력하고 `release_sha`는 비웁니다. 태그의 시험판 접미사와 GitHub 프리릴리스 표시가 일치해야 합니다. 기본 `GITHUB_TOKEN`으로 릴리스를 공개해 이벤트가 전달되지 않으면 수동 실행하세요. 자동 요청도 `launchpad-ppa` 보호 환경의 승인이 필요합니다.
- 승인 전 실행 요약의 커밋·해시, 업로드 대상과 두 환경의 빌드 로그를 확인하세요. 무서명 `ppa-source` 아티팩트는 7일 보관합니다. 승인 후 릴리스와 해시를 다시 확인하고 `debsign`과 `dput`으로 소스만 전송합니다. Launchpad의 수락 메일과 PPA의 **View package details** 에서 두 빌드가 모두 Published가 되었는지 확인하세요.
- 첫 파일 `.dsc` 전송에서 Launchpad가 `550 Requested action not taken: internal server error`를 반환하면 해당 배포판만 30초, 90초 후 최대 두 번 더 시도합니다. 다른 오류나 접수 파일(`.changes`) 전송 결과가 불확실할 때는 중단합니다. 전체 작업을 재실행하기 전에 수락 메일과 PPA의 **View package details** 를 확인하세요. 예를 들어 24.04가 수락됐다면 같은 태그와 리비전에 `series=resolute`를 지정해 26.04만 전송합니다. 빌드 시험은 항상 두 환경에서 수행합니다.
- 이미 수락된 버전은 재사용할 수 없습니다. 같은 태그에서 패키징만 고칠 때 `revision`을 1씩 올리고 최초 `.orig.tar.xz` 해시와 일치하는지 확인하세요. 한 배포판만 전송에 실패했다면 `series`에 해당 시리즈만 지정합니다. 앱 소스가 달라지면 새 버전을 사용하세요.
- 설치는 `sudo add-apt-repository ppa:OWNER/NAME`, `sudo apt update`, `sudo apt install amigo-suite` 순서입니다. `apt-cache policy amigo-suite`에서 배포판과 설치 후보 버전을 확인할 수 있습니다.

#### 로컬에서 소스 패키지 만들기

Linux amd64에서 Python 3.11 이상, Git, Cargo 1.100.1, dpkg-dev, xz-utils와 `AMIGO_PUBLISH_EMAIL`, `AMIGO_SUPPORT_EMAIL`을 준비합니다. Git 이력이 있는 클론에서 실행하세요. `make ppa-source`는 현재 커밋을 사용하고, 아래 명령은 기존 태그를 지정하는 예시입니다. 출력 디렉터리는 비어 있어야 합니다.

```sh
python3 tools/ppa.py --ref refs/tags/0.2.0-alpha --tag 0.2.0-alpha --revision 1
python3 tools/ppa_verify.py dist/ppa 0.2.0-alpha 1
for base in 24.04 26.04; do
  docker build --build-arg "base=$base" -t "amigo-ppa:$base" - < packaging/ppa/Dockerfile
  docker run --rm --network none --cap-drop ALL --security-opt=no-new-privileges \
    --user 1000:1000 -e TMPDIR=/tmp -v "$PWD/dist/ppa:/input:ro" \
    -v "$PWD/tools/ci/ppa-test.sh:/test:ro" "amigo-ppa:$base" bash /test /input "$base"
done
```

공용 `.orig.tar.xz`에는 지정한 커밋의 Linux 빌드 입력과 Cargo.lock에 고정된 의존성이 들어갑니다. 소스 준비와 컨테이너 이미지 설치에만 네트워크를 사용합니다. 배포판별 `.dsc`, `.debian.tar.xz`, `_source.buildinfo`, `_source.changes`와 원본을 함께 보관하세요.


### Linux Flatpak

Linux에서 `make flatpak`을 실행하기 전에 다음 SDK와 런타임을 준비합니다. 빌드는 SDK 안에서 잠긴 Cargo 의존성으로 진행됩니다. 설치 파일에 들어갈 소프트웨어 센터용 이름과 아이콘도 SDK에 포함된 `appstreamcli compose`로 만듭니다. Ubuntu 24.04에서 호스트가 SVG 아이콘을 검증할 수 있도록 `librsvg2-common`을 설치하세요.

```sh
flatpak install flathub org.freedesktop.Platform//25.08 org.freedesktop.Sdk//25.08 org.freedesktop.Sdk.Extension.rust-stable//25.08
make flatpak
```

기본 번들은 홈 읽기 권한이 있습니다. 접근 범위를 줄인 스토어 후보는 `AMIGO_DIST_DIR="$PWD/dist/store" AMIGO_FLATPAK_PROFILE=store make flatpak`으로 따로 만듭니다. 두 파일의 이름이 같으므로 권한을 확인한 뒤 한 종류만 릴리스에 넣습니다.

### Linux AppImage

Linux x86_64 호스트에서 Docker, Rust의 GNU x86_64 툴체인, Python 3, curl, binutils, squashfs-tools(zstd), desktop-file-utils, shared-mime-info가 필요합니다. 사용자 계정으로 Docker가 실행되는지 먼저 확인하세요.

```sh
make appimage
bash tools/test-appimages.sh dist
```

Debian 11 컨테이너에서 앱을 한 번 컴파일하고 `dist/Amigo-{Musician,Player,Instrument}-<버전>-x86_64.AppImage`를 만듭니다. 소스와 Cargo 캐시는 읽기 전용이며 컴파일 단계에서는 네트워크가 차단됩니다. [Type 2 런타임 소스와 빌드 안내](https://github.com/AppImage/type2-runtime/tree/dd6cebedcbddde9c82f89b011e8e1d40b6e43868)를 참고하세요. 런타임과 라이선스는 고정한 SHA-256으로 검사합니다. 런타임을 갱신할 때 `tools/release_assets.py`의 크기와 지문도 함께 검토하세요. 승인 전에는 SquashFS 내부의 앱 이름과 버전, ELF 아키텍처, glibc 요구 버전(최대 2.31)을 대조합니다.

- 뮤지션은 `--mcp` 뒤의 인자를 내장 MCP 서버로 전달합니다. 플레이어는 libopenmpt를 포함합니다. 인스트루먼트는 시스템 브라우저를 사용합니다. 실제 데스크톱의 그래픽 드라이버, X11 또는 Wayland, ALSA와 udev가 필요합니다. 최소 X11 환경에서는 Xcursor, Xi, Xrandr, xkbcommon 등도 설치하세요.
- FUSE를 사용할 수 없으면 `APPIMAGE_EXTRACT_AND_RUN=1 ./Amigo-Player-0.2.0-x86_64.AppImage`처럼 임시 압축 해제로 실행하세요. 이 변수는 해당 실행에만 적용됩니다. 앱 메뉴에서도 사용하려면 그래픽 세션에 설정해야 합니다.
- 통합은 선택 사항입니다. Python 3.8 이상과 desktop-file-utils, shared-mime-info를 준비합니다. `--desktop-integration`은 KDialog 또는 Zenity로 등록·해제를 확인합니다. `--integrate`와 `--unintegrate`는 대화 상자 없이 동작합니다. `XDG_DATA_HOME` 아래에 앱별 아이콘과 실행 항목, MIME 정보, Dolphin용 AMM 동작(뮤지션 편집, 플레이어 열기·목록 추가)을 등록합니다. 기본 연결을 직접 지정하지 않으며 수동 편집된 파일은 보호합니다. 등록 해제는 현재 등록한 파일에서 실행하세요.

### Windows MSI와 포터블 ZIP

Windows 패키지는 Linux에서 MinGW, wixl, msitools로 빌드합니다.

```sh
sudo apt install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 wixl msitools curl
rustup target add x86_64-pc-windows-gnu
make msi
```

`make msi`는 서명 전 MSI와 그 설치 트리에서 추출한 포터블 ZIP을 만듭니다. 배포할 때는 [Windows 서명 순서](#windows-서명-순서)를 확인하세요.

Ubuntu용 SVG가 앱 아이콘의 원본입니다. [뮤지션](packaging/linux/amigo-musician.svg), [인스트루먼트](packaging/linux/amigo-instrument.svg), [플레이어](packaging/linux/amigo-player.svg)의 SVG를 수정한 뒤 Inkscape, ImageMagick 7, Python 3이 있는 환경에서 `make icons`를 실행하세요. 데스크톱 창용 PNG와 Windows용 ICO를 갱신하고, 인스트루먼트와 플레이어의 Android 런처용 컬러·단색 벡터를 같은 원본에서 생성합니다.

### Android

JDK 17 이상(검증 버전 21), Android SDK Platform 36, SDK Build Tools 36.0.0, Bash, zip, util-linux의 flock이 필요합니다. `ANDROID_HOME` 또는 `ANDROID_SDK_ROOT`로 SDK 경로를 지정할 수 있습니다. 기본 경로는 `$HOME/Android/Sdk`입니다. Android NDK 29.0.14206865과 Rust Android 표준 라이브러리가 필요합니다. `rustup target add armv7-linux-androideabi aarch64-linux-android i686-linux-android x86_64-linux-android`로 준비하세요. 다른 NDK 설치 경로는 `ANDROID_NDK_HOME`에 지정할 수 있습니다.

기본 빌드는 로컬 테스트 키를 사용합니다. 최초 빌드 시 기존 프로토타입의 `android/build/debug.jks`가 있으면 그 키를 이어받고, 새 저장소에서는 키를 생성합니다. 이후 `android/signing/prototype.jks`를 재사용합니다. 기기에 설치한 앱을 계속 업데이트하려면 같은 키를 보관하세요. APK는 기본 출력 폴더 `dist/`와 `build/amigo-instrument.apk` 경로에 생성됩니다.

배포 키로 서명하려면 아래처럼 지정합니다. 비밀번호는 환경 변수로 전달합니다. 키 비밀번호가 저장소 비밀번호와 다르면 `AMIGO_KEY_PASS`도 설정합니다.

```bash
(
set -e
export AMIGO_KEYSTORE=/path/to/release.jks
export AMIGO_KEY_ALIAS=amigo
read -rsp 'Keystore password: ' AMIGO_STORE_PASS && echo
export AMIGO_STORE_PASS
make apk
)
```

이 경우 결과는 `dist/amigo-suite-<버전>-release.apk`입니다. 기기에 설치된 패키지를 업데이트하려면 기존 앱과 서명 인증서가 일치해야 합니다. 빌드 마지막에 APK 정렬과 서명을 검사합니다.

별도 서명 환경에서는 `make apk-unsigned`로 `amigo-suite-<버전>-unsigned.apk`를 만들고 `apksigner`로 서명합니다. `make aab`는 `BUNDLETOOL_JAR`에 bundletool-all JAR의 절대 경로를 설정한 뒤 실행합니다. `-unsigned.aab`는 Google Play 제출 준비용입니다. GitHub에는 직접 설치가 가능한 서명된 APK를 사용하세요. [Android 앱 서명](https://developer.android.com/studio/publish/app-signing)

## 설치본 확인

파일명의 버전은 실제 산출물에 맞춥니다. 아래는 0.1.0의 예입니다.

**Ubuntu**에서는 패키지를 받은 디렉터리에서 아래 명령을 실행합니다. `amigo-suite` 패키지에 뮤지션, 플레이어, 인스트루먼트가 함께 들어 있습니다. 설치 후 응용 프로그램 메뉴의 **아미고 뮤지션** 또는 터미널의 `amigo-musician`으로 시작합니다. 파일 관리자에서 `.amm` 프로젝트를 열 수도 있습니다.

```sh
sudo apt install ./amigo-suite_0.1.0-1_amd64.deb
```

**Flatpak**은 Flathub의 Freedesktop 25.08 런타임을 사용합니다. 패키지를 받은 디렉터리에서 설치하고 실행합니다.

```sh
flatpak install --user ./amigo-suite-0.1.0-x86_64.flatpak
flatpak run it.baram.suite.Amigo
```

**Windows 10/11 x64**에서는 `amigo-suite-0.1.0-x64.msi`를 열어 설치한 뒤 시작 메뉴에서 **Amigo Musician**을 실행합니다. 출력 장치는 Windows의 사운드 설정에서 선택합니다. 외부 플레이어를 사용하는 모듈 원음 듣기는 `ffplay`가 PATH에 있을 때 사용할 수 있습니다.

**Android 8.0 이상**에서는 `amigo-suite-0.1.0-local.apk`를 폰에 복사하고 파일 관리자에서 열어 설치합니다. USB 디버깅이 켜진 테스트 기기에서는 다음 명령으로 설치하거나 업데이트할 수 있습니다.

```sh
adb install -r amigo-suite-0.1.0-local.apk
```

## 파일 연결과 번들 자산

패키지가 등록하는 확장자와 MIME 형식은 [파일 형식 목록](packaging/file-types.tsv)에서 관리합니다. 목록을 고친 뒤 `python3 tools/file_associations.py --sync`를 실행하면 Linux와 Android 선언이 갱신됩니다. MSI는 빌드 시 같은 목록에서 셸 명령을 생성합니다. WAV·AIFF PCM과 일반 MP3·FLAC은 자체 판독기로, Ogg Vorbis와 SF3는 내장 Vorbis로 읽습니다. ALAC·Opus 등에는 시스템 FFmpeg가 필요합니다. 배포본에는 외부 도구를 넣지 않습니다. AMR 음성·DTS·WMA는 기본 빌드와 파일 연결에서 제외합니다. 별도 검토한 환경에서는 `--features legacy-system-codecs`로 가져오기를 켤 수 있습니다. AAC·AC-3·E-AC-3 디코딩은 제외합니다. Flatpak에서 SFZ에 연결된 샘플을 읽을 수 없으면 SFZ가 들어 있던 폴더를 선택하세요.

기본 재생 앱은 Windows **설정 → 앱 → 기본 앱**에서 확장자별로 선택합니다. Linux에서는 파일 관리자의 **다른 앱으로 열기**에서 뮤지션이나 플레이어를 선택하세요. AMM의 기본 재생기를 지정하는 명령은 DEB 설치 시 `xdg-mime default amigo-player.desktop audio/x-amigo-musician-module`, Flatpak 설치 시 `xdg-mime default it.baram.suite.Amigo.Player.desktop audio/x-amigo-musician-module`입니다.

Dolphin에서 Flatpak용 AMM 열기·목록 추가·편집을 최상위 메뉴에 넣는 선택 절차입니다. DEB도 설치한 경우 사용자 메뉴가 Flatpak을 우선합니다.

```sh
install -Dm755 "$(flatpak info --show-location it.baram.suite.Amigo)/files/share/kio/servicemenus/amigo-amm.desktop" \
  "${XDG_DATA_HOME:-$HOME/.local/share}/kio/servicemenus/amigo-amm.desktop"
```

### 앱 정보와 라이선스

아미고 자체 코드는 [MIT](LICENSE)로 배포하며 글꼴·음원과 외부 라이브러리에는 각 구성 요소의 라이선스가 적용됩니다.

뮤지션 상단과 인스트루먼트 보관함의 **?**, 플레이어 메뉴의 **앱 정보**에는 버전, 구성 요소별 라이선스 원문, GitHub 저장소와 다운로드 링크가 있습니다. 공개된 링크 주소는 모든 플랫폼이 [공통 목록](android/assets/about/catalog.json)에서 읽습니다. 저장소, 다운로드, 라이선스 출처 등 링크를 선택하면 주소를 복사하고 기본 브라우저로 엽니다. 문의 이메일은 주소를 복사하고 메일 앱으로 엽니다. GitHub Pages나 스토어 주소가 정해지면 `links` 배열에 `label`과 `url`을 가진 항목을 추가하세요. 주소가 비어 있는 항목은 표시하지 않습니다. 의존성·번들 자산 변경 후에는 Linux에서 `python3 tools/build-about-notices.py --openmpt-source <libopenmpt 소스 디렉터리>`로 오프라인 고지를 갱신합니다.

앱은 `python3 tools/build-about-notices.py --openmpt-source /path/to/libopenmpt-0.8.10+release --check`, 엔진은 `python3 tools/runtime_notices.py --check`로 고지를 확인하세요. 엔진 의존성을 바꿨다면 `python3 tools/runtime_notices.py`로 고지를 갱신하고 네이티브 번들을 다시 빌드합니다. MP3는 Rust 표준 라이브러리만으로 인코딩합니다. [음질 비교와 재현 방법](docs/mp3-encoder.md)에서 실제 곡, 스템, 프레임 경계의 검증 절차를 확인하세요.

배포용 Amigo-Tyroland의 `Upright Piano`, `Fingered Bass 2`, `Flute Expressive`와 배포용 Amigo-Matrix의 `STANDARD 1`을 사용합니다. 각 내장 AMI의 `credits/`에 원본 라이선스와 프리셋 출처를 담았습니다. 같은 음색을 다시 만들려면 저장소 루트에서 Python 3.14 이상으로 `python3 tools/build-instrument-tones.py dist/concert-banks/replacements android/assets/sounds`를 실행하세요. [FluidR3 라이선스](https://sources.debian.org/src/fluid-soundfont/3.1-5.3/COPYING/) · [VCSL 라이선스](https://github.com/sgossner/VCSL)

## 매뉴얼 빌드와 검사

[사용 설명서](docs/guide/index.html)와 [튜토리얼](docs/guide/tutorial.html)은 각각 한 HTML 안에 화면 SVG, 글꼴, CSS, JavaScript를 담습니다. 브라우저에서 바로 열 수 있고, 외부 파일 요청과 스크립트를 차단한 미리보기에서는 정적 화면 모음을 볼 수 있습니다. 다른 문서로 이동하거나 연습곡을 받으려면 해당 파일도 있어야 합니다.

문서를 편집할 때는 `docs/guide/` 아래의 `*.html.in`과 CSS, JavaScript를 수정하세요. 화면은 [screens](docs/guide/screens)의 SVG를 두 문서에서 공유합니다. 번호 표시는 [screens.js](docs/guide/screens.js)의 1230×800 좌표를 사용합니다. SVG의 메뉴와 건반 글자는 `<text>`로 유지하세요. PNG는 원본 캡처와 README용입니다.

SVG 문구는 앱 언어팩을 우선 사용합니다. 그림에서만 쓰는 용어와 복합 문구는 [그림 번역](docs/guide/screen-labels.json)의 `terms`와 `patterns`에 넣습니다. 예를 들어 `{채널} 1`은 선택한 언어의 채널 명칭 뒤에 번호를 붙입니다. 버튼 폭에 맞출 때는 `screens.js`의 `slots`에 원본 좌표 단위로 가용 폭을 지정합니다. 같은 문구라도 특정 장면만 폭이 다르면 해당 `<text>`에 `data-slot`을 지정하세요. 확대 화면은 본문과 동일한 글자 배치와 안내 번호를 사용합니다.

한국어 원문은 `manual.js`, `workshop.js`, `tutorial.js`, `screens.js`에 있습니다. [본문 번역](docs/guide/prose.json)은 한국어 원문 전체를 키로 삼습니다. 소제목, 본문, 튜토리얼의 각 단계와 확인 방법, 화면 번호별 설명을 바꿀 때 해당 키와 25개 언어의 문장을 함께 수정하세요. 화면 번호는 SVG의 위치 순서와 일치해야 합니다. 번역은 로컬 기계 번역과 수작업을 병행했습니다. 민남어, 아이누어, 퀘냐는 실험 번역으로 영어 대조문을 열 수 있습니다. 특히 아이누어에는 일본어 설명을, 퀘냐에는 현대 기술 용어를 함께 사용합니다.

각 항목의 `args`에는 문장별로 보존해야 할 메뉴 이름·수치·단축키·예시 파일명을 순서대로 넣습니다. 번역할 때는 `{0}`, `{1}` 등을 각각 한 번씩 사용하고 어순에 따라 위치를 바꿀 수 있습니다. 예를 들어 `args`의 `"{파일} → {새 곡}"`은 앱의 언어팩에서 두 메뉴명을 찾아 조합합니다. 앱에 없는 예시는 `labels`에 추가하세요. 원문과 다른 키, 빠진 언어와 잘못된 치환 번호는 빌드 오류로 처리합니다.

추가 언어의 접이식 조작 목록은 [상세 절차](docs/guide/details.json)와 [언어별 동작 표현](docs/guide/actions.json)을 조합합니다. [문서 제목](docs/guide/lessons.json)의 첫 두 값은 매뉴얼과 튜토리얼 제목입니다. 본문 수정 후 아래의 빌드 검사와 브라우저 검사를 모두 실행하세요.

[샘플 번역](docs/guide/songs.json)의 파일명으로 안내서와 README의 곡 목록을 함께 만듭니다. 신규 곡은 출처와 이용 조건을 [MUSIC.md](MUSIC.md)에 적고, 배포할 AMM의 SHA-256을 `packaging/public-media.sha256`에 등록하세요. 26개 언어의 설명을 채운 뒤 `--refresh`로 [26개 언어 README](docs/readme/README.md)와 곡 목록을 갱신합니다. 용어 파일 `docs/guide/terms.json`에는 현재 설명서에 쓰이는 앱 용어를 담습니다. 앱 언어팩이 없는 소스에서도 같은 문서를 만들 수 있습니다. 영어로 남은 일부 전문어는 [문서 용어집](docs/guide/glossary.json)에서 보충합니다.

README를 수정할 때는 생성된 Markdown 대신 [한국어 원문](docs/readme/locales/ko.json)과 같은 폴더의 언어별 파일을 편집하세요. [생성기](tools/readme_pages.py)가 버전, 설치 명령, 링크, 표, 영상, 목차를 관리합니다. 문장은 한 줄로 쓰고 `{target}` 같은 변수는 같은 횟수로 유지하세요. 문법에 따라 순서를 바꿔도 됩니다. 앱 용어, 튜토리얼 8단계와 매뉴얼의 공통 본문은 언어팩 및 [상세 번역](docs/guide/prose.json)에서, 라이브 실습은 [실습 번역](docs/guide/performance.json)에서 가져옵니다. 버전이나 문구가 바뀌면 `--refresh` 후 생성된 문서도 함께 커밋하세요. GitHub Actions가 원문과 번역의 키·변수, 공통 실습과 파일 링크, 생성 결과의 일치 여부를 검사합니다.

Linux에서 녹화한 뮤지션과 플레이어 연주 영상은 [videos](docs/guide/videos)의 웹용 MP4와 WebP 미리보기를 사용합니다. 영상을 교체하면 `tools/build-guide.py`의 `VIDEOS`에서 미리보기 높이와 재생 시간을 갱신하고 자동으로 표시되는 시간과 용량을 확인하세요. `--refresh`로 HTML과 README용 SVG를 함께 생성합니다. 미리보기는 HTML에 포함되며, 로컬에서 재생하려면 `index.html` 옆에 `videos/` 폴더와 두 MP4가 필요합니다. Pages 주소를 바꾸면 `tools/readme_pages.py`의 `SITE`도 갱신하세요.

뮤지션의 `AmigoTimeline.mp4`는 〈징글벨〉의 여섯 채널을 보여 줍니다. J. Pierpont의 [1876년 악보](https://urresearch.rochester.edu/institutionalPublicationPublicView.action?institutionalItemVersionId=24941)를 바탕으로 새로 편곡한 밴조·스틸 드럼 연주이며 [FluidR3 GM](assets/FluidR3-LICENSE.txt) 음색을 사용합니다. 사용자가 제공한 한영 가사가 보입니다. 긴 한국어 가사도 읽을 수 있도록 브라우저에서 켤 수 있는 [한국어 자막](docs/guide/videos/Timeline.ko.vtt)을 HTML에 내장합니다. 영상의 시작 시각을 바꾸면 자막도 함께 맞추세요. AMM 원본은 포함하지 않습니다. 플레이어 영상은 〈밤 열 시의 해안선〉입니다.

모든 README는 4초간 반복되는 `*-preview.webp`를 공유합니다. 동작 줄이기를 켠 환경에서는 정적 SVG를 표시합니다. 영상 교체 시에만 다음 명령으로 애니메이션을 다시 만드세요. 매뉴얼의 정적 WebP와는 별도 파일입니다.

```sh
cd docs/guide/videos
ffmpeg -ss 11 -i AmigoTimeline.mp4 -t 4 -an -vf 'fps=12,scale=840:-2:flags=lanczos,format=yuv420p' -c:v libwebp_anim -quality 70 -loop 0 Timeline-preview.webp
ffmpeg -ss 72 -i AmigoPlayer.mp4 -t 4 -an -vf 'fps=12,scale=610:-2:flags=lanczos,format=yuv420p' -c:v libwebp_anim -quality 70 -loop 0 Player-preview.webp
```

[fonts](docs/guide/fonts)에는 Noto Sans CJK KR, Ubuntu Light, Hack에서 화면에 쓰는 문자만 추린 WOFF2와 라이선스가 있습니다. 새로운 글자를 넣을 때는 해당 글꼴에 글리프가 있는지 확인하고 필요하면 부분 글꼴과 고지를 갱신하세요. 일반적인 문서 빌드에는 시스템 글꼴이나 별도 변환기가 필요 없습니다.

원본 수정 후 다음 명령으로 두 HTML을 다시 만들고 원본과 함께 커밋하세요. `--check`는 파일을 쓰지 않고 최신 상태인지 확인합니다.

```sh
python3 tools/build-guide.py --refresh
python3 tools/build-guide.py --check
python3 -m unittest discover -s tools/tests -p 'test_readme*.py'
```

Python으로 정적 사이트를 만들고 Playwright와 Chromium으로 26개 언어의 좁은 화면과 샘플 링크, 글꼴 로드, 확대, 튜토리얼 단계와 악기 터치를 점검합니다. 연주면 테스트는 로컬에서 가상 장치를 사용합니다.

```sh
python3 tools/build-guide.py
node tools/test-guide.cjs build/musician-guide
node tools/test-instrument-surface.cjs
```

[사이트 빌드 도구](tools/build-guide.py)는 배포할 예제를 목록에서 골라 복사합니다. 기본 출력 폴더는 `build/musician-guide/`입니다. 이 폴더에 목록에 없는 파일이나 심볼릭 링크가 있으면 빌드를 중단합니다.

### 릴리스와 GitHub Pages

정식 릴리스나 프리릴리스를 공개하면 [Request handbook for release](.github/workflows/release-guide.yml)가 공개된 태그와 커밋을 [Publish Musician handbook](.github/workflows/musician-guide.yml)에 전달합니다. 배포 작업은 `main`에서 실행하되 문서와 예제는 그 태그에서 가져옵니다. 공개 후 태그가 다른 커밋을 가리키거나 빌드 검증이 실패하면 기존 사이트를 유지합니다. 태그 푸시, 초안 저장, 릴리스 설명 수정만으로는 배포하지 않습니다.

- **최초 설정** · Settings → Pages → Source에서 GitHub Actions를 선택합니다. `github-pages` 환경은 `main`에서만 배포하도록 유지하고 저장소 Actions 비밀 값에 `AMIGO_SUPPORT_EMAIL`을 등록합니다.
- **확인** · Actions에서 요청 작업과 실제 배포 작업을 차례로 확인한 다음 [매뉴얼](https://baram-infotech.github.io/Amigo_Musician/)과 [튜토리얼](https://baram-infotech.github.io/Amigo_Musician/tutorial.html)을 엽니다. 요청 작업이 성공해도 배포가 끝나기까지 시간이 걸립니다.
- **재배포** · 공개한 버전을 다시 올릴 때는 아래 명령을 사용합니다. 문서만 긴급 수정한 경우에는 Publish Musician handbook을 `main`에서 입력값 없이 직접 실행할 수도 있습니다.

```sh
gh workflow run release-guide.yml --ref main -f release_tag=0.2.0-alpha
```

GitHub 웹이나 개인 인증으로 실행한 CLI에서 공개하면 [release.published](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#release) 이벤트가 발생합니다. 나중에 Actions의 기본 `GITHUB_TOKEN`으로 릴리스까지 자동화한다면 [후속 실행 제한](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)이 있으므로 공개 직후 위 재배포 명령도 호출해야 합니다.


#### main의 문서 수정과 오프라인 설명서 동기화

매뉴얼이나 튜토리얼을 수정했다면 `python3 tools/build-guide.py --refresh`로 생성한 HTML과 README를 원문과 함께 커밋하세요. `main`에 문서·예제 변경을 푸시하면 **Publish Musician handbook**이 다음 순서로 실행됩니다.

1. 26개 언어와 튜토리얼을 브라우저로 검사하고 같은 결과물에서 Pages 사이트와 오프라인 ZIP을 만듭니다. Pages는 서명 승인을 기다리지 않고 배포됩니다.
2. 초안을 제외하고 공개 일시가 가장 최근인 릴리스 한 건을 선택합니다. 알파와 베타도 포함합니다. 공개판이 없거나 태그의 제품 버전이 `release.toml`과 다르거나 릴리스가 잠겨 있으면 첨부 파일은 유지합니다.
3. 기존 GPG 서명과 GitHub가 제공하는 모든 패키지의 SHA-256을 대조합니다. ZIP 내부의 경로와 파일 내용이 같으면 압축 시각이 달라도 승인 요청 없이 끝납니다.
4. 내용이 다르면 Actions의 **plan** 요약에서 대상 태그, 문서 커밋, 변경 전후 지문을 확인하고 **Review deployments → release-signing → Approve and deploy**를 한 번 선택합니다. 기존 GPG 키와 암호만 사용합니다. Android 키는 필요하지 않습니다.
5. 승인 뒤 최신 공개판과 첨부 파일, 문서 변경 여부를 다시 확인합니다. 쓰기 권한이 없는 작업에서 서명하고, 별도 작업에서 공개키로 검증한 뒤 `amigo-handbook.zip`, `SHA256SUMS`, `SHA256SUMS.asc`만 교체합니다. 태그와 앱·엔진 패키지, 기존 공개키는 유지합니다.

수동 실행할 때는 `release_tag`를 비우세요. 아래 두 명령 중 목적에 맞는 하나만 실행합니다. 기본값 `pages`는 사이트만 배포하며 기존 릴리스 공개 이벤트도 이 경로를 사용합니다.

```sh
# 사이트와 릴리스에 쓰지 않고 빌드, 브라우저 검사, 기존 서명과 내용 비교까지 실행
gh workflow run musician-guide.yml --ref main -f mode=check
# 승인이 만료되거나 더 새 문서가 올라온 경우 현재 main으로 다시 배포
gh workflow run musician-guide.yml --ref main -f mode=refresh
```

승인용 산출물은 3일간 보관합니다. 서명 오류나 지문 불일치가 발생하면 기존 공개 파일을 먼저 확인하세요. 교체는 여러 번의 API 요청을 사용하므로 전환 중에는 다운로드한 목록과 파일이 잠시 다를 수 있습니다. 업로드와 교체 중 오류가 나면 원상 복구를 시도합니다. 실행 강제 종료나 통신 장애 후 `refresh-…` 파일이 남으면 추가 교체가 차단됩니다. 이때 이전 파일은 `refresh-…-old-원래이름`으로 보관됩니다. 기존 공개키로 서명과 체크섬이 맞는 세 파일을 확인해 원래 이름을 복구하고 잔여 파일을 정리한 뒤 다시 검사하세요.

## 공개 파일 규격과 가져오기

[공개 규격 1 한눈에 보기 / Format index](docs/file-formats.md)에서 파일 식별 방법, 함께 배포할 파일과 예제를 확인하세요.

- [AMM·AMI 파일 규격 / File specification](docs/amm-ami-format.md) — 컨테이너, PCM, 악기·트랙·제어 필드와 최소 예제.
- [AMR 편집 이력 규격 / Score history specification](docs/amr-format.md) — 헤더·zstd 블록, 변경분과 분기 복원, AMM 연결.
- [AML 재생 목록 규격 / Playlist specification](docs/aml-format.md) — JSON 예제, 상대 경로와 폴더 권한.
- [음악 모듈을 AMM으로 변환하기 / Conversion guide](docs/module-conversion.md) — 형식별 가져오기 범위, 매핑 규칙과 재현 한계.

### 편집 기록의 저장과 복원

긴 이력은 편집 256회 또는 변경분 1 MiB를 기준으로 나누어 임시 파일에 zstd로 압축합니다. 32 MiB 캐시는 최근 변경분을 보관하고, 한 가지에서 1,024단계마다 만든 악보 체크포인트는 과거 분기 복원에 사용합니다. 그래프 색인, 현재 악보와 음원, 기록 중인 임시 데이터는 캐시 예산과 별도로 메모리를 사용합니다. 임시 파일을 쓸 수 없으면 상태 표시줄에 알리고 해당 변경분을 메모리에 유지합니다.

AMR 규격 1은 다시 열 때 색인과 선택한 시점에 필요한 블록을 읽습니다. 같은 파일에 저장하면 기존 블록을 재사용하고 새 색인을 확정합니다. 누적된 이전 색인이 커지면 저장할 때 파일을 다시 묶습니다.

## 게임 엔진과 재생 API

Godot 애드온 ZIP, Unity Package Manager용 TGZ, Unreal 프로젝트 플러그인 ZIP으로 AMM 재생 기능을 게임에 추가할 수 있습니다. 엔진별 설치본에는 합성 악기 9개와 영어·한국어 노래방 가사를 담은 〈디스코상어〉 한 곡을 사용하는 [플레이어 데모](engines/Samples/README.md)가 들어갑니다. 중간 네이티브 번들은 데모 없이 만들며, `--stores`를 지정하면 직접 설치와 스토어 준비에 함께 쓸 파일을 엔진별로 하나씩 만듭니다. [엔진별 설치와 재생 API](engines/README.md#기존-게임에-설치)

공개 저장소의 `main`에 [First Light 연습곡](examples/first-light.amm)을 올린 뒤 스토어 설명에 직접 다운로드 주소 `https://github.com/Baram-InfoTech/Amigo_Musician/raw/refs/heads/main/examples/first-light.amm`를 사용합니다. 게시 전 링크와 각 자료의 재배포 조건을 확인합니다. Unity Asset Store에 외부 파일을 다루는 도구로 제출하는 경우 [제출 지침 1.1.g](https://assetstore.unity.com/publishing/submission-guidelines)에 따라 시연용 자료를 포함해야 할 수 있습니다. 링크만으로 심사를 통과할 수 있는지 별도 확인합니다.

공통 Rust 런타임은 `Player::set_voice_policy`, `set_render_mode`, `voice_stats`를 제공합니다. C API의 `amm_set_engine(player, voices, threads)`에서 음수 발음 수는 자동, 0은 무제한, 양수는 고정값입니다. 스레드 수 0은 자동입니다. 스레드가 없는 웹 빌드는 단일 스레드로 동작합니다.

대상 플랫폼 선택과 크로스 컴파일은 [예제 준비와 패키징](engines/README.md#예제-준비와-패키징)을 참고하세요.

## 엔진별 패키징

Rust 의존성 고지 검사는 오프라인으로 동작하므로 먼저 `cargo fetch --locked`를 실행합니다. Linux x86-64 기준으로 C/C++ 도구를 준비하고, Godot에는 CMake, Ninja와 아래 바인딩 소스도 준비합니다.

```bash
cargo fetch --locked
python3 tools/runtime_notices.py --check
python3 tools/prepare-amm-engines.py --list-targets
git clone --depth 1 --branch godot-4.5-stable https://github.com/godotengine/godot-cpp.git build/amm-godot-cpp
```

### 한 엔진만 만들기

다음 명령 중 하나를 고릅니다. 네이티브 중간 ZIP은 `build/amm-engines/`에, 해당 엔진의 설치본은 `dist/`에 생성됩니다. 한 대상에서만 빌드한 결과는 해당 대상에서만 동작합니다.

```bash
make engine-packages ENGINE_TARGETS=linux-x86_64 ENGINE_PREPARE_ARGS="--engine godot"  ENGINE_KIT=build/amm-engines/godot.zip
make engine-packages ENGINE_TARGETS=linux-x86_64 ENGINE_PREPARE_ARGS="--engine unity"  ENGINE_KIT=build/amm-engines/unity.zip
make engine-packages ENGINE_TARGETS=linux-x86_64 ENGINE_PREPARE_ARGS="--engine unreal" ENGINE_KIT=build/amm-engines/unreal.zip
```

- **Godot 4.5 이상** — `amigo-godot-addon-<버전>.zip` 안의 `addons/amm`을 프로젝트에 넣고 에디터를 다시 엽니다. `addons/amm/Samples/DiscoShark.tscn`을 F6으로 재생하고 내보낸 게임에서도 확인합니다.
- **Unity 6** — `com.amigo.audio-<버전>.tgz`를 Package Manager의 **Install package from tarball** 메뉴로 가져옵니다. Samples에서 Disco Shark를 가져와 씬을 실행합니다. 아래 Assets판과 중복 설치하지 마세요.
- **Unreal Engine 5.8** — `AmigoAudio-Unreal-<버전>.zip`을 프로젝트의 `Plugins/`에 풀고 C++ Editor 타깃을 빌드합니다. 플러그인을 활성화하고 `/AmigoAudio/Samples/DiscoShark`을 엽니다. 게임 패키징 시 해당 레벨을 쿠킹 목록에 추가합니다.

기본 설치본에는 [데모 씬, 합성 악기와 악곡](engines/Samples/README.md)이 들어갑니다. 데모를 빼려면 각 명령에 `ENGINE_PACKAGE_ARGS=--runtime-only`를 붙입니다.

### 복수 대상과 스토어용 출력

아래 예시는 Linux x86-64, Windows x64, Android arm64를 한 설치본에 넣습니다. `LLVM_MINGW`는 LLVM-MinGW 설치 루트, `ANDROID_NDK_HOME`은 NDK 루트로 미리 설정하세요. 데스크톱 MSI의 GNU 대상과 엔진용 GNU LLVM 대상은 다릅니다.

```bash
set -e
rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-gnullvm aarch64-linux-android
python3 tools/prepare-amm-engines.py --target linux-x86_64 \
  --target windows-x86_64 --llvm-mingw "${LLVM_MINGW:?}" \
  --target android-arm64 --ndk "${ANDROID_NDK_HOME:?}" \
  --bundle build/amm-engines/combined.zip
python3 tools/package-amm-plugins.py build/amm-engines/combined.zip --output-dir dist/engines
```

`--list-targets`로 대상 목록을 확인합니다. 웹은 Godot·Unity용 Emscripten, Apple 대상은 Mac과 Xcode가 필요합니다. 다른 호스트에서 빌드한 ZIP은 같은 공개 커밋에서 만든 것만 선택하고, 엔진과 대상 조합이 겹치지 않게 위 패키징 명령에 나란히 전달합니다. 각 설치본의 `platforms.txt`와 실제 테스트한 아키텍처를 대조하세요. [대상별 도구와 교차 컴파일](engines/README.md#네이티브-번들-만들기)

스토어와 직접 설치에 공용으로 쓸 경우 Linux 배포 기준에 맞는 sysroot와 llvm-strip을 준비합니다. 다음 명령은 위의 중간 ZIP을 재사용합니다.

```bash
python3 tools/package-amm-plugins.py build/amm-engines/combined.zip \
  --stores --unity-editor "${UNITY_EDITOR:?Unity 실행 파일 경로}" --output-dir dist/engine-store
```

출력은 `AmigoAudio-Godot-<버전>.zip`, `AmigoAudio-<버전>.unitypackage`, `AmigoAudio-Fab-<버전>.zip`입니다. Unity 에디터와 사용 가능한 라이선스가 없으면 `--unity-editor` 옵션과 경로를 함께 생략해 `AmigoAudio-Unity-Assets-<버전>.zip`을 만듭니다. 스토어 등록은 수행하지 않습니다. 아래 GitHub 예시는 일반 설치본을 사용합니다. 공용판을 선택하면 엔진 파일명 세 개를 바꾸세요.

## 배포 후보 검증

- `python3 tools/public_source.py /tmp/amigo-source.zip`은 현재 커밋에서 허용한 미디어만 포함한 독립 소스 ZIP을 만든다. 기존 Git 이력은 포함되지 않는다.
- `python3 tools/build-guide.py --output build/preview`는 미리 보기용이다. 게시용 `--publish`는 공개 연락처와 검토가 끝난 개인정보 처리방침을 요구한다. 조직 사이트 관리자는 `--organization-robots /tmp/amigo-robots.txt`로 프로젝트 경로용 규칙을 생성해 루트 정책과 조정한다.
- `bash tools/steamrt4-docker.sh build`로 만든 같은 버전의 x86-64 디포를 `bash tools/package-deb.sh --from-steamrt4 디포경로`에 지정하면 Debian 패키지에서 호스트 GLIBC 의존성을 낮출 수 있다. 공개 문의 주소를 두 단계에 동일하게 설정한다. patchelf로 전용 라이브러리 검색 경로를 제거하며 시스템 libopenmpt에 의존한다. 실제 지원 하한은 최종 패키지의 Depends와 설치 시험으로 확인한다.
- Linux 엔진 키트는 Rust 링크용 CC와 별도로 `tools/prepare-amm-engines.py --linux-cxx`에 대상 sysroot를 지정한 C++ 컴파일러 래퍼를 줄 수 있다. `tools/package-amm-plugins.py --stores`는 Unreal 정적 라이브러리의 배포 복사본에 llvm-strip을 사용한다. Linux 바이너리가 GLIBC 2.31을 넘게 요구하거나 개인 빌드 경로가 검출되면 중단한다. Unity의 Linux 런타임은 `tools/check-unity-package.py`로 2.28 기준도 검사한다.

## 오프라인 설명서 배포

README의 [전체 ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)은 공개 저장소의 `main`을 따릅니다. 문서와 예제가 해당 브랜치에 올라간 뒤에만 ZIP에 포함됩니다. 이미지와 문서 사이의 링크는 압축을 푼 뒤에도 열리도록 상대 경로를 유지합니다.

설명서만 따로 제공하려면 비어 있는 전용 출력 폴더에 사이트를 빌드하고 그 내용만 묶습니다. 저장소 루트에서 실행하세요.

```sh
python3 tools/build-guide.py --output build/musician-guide
(cd build && python3 -m zipfile -c amigo-handbook.zip musician-guide)
python3 -m zipfile -t build/amigo-handbook.zip
```

압축을 풀고 네트워크를 끈 상태에서 `musician-guide/index.html`을 열어 영상 재생, 예제 받기, 튜토리얼 이동을 확인하세요. 릴리스에 `amigo-handbook.zip`을 같은 이름으로 계속 첨부하는 경우에만 README 생성기에 `https://github.com/Baram-InfoTech/Amigo_Musician/releases/latest/download/amigo-handbook.zip`을 추가합니다.

## 서명과 GitHub 릴리스

GitHub 릴리스 본문 상단에 다음 크레딧을 넣고 미리보기에서 링크를 확인하세요.

> 선택형 로컬 작곡 / Optional local composition with [ACE Music](https://acemusic.ai) V1 Flash. 모델은 이용 조건에 동의한 뒤 별도로 내려받습니다. Models are downloaded separately after consent.

### 태그 푸시부터 승인과 초안까지

공식 저장소의 [태그 요청](.github/workflows/release-tag.yml)이 [릴리스 준비](.github/workflows/release-draft.yml)를 `main`에서 시작합니다. 태그·빌드·서명·초안은 권한을 나눠 실행합니다. 서명 승인과 최종 공개는 별도의 결정입니다.

**처음 한 번 하는 설정**

1. GitHub의 **Settings → Environments → release-signing**에서 승인자를 `Baram-InfoTech` 한 명으로 지정합니다. 배포 대상은 브랜치 `main`만 허용하고 관리자의 보호 규칙 우회도 끕니다. 혼자 운영할 때는 본인 실행 승인 금지를 끕니다. 운영자가 늘면 별도 승인자를 지정하고 등록 스크립트의 확인 조건도 함께 조정하세요.
2. 무서명 빌드 작업은 저장소 Secret 두 개를 직접 읽습니다. 앱 빌드 중 DEB 작업만 `AMIGO_PUBLISH_EMAIL` 값을 받습니다. `AMIGO_SUPPORT_EMAIL`은 각 앱과 설명서에 사용합니다. 서명용 값은 반드시 `release-signing`의 **Environment secrets**에만 등록합니다. 등록하면 GitHub가 키와 암호를 보관하고 승인된 작업에서 둘 다 사용할 수 있으므로, 승인 전 해당 커밋의 워크플로와 서명 코드를 검토하세요. 암호나 키를 소스, 로그, 채팅에 붙이지 마세요.
3. 신뢰할 수 있는 관리 PC에서 공식 저장소 루트를 열고 다음을 실행합니다. [등록 도구](tools/ci/register-signing.sh)는 계정과 환경을 조회하고 `YES`를 입력한 경우에만 진행합니다. PKCS12의 `amigo` 별칭, 키와 저장소의 동일한 암호, [고정한 지문](tools/release_sign.py)에 해당하는 GPG 비밀키와 암호가 필요합니다. 네 값은 순서대로 갱신하므로 전송 도중 실패하면 모두 다시 등록합니다.

```bash
gh api user --jq .login
gh repo view --json nameWithOwner --jq .nameWithOwner
bash tools/ci/register-signing.sh /path/to/amigo-android-release.p12
```

`ANDROID_KEYSTORE_BASE64`는 줄바꿈 없는 PKCS12 Base64, `ANDROID_STORE_PASSWORD`는 저장소 암호, `GPG_PRIVATE_KEY`는 ASCII armor 형식의 릴리스 전용 비밀키, `GPG_PASSPHRASE`는 그 암호입니다. PC의 다른 개인 키를 함께 내보내지 마세요. 인증서 교체 시 새 지문과 기존 설치본의 업데이트 가능 여부를 먼저 확인하세요.

**전체 빌드와 러너 배정 실패 자동 재시도**

[전체 빌드](.github/workflows/release-build.yml)는 직접 실행하거나 릴리스 준비에서 호출합니다. 상위 실행이 `main`의 [무서명 빌드](.github/workflows/package-worker.yml)를 GitHub Actions 봇으로 시작합니다. **Amigo workers** 뒤의 숫자가 상위 실행 번호입니다. 하위 빌드는 동일한 커밋에서 앱과 엔진을 빌드합니다. 실행 번호와 커밋이 일치하지 않으면 중단합니다.

- 하위 실행에서 러너를 배정받지 못해 취소된 작업만 있을 때 상위 실행은 계속 진행 상태를 유지합니다. 실제 실행 단계가 없고 GitHub가 호스팅 러너 미배정을 명시한 경우만 해당합니다. 컴파일 오류나 사용자 취소, 다른 원인이 섞인 실패는 재시도하지 않습니다.
- 첫 실행을 포함해 최대 5차까지 허용합니다. 1~4차 실패 후 각각 30·60·90·120초를 기다립니다. 성공한 작업은 재사용하고 미배정 작업과 그 결과가 필요한 작업만 다시 실행합니다. 대기 중 이미 새 차수가 시작되면 중복 요청하지 않습니다. 중단하려면 상위 실행을 취소합니다.
- **Summary** 에서 하위 실행 링크와 재시도 내역을 확인합니다. 중간 실패는 하위 실행 이력에 남습니다. 상위 실행은 하위 빌드가 성공한 뒤 해당 실행의 패키지만 내려받아 검증합니다. 서명은 동일한 실행의 파일을 내려받아 검증 때의 체크섬과 대조하며 기존 승인이 필요합니다.
- 별도 [재시도 워크플로](.github/workflows/runner-retry.yml)는 Apple 단독 실행 등의 배정 실패를 처리합니다. 하위 빌드의 재시도는 상위 실행만 요청합니다. 서명·초안과 Pages·PPA 배포는 재시도하지 않습니다.

**Actions → Retry unassigned Amigo builds → Run workflow** 에서 과거 실행 번호를 지정하면 처음 5개 차수의 판단을 읽기 전용으로 재현합니다. 수동 실행에서는 쓰기 작업이 생략됩니다.

~~~bash
gh workflow run runner-retry.yml --ref main -f run_id=51615547714
~~~

**빌드 원본 로그 검사**

상위 빌드와 각 차수의 하위 앱·엔진 빌드, 릴리스 준비, Apple 단독 빌드, Launchpad PPA, 매뉴얼, README 워크플로가 끝나면 [Audit Amigo build logs](.github/workflows/build-log-audit.yml)가 자동 실행됩니다. 실패하거나 취소된 실행도 검사합니다. 상위 실행은 봇이 시작한 하위 빌드의 차수별 검사를 직접 요청합니다. 재시도된 차수는 다음 차수가 시작될 때, 마지막 차수는 하위 빌드가 끝날 때 요청합니다. 서명 승인 대기가 있는 상위 워크플로 자체는 전체 실행이 끝난 다음에 검사합니다.

1. **Actions → Audit Amigo build logs** 에서 원래 실행 번호가 붙은 검사를 엽니다.
2. **Summary** 에서 경고와 오류의 종류, 건수, 첫 발생 시각(UTC)을 확인합니다. 작업 링크를 열고 해당 시각을 찾으세요. 행 번호는 원본 작업 로그 전체를 기준으로 합니다.
3. 러너를 배정받지 못한 작업만 취소됐다면 자동 검사는 최대 5분 동안 다음 차수를 확인합니다. 같은 실행 번호와 커밋에서 GitHub Actions 봇이 다음 차수를 시작하면 **중간 검사** 로 표시합니다. 미배정 작업마다 경고와 다음 차수 링크를 남기고, 로그가 없는 작업을 조회 실패로 중복 집계하지 않습니다. 중간 검사는 성공으로 끝나며 최종 차수에서 재사용한 작업까지 다시 검사합니다.
4. 재시도 한도를 소진하거나 자동 재시도가 확인되지 않으면 해당 차수의 실패를 그대로 보고합니다. 직접 취소한 실행, 컴파일 실패, 최종 로그 오류나 조회 실패도 검사 실패로 남습니다. 이 검사는 원래 빌드의 결론이나 GitHub 자체 알림 설정을 변경하지 않습니다.

이전 실행을 다시 검사하려면 **Run workflow** 에 실행 번호와 선택 사항인 재시도 차수를 입력합니다. 수동 검사는 다음 차수를 기다리지 않고 이미 기록된 자동 재시도만 인정합니다. 아래 예시는 같은 검사를 GitHub CLI로 요청합니다.

~~~bash
gh workflow run build-log-audit.yml --ref main -f run_id=51607853584 -f attempt=2
~~~

검사기는 지정한 차수의 작업별 원본 로그에서 알려진 진단 문구를 찾습니다. 같은 원인이 여러 줄에 나타나면 진단 행 수로 표시하며, GitHub의 자체 주석 수와 다를 수 있습니다. 건너뛴 작업은 집계하지 않습니다. 로그가 만료되거나 조회되지 않으면 불완전한 검사로 표시합니다. 검사에는 Actions·Checks·소스 읽기 권한만 사용하며, 원본 로그 본문과 다운로드 URL을 보고서에 복사하지 않습니다.

**실행과 검토**

- 무서명 시험은 `gh workflow run release-draft.yml --ref main`으로 실행합니다. 입력을 모두 비우면 [공통 빌드](.github/workflows/release-build.yml)와 검증까지만 수행합니다.
- 다음 릴리스는 앱과 플러그인의 공통 버전을 먼저 확정하고 `main`에 반영합니다. 제품 버전과 일치하는 새 태그를 해당 `main` 커밋에 붙여 하나씩 직접 푸시하세요. `X.Y.Z`와 `vX.Y.Z`는 정식판이며 `-alpha`, `-beta`, `-rc` 및 `-rc.1` 같은 번호 접미사는 프리릴리스입니다. 이미 공개한 태그를 재사용하지 않습니다.

```bash
# 예시. 다음 알파 버전을 공개 준비할 때만 실행합니다.
v=$(python3 tools/release_version.py check)
tag="${v}-alpha"
git fetch origin main
test "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" &&
  git tag -a "$tag" -m "Amigo Suite $tag" &&
  git push origin "refs/tags/$tag"
```

- [Apple 런타임 빌드](.github/workflows/amm-apple.yml)는 같은 커밋으로 macOS·iOS·tvOS·visionOS 번들을 만듭니다. `plugins` 작업은 기존 13개 대상과 Apple 4개 대상을 모아 엔진별로 한 번씩 패키징합니다. `verify`가 각 패키지의 대상 목록과 실제 파일, 기기·시뮬레이터 구성을 검사합니다. 배포 파일 수는 그대로입니다.
- Actions의 **Prepare Amigo release** 실행에서 커밋과 `verify` 요약의 12개 파일을 확인하고 **Review deployments → release-signing → Approve and deploy**를 선택하세요. 승인 대기 중 패키지 보관 기간은 3일입니다. 만료되면 새 빌드로 다시 검토합니다. 태그와 커밋 불일치, 이미 있는 릴리스, 파일 변경, 키 누락 또는 인증서 불일치 시 중단합니다.
- APK에 정식 서명을 적용하고 12개 최종 파일의 `SHA256SUMS`에 GPG 서명합니다. Windows Authenticode, APT·Flatpak 저장소 서명은 포함하지 않습니다. 공개 저장소의 Actions 아티팩트는 로그인한 읽기 권한자도 내려받을 수 있습니다. 서명본은 작업 간 전달에 2일간 보관합니다.
- 공개키로 검증한 앱 8개, 플러그인 3개, 오프라인 설명서, 체크섬·서명·공개키까지 15개 파일을 초안에 첨부하고 서버의 크기와 SHA-256을 대조합니다. [기본 안내](tools/ci/release-notes.md)와 자동 생성된 변경 내역을 검토하고 설치·업데이트를 확인한 뒤 사람이 **Publish release**를 누르면 Pages가 갱신됩니다.
- 같은 태그에서 일시적으로 실패하면 해당 실행의 **Re-run all jobs**를 사용하세요. 일부 파일만 붙은 초안은 자동으로 덮어쓰지 않습니다. 기존 초안을 검토하고 누락된 파일과 체크섬을 확인하기 전에는 공개하지 마세요. 태그를 다른 커밋으로 강제 이동하지 마세요.

아래는 자동화 대신 직접 작업할 때의 절차입니다. 태그를 푸시하면 자동 빌드도 시작하므로 수동 배포 시에는 해당 실행을 취소하고 초안을 중복 생성하지 마세요.


### Windows 서명 순서

현재 [MSI 제작 스크립트](tools/package-msi.sh)에는 자동 서명 단계가 없습니다. 서명 담당자가 패키징 중간 단계에 참여할 수 있도록 별도 빌드 절차를 준비하세요. 완성된 MSI에만 서명하면 설치되는 EXE와 포터블 프로그램은 서명되지 않습니다.

1. 스테이징 폴더에서 네 EXE와 `libopenmpt.dll`의 strip 작업이 끝난 뒤, `wixl` 실행 전에 배포 권한을 확인한 바이너리들을 회사 인증서로 서명하고 확인합니다. 스크립트가 종료되면 임시 폴더는 사라집니다.
2. 서명한 파일로 MSI를 조립하고 `installer-ui.py` 처리를 마칩니다. 이후 MSI 자체에 서명합니다. 포터블 ZIP에는 같은 서명된 바이너리가 들어갔는지 압축을 풀어 확인합니다.
3. [Windows SDK SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool) 사용 예입니다. Windows 인증서 저장소에 키가 연결된 경우에만 해당하며, 클라우드 서명은 제공자의 키 연결 방식을 따릅니다. 대상 파일마다 반복하고 인증서 주체와 타임스탬프를 확인합니다.

```powershell
signtool sign /sha1 $env:CERT_THUMBPRINT /fd SHA256 /tr $env:TIMESTAMP_URL /td SHA256 $file
if ($LASTEXITCODE -ne 0) { throw "Signing failed" }
signtool verify /pa /v $file
if ($LASTEXITCODE -ne 0) { throw "Verification failed" }
```

### 최종 파일과 체크섬

- Windows는 설치·제거와 포터블 실행을 각각 확인합니다. Android는 `apksigner verify --verbose --print-certs 파일.apk`로 배포 인증서 지문을 대조하고 신규 설치와 업데이트를 확인합니다. `-local.apk`, `-unsigned.apk`, AAB, 서명키는 올리지 않습니다.
- Linux 설치본은 깨끗한 환경에서 설치하고 엔진 플러그인은 새 프로젝트에서 데모와 내보내기를 시험합니다. 아래의 체크섬 서명은 다운로드 파일을 검증하기 위한 것입니다. Windows 코드 서명, Android 앱 서명, APT·Flatpak 저장소 서명과 구분합니다.
- 모든 서명과 압축을 마친 **최종 파일만** 저장소 밖의 빈 폴더에 모읍니다. 아래 예시는 앱 8개, 엔진 3개와 오프라인 설명서입니다. 파일을 바꾸면 체크섬과 서명도 다시 만듭니다. GPG 공개키와 지문은 사용자가 대조할 수 있게 별도 신뢰 경로에도 게시합니다.

아래 명령은 **공개 저장소에 소스를 커밋한 뒤**, 공개 저장소 루트의 같은 Bash 세션에서 단계별로 실행합니다. `ASSET_DIR`에는 최종 파일 폴더의 절대 경로를, `SIGNING_KEY`에는 서명할 GPG 키 지문을 설정합니다.

```bash
set -euo pipefail
repo=Baram-InfoTech/Amigo_Musician
v=$(python3 tools/release_version.py check)
tag="v$v"
rev=$(git rev-parse HEAD)
assets=(
  "amigo-suite_${v}-1_amd64.deb"
  "amigo-suite-$v-x86_64.flatpak"
  "Amigo-Musician-$v-x86_64.AppImage"
  "Amigo-Player-$v-x86_64.AppImage"
  "Amigo-Instrument-$v-x86_64.AppImage"
  "amigo-suite-$v-x64.msi"
  "amigo-suite-$v-windows-x64-portable.zip"
  "amigo-suite-$v-release.apk"
  "amigo-godot-addon-$v.zip"
  "com.amigo.audio-$v.tgz"
  "AmigoAudio-Unreal-$v.zip"
  "amigo-handbook.zip"
)
(
  cd "${ASSET_DIR:?}"
  for f in "${assets[@]}"; do test -s "$f" && test ! -L "$f" || exit 1; done
  gpg --armor --export "${SIGNING_KEY:?}" > amigo-release-public.asc
  sha256sum -- "${assets[@]}" > SHA256SUMS
  gpg --local-user "${SIGNING_KEY:?}" --armor --detach-sign --output SHA256SUMS.asc SHA256SUMS
  gpg --verify SHA256SUMS.asc SHA256SUMS
  sha256sum -c SHA256SUMS
)
```

### 초안 작성과 공개

아래부터 원격 저장소가 변경됩니다. 소스와 태그를 공개할 승인을 받은 뒤에만 진행하세요. 릴리스 초안과 달리 공개 저장소에 푸시한 태그와 소스는 즉시 보일 수 있습니다. GitHub 쓰기 권한이 필요합니다.

1. 공개 저장소의 `main`에 반영된 커밋이 빌드에 사용한 해시와 같은지 확인합니다. Git 태그 서명용 키를 설정하고 릴리스 노트에 플랫폼, 엔진별 지원 대상, 설치 방법, 변경점, 알려진 제한, 서명 확인 방법과 [음원 고지](MUSIC.md)를 적습니다.
2. 웹에서는 [Releases](https://github.com/Baram-InfoTech/Amigo_Musician/releases)에서 **Draft a new release**를 누르고 해당 태그를 선택합니다. 파일과 체크섬, 서명을 첨부하고 **Save draft**로 보관합니다. CLI를 쓸 때는 다음 명령을 사용합니다. 이미 올바른 서명 태그가 있으면 다시 만들지 마세요.

```bash
gh auth status
git remote get-url origin
git fetch origin main
test "$(git rev-parse origin/main)" = "$rev"
test -z "$(git status --porcelain)"
git tag -s "$tag" "$rev" -m "Amigo Suite $v"
git tag -v "$tag"
git push origin "refs/tags/$tag"
gh release create "$tag" --repo "$repo" --verify-tag --draft \
  --title "Amigo Suite $v" --notes-file "${RELEASE_NOTES:?릴리스 노트 경로}"
(
  cd "$ASSET_DIR"
  gh release upload "$tag" --repo "$repo" "${assets[@]}" SHA256SUMS SHA256SUMS.asc amigo-release-public.asc
)
gh release view "$tag" --repo "$repo" --json tagName,isDraft,assets,url
```

3. 초안에서 파일명, 개수와 크기를 확인합니다. 새 폴더에 내려받아 아래 명령으로 서명과 해시를 다시 검증합니다. 일반 다운로드 사용자는 신뢰할 수 있는 공개키를 먼저 가져오고 지문을 확인합니다.

```bash
verify=$(mktemp -d)
gh release download "$tag" --repo "$repo" --dir "$verify"
(cd "$verify" && gpg --verify SHA256SUMS.asc SHA256SUMS && sha256sum -c SHA256SUMS)
```

4. 최종 승인 후에만 웹의 **Publish release** 또는 다음 명령으로 공개합니다. 불변 릴리스를 사용하는 경우 공개 후에는 자산을 교체할 수 없으므로 초안에서 모든 검증을 마칩니다.

```bash
gh release edit "$tag" --repo "$repo" --draft=false
```

GitHub는 태그에 해당하는 소스 ZIP과 tar.gz를 자동 제공합니다. 별도의 소스 ZIP, 전체 `dist/`, SDK, 디포 폴더, 중간 네이티브 ZIP은 첨부하지 않습니다. 릴리스당 파일은 최대 1,000개이며 각 파일은 2 GiB 미만이어야 합니다. [GitHub 릴리스 개요](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) · [릴리스 관리](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository) · [CLI 초안](https://cli.github.com/manual/gh_release_create) · [업로드](https://cli.github.com/manual/gh_release_upload) · [공개](https://cli.github.com/manual/gh_release_edit)
