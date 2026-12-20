# 아미고 제품군 버전 정책

아미고 뮤지션, 플레이어, 인스트루먼트와 Godot·Unity·Unreal 재생 플러그인은 같은 공개 버전을 사용한다. 최초 공개 버전은 **0.1.0**이다. 현재 번호와 플랫폼 빌드 번호는 저장소 루트의 [release.toml](../release.toml)에서 확인할 수 있다.

최초 공개 태그 `0.1.0-alpha`의 제품 버전은 `0.1.0`이며 Android `versionCode`와 Unreal `Version`은 모두 1이다. 이 기준으로 초기화한 뒤에는 일반 릴리스 규칙을 따른다. 공개 버전을 이전 번호로 되돌려도 공통 빌드 번호는 한 번 증가한다. [파일 규격](file-formats.md)의 번호와 별도 발행한 악기 모음의 이름은 제품 버전 동기화 대상에서 제외한다.

## 머지 한 번에 공통 버전 하나 / One version per merge

아미고 뮤지션·플레이어·인스트루먼트, MCP 서버, 재생 런타임 및 모든 엔진 플러그인은 변경 여부와 관계없이 **동일한 공개 버전**을 사용한다. `main`에 반영할 전체 변경을 한 번에 평가한다. 커밋 수, 수정한 앱 수, 패키지 수와 새 기능의 크기는 증가 횟수에 영향을 주지 않는다.

기준은 **새 프로그램이 기존 AMI·AMM·AML 파일을 그대로 읽을 수 있는지**다. 예를 들어 현재 버전이 `2.7.9`라면 다음과 같이 계산한다.

| 우선순위 | 저장 형식에 미치는 영향                             | 다음 버전 |
| -------- | --------------------------------------------------- | --------- |
| 1        | 하나라도 기존 파일을 읽으려면 마이그레이션이 필요함 | `3.0.0`   |
| 2        | 항목만 추가되고 기존 파일을 그대로 읽을 수 있음     | `2.8.0`   |
| 3        | 세 형식에 변화가 없거나 AMR만 변경함                | `2.7.10`  |

가장 높은 등급만 한 번 적용한다. 메이저가 오르면 마이너와 패치를, 마이너가 오르면 패치를 0으로 초기화한다. AMR은 선택적 편집 이력이다. AMR 자체에 변환이 필요해도 다른 세 형식의 등급에는 영향을 주지 않는다.

- 새 단축키·악기 UI·엔진 기능·성능 개선, 음원이나 예제 곡의 내용 교체는 저장 형식이 같으면 **패치**다.
- AMI와 AMM에 각각 생략 가능한 필드를 추가하고 기존 파일에서 기본값을 사용하면 **마이너**다. 같은 머지에서 AML에도 필드를 추가해도 한 번만 오른다.
- 기존 AMM의 박 단위를 바꿔 파일 변환이 필요하면 **메이저**다. 함께 들어간 AMI의 추가 필드는 별도 증가를 만들지 않는다.

**English.** Every app, plugin and runtime shares one version, even if unchanged. For each merge into main, apply the highest impact once. Required migration of any existing AMI, AMM or AML takes a major bump. Additions that still allow old files to load take a minor bump. Otherwise bump the patch. AMR never raises the impact. Reset lower components to zero. An explicit release version overrides this calculation.

## 머지 준비 / Preparing a merge

머지할 작업 브랜치에서 대상 브랜치와의 차이를 검토한다. 변경 유형은 구현자가 저장·판독 코드와 기존 파일 검사 결과를 보고 지정한다. 파일명이나 코드 변경량만으로 판독 호환성을 추정하지 않는다. 도구가 대상 브랜치의 `release.toml`에서 기준 번호를 읽어 등급과 다음 번호를 계산하고 모든 매니페스트를 함께 갱신한다.

다음은 서로 다른 머지의 예다. 한 번에 해당하는 명령만 선택한다.

```sh
# 저장 형식 변화가 없는 작업. 미리보기는 파일을 쓰지 않는다.
make version-plan
make version-next

# AMI와 AMM 확장. AMR 변경은 생략해도 같다.
make version-next ADDED="AMI AMM" MIGRATION=AMR

# AML 마이그레이션이 우선한다.
make version-next ADDED=AMI MIGRATION=AML

# 특별한 사유로 공개 번호를 직접 정한다.
make version-next RELEASE_VERSION=1.5.0
```

- `version-plan`과 `version-next`는 같은 인자를 받는다. 기본 기준은 로컬 `main`이다. 다른 기준이 필요하면 `VERSION_BASE=origin/main`처럼 이미 확인한 Git 참조를 지정한다.
- 매번 **머지 전체의 변경 유형**을 전달한다. 대상이 그대로면 같은 명령을 반복해도 버전과 빌드 번호가 누적되지 않는다. 대상이 바뀌면 최신 기준으로 다시 검토한다.
- `make version-check`를 실행하고 기준 파일, 앱·엔진 매니페스트, Cargo.lock을 함께 커밋한다. 머지 후 같은 배포본을 빌드할 때는 `version-next`를 다시 실행하지 않는다.
- `make version-sync`는 현재 `release.toml`의 공개 버전과 빌드 번호를 각 구성 요소에 복원한다. 개별 매니페스트만 수정해도 제품군 버전이 올라가지 않는다. 배포용 소스 사본에서도 동기화와 검사는 Git 없이 동작한다.
- Git 기준 없이 명시적으로 지정하려면 `python3 tools/release_version.py sync --set X.Y.Z`를 쓴다. 수동 지정은 낮은 버전도 허용하므로 기존 설치본과의 업데이트 순서를 확인한다. 동일한 번호를 다시 지정할 때 빌드 번호는 유지된다.

**English.** Declare the affected formats with `ADDED` or `MIGRATION` after reviewing the full merge. Use `make version-plan` to preview and `make version-next` to apply. Both use the target branch (default `main`) as their base. Use `RELEASE_VERSION=X.Y.Z` for a manual override. Commit the synchronized manifests. Packaging uses the recorded release and never bumps it again.

## 빌드 및 배포 파일

세 Cargo 패키지, Android의 `versionName`, Unity 패키지의 `version`, Unreal 플러그인의 `VersionName`과 Cargo.lock의 워크스페이스 패키지에 같은 버전을 기록한다. Android의 `versionCode`와 Unreal의 `Version`에는 공통 빌드 번호를 쓴다. 공개 버전이 바뀌면 기준 빌드 번호에서 한 번만 증가한다. 도구는 기준 파일부터 반영하므로 중단되면 `make version-sync`로 나머지 파일을 복구할 수 있다.

| 산출물              | 공개 버전을 확인할 위치                                 |
| ------------------- | ------------------------------------------------------- |
| Linux DEB           | 파일명과 Debian 제어 정보의 `Version` (`X.Y.Z-1`)       |
| Flatpak             | 파일명과 번들 메타데이터의 `[X-Amigo]` 그룹 `version`   |
| Windows MSI 및 EXE  | MSI의 `ProductVersion`과 MCP 포함 EXE 4개의 버전 리소스 |
| Android APK         | 파일명 및 매니페스트의 `versionName`, `versionCode`     |
| Godot 애드온 ZIP    | 파일명과 압축 안의 `addons/amm/VERSION`                 |
| Unity UPM 패키지    | 파일명과 압축 안의 `package/package.json`               |
| Unreal 플러그인 ZIP | 파일명과 압축 안의 `AmigoAudio/AmigoAudio.uplugin`      |

데스크톱 패키지는 MCP 서버와 스킬, [연결 안내](ai-integration.md)를 포함한다. Windows 포터블 ZIP은 MSI에서 추출한 설치 트리로 만든다. 설치 이후 MCP 클라이언트 등록은 사용자 선택이다.

앱 패키징 진입점은 `make deb`, `make flatpak`, `make msi`, `make apk`이며, `make packages`로 네 가지를 함께 만든다. 각 패키저는 먼저 동기화한 뒤 요청한 대상만 빌드한다. 긴 빌드 도중 릴리스 번호가 바뀌면 결과물을 배포 디렉터리에 쓰기 전에 중단한다. 앱과 엔진 세 가지를 한 번에 패키징하려면 **`make release`** 명령을 실행한다.

게임 엔진용 네이티브 라이브러리는 먼저 `tools/prepare-amm-engines.py`로 필요한 대상별로 컴파일한다. `--pack-only`는 현재 릴리스로 빌드에 성공한 대상만 묶는다. `tools/package-amm-plugins.py`는 각 입력 번들의 릴리스 표식과 런타임 매니페스트를 검사한 다음 엔진별 설치 파일을 만든다. 엔진 세 종류만 만들 때는 `make engine-packages`를 사용한다. 기본 엔진 대상은 빌드 호스트다. 여러 플랫폼을 포함하려면 다음처럼 대상 목록을 지정한다. 각 대상의 컴파일러와 SDK 준비 방법은 [엔진 패키징 안내](../engines/README.md)에 있다.

```sh
make release ENGINE_TARGETS="linux-x86_64 android-arm64" ENGINE_PREPARE_ARGS='--ndk /opt/android-ndk'
```

새 앱이나 플러그인을 제품군에 편입할 때는 해당 매니페스트를 `tools/release_version.py`의 동기화 대상에 추가하고 패키저가 빌드 전에 같은 동기화를 호출하도록 한다.

## 배포 및 기술지원 연락처 / Publishing and support contacts

- `AMIGO_PUBLISH_EMAIL`은 DEB와 PPA의 `Maintainer`, PPA의 변경 이력과 `Changed-By`에 쓰는 배포 담당자 주소다. Launchpad 서명 키의 이메일과 일치시킨다.
- `AMIGO_SUPPORT_EMAIL`은 앱 정보, 매뉴얼, 개인정보 처리방침과 Flatpak AppStream의 `update_contact`에 쓰는 기술지원 주소다. 소스에서 바로 실행하면 설정하지 않은 주소는 생략된다.
- DEB와 PPA는 두 주소가 모두 필요하다. 배포 환경이나 GitHub Actions의 저장소 Secret으로 제공한다. 두 주소는 공개되는 소스 패키지, 메타데이터 또는 실행 파일에서 열람할 수 있다. 웹에서 클릭 후 표시하는 방식은 단순 평문 수집만 줄인다.
- 공개 저장소를 새로 만들 때는 검증한 커밋을 `git archive <commit>`으로 내보내 새 이력으로 시작한다. 이전 비공개 이력과 기존 패키지에도 과거 연락처가 있을 수 있다.

Set `AMIGO_PUBLISH_EMAIL` for the Debian maintainer and PPA changelog and `Changed-By` fields. Match the email on the Launchpad signing key. Set `AMIGO_SUPPORT_EMAIL` for About, the handbook, privacy notices and Flatpak AppStream. Both addresses are required for DEB and PPA builds. Supply them via the release environment or GitHub Actions repository secrets. Recipients can recover contacts from published artifacts. Start the new public repository from an audited Git archive to keep historical contacts out of its commit history.

## GitHub Pages 검색 정책 / Search crawler policy

매뉴얼 빌드는 [robots.txt](guide/robots.txt)를 배포 디렉터리 최상위에 복사한다. Google, Bing, 네이버, DuckDuckGo, Qwant, Mojeek, Baidu, Yandex의 검색 크롤러는 페이지와 표시 자원을 읽을 수 있다. 샘플 다운로드는 크롤링 대상에서 제외하며 방문자는 계속 이용할 수 있다. 그 외 봇에는 전체 수집 거부를 요청한다.

프로젝트 전용 도메인을 루트에서 서비스하면 이 파일이 바로 적용된다. 기본 프로젝트 Pages 주소를 쓰면 크롤러는 조직 도메인의 **루트** `https://baram-infotech.github.io/robots.txt`를 조회한다. 조직 Pages 저장소에서 아래 명령의 출력을 기존 루트 정책에 병합한다. 같은 사용자 에이전트 그룹에 기존 규칙이 있으면 함께 검토하고, 다른 사이트에서 사용하던 경로 규칙을 보존한다. 저장소 이름과 대소문자는 배포 URL과 일치해야 한다.

```sh
sed 's|: /|: /Amigo_Musician/|' docs/guide/robots.txt
```

Publish the supplied file at the origin root on a dedicated domain. For project Pages, merge the path-prefixed rules above into the organization site's root policy. A project subdirectory cannot set its own effective robots.txt. These directives guide cooperative crawlers. They neither authenticate clients nor enforce access control. [Google](https://developers.google.com/crawling/docs/robots-txt/robots-txt-spec) · [Naver](https://searchadvisor.naver.com/guide/seo-basic-robots) · [Bing](https://blogs.bing.com/webmaster/2022/4/Announcing-user-agent-change-for-Bing-crawler-bingbot/)

## 파일 규격과 릴리스 번호

AMM·AMI·AML·AMR은 모두 [규격 1](file-formats.md)만 읽고 쓴다. AMI·AMM의 중복 음원 참조(`pcm_ref`)는 규격 1 안에서 추가한 선택 필드다. 개별 음원의 MP3 내보내기는 별도 파일을 만들며 저장 규격에 영향을 주지 않는다. 앱을 업데이트해도 파일 규격 번호는 자동으로 오르지 않는다. 통신 규약과 ABI, 엔진·SDK 및 외부 의존성 버전은 독립적으로 관리한다.
