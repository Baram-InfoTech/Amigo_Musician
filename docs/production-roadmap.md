# 뮤지션 제작 기능과 검증 범위

[사용법](playing.md#믹서와-곡선-편집) · [AMM과 AMI](amm-ami-format.md) · [AMR](amr-format.md)

## 구현 순서와 확인 방법

1. 기록 모드의 **패턴**에서 음표가 있는 셀을 등록하고 빈 셀에 연결한다. 어느 쪽 음표를 수정해도 다른 쪽의 상대 위치가 유지된다. 앞의 쉼과 다음 셀까지 이어진 음표를 포함해 실행 취소와 AMM 재열기를 검사한다. 한 편집에서 같은 구절의 여러 위치를 서로 다르게 바꾸면 해당 구절의 연결을 풀고 각자의 음표를 남긴다. 복사본과 곡 제어는 독립적으로 편집한다.
2. **믹서 → 마스터**에서 통합 음량과 트루 피크를 분석한다. 48 kHz 스테레오, 1 kHz, 진폭 0.1의 4초 시험음에서 −19.95 LUFS와 −20.0 dBTP를 얻었다. 같은 신호의 FFmpeg 결과는 −20.0 LUFS와 −20.0 dBTP였다. 스펙트럼은 실시간 출력 파형의 최근 2048개 값을 사용한다.
3. 채널마다 **센드 A–D**로 신호를 보내고 D에서는 악기 샘플을 잔향용 임펄스 응답으로 선택할 수 있다. 별도의 응답 음원을 번들로 넣지 않는다. 256프레임 블록을 가로지르는 신호와 직접 곱해 더한 결과를 비교한다. 추가 효과 도착점은 기본 효과와 같은 박 시계로 보간한다. 그룹, 리턴 A–D, 마스터에서도 같은 곡선을 사용한다.
4. **파형 처리**의 길이와 음높이를 독립적으로 조정한다. 스테레오의 두 채널에서 같은 경계를 사용한다. 440 Hz 시험음의 길이, 한 옥타브 위아래 변환, 좌우 반대 위상과 마지막 프레임을 검사한다. 일정한 타격이 있는 120 BPM 샘플로 추정과 분할을 확인한다. 타격이 불규칙하거나 겹치는 녹음은 추정 오차가 생길 수 있다.
5. **악기 효과 · 매크로**에서 포화·따뜻함·스테레오 폭을 정하고 변조 입력 하나로 혼합량을 바꾼다. AMI와 AMM은 같은 보이스 처리를 사용한다. 열 가지 변화 방식의 미리보기는 최대 112 논리 포인트다. 남은 폭이 좁으면 줄이고 물리 화면 8픽셀 미만에서는 그리지 않는다.
6. **채널 고정 렌더링**은 원본을 음소거하고 결과를 별도 스테레오 음원으로 저장한다. 일반 고정은 48 kHz, CLAP은 연결한 출력의 주파수로 처리한다. 장치가 없으면 48 kHz를 사용한다. 뮤지션의 한 채널만 실시간으로 연결한다. 악기는 첫 노트 포트의 CLAP 또는 MIDI 1.0 이벤트를 받고 효과는 채널 신호를 받는다. 플러그인 독립 창과 공통 매개변수 편집을 지원한다. 내장형 전용 플러그인 창은 표시하지 않는다. AMM에서 바이너리를 불러오지 않는다.
7. 선택한 스텝의 그루브를 다른 음표에 전사하고, 트래커의 효과 열에서 선택 채널의 명령을 고친다. **선택 음표 스크립트**는 최대 16 KiB의 Lua 텍스트를 직접 실행한다. Lua 메모리 4 MiB, 명령 약 200만 개의 한도를 적용한다. 반환값을 전부 확인한 뒤 한 번에 편집한다. 무한 반복과 잘못된 반환값이 음표를 바꾸지 않는지 검사한다.
8. **악기 가져오기**의 검색과 미리듣기는 별도 임시 프로젝트를 사용한다. **자동 복구**는 편집 후 3분 간격으로 재생·녹음·파일 작업이 없을 때 음원 내장 AMM을 작성한다. 설정 폴더의 `recovery`에 두 슬롯을 번갈아 쓰고, 복구본은 새 프로젝트로 연다. 사용자가 보관하는 AMR은 별도로 관리한다.

## CLAP 검증

오디오 콜백은 미리 할당한 256프레임 블록을 교환한다. 별도 스레드가 프로세스 통신을 담당한다. 네 블록 뒤에도 응답이 없으면 효과는 원음, 악기는 무음으로 해당 블록을 처리하고 늦은 블록을 버린다. 소리를 고정할 때는 같은 인스턴스의 재생 상태를 초기화하고 전체 채널을 다시 처리한다. 실시간 버퍼는 거치지 않는다. 플러그인이 보고한 지연만큼 앞을 버리고 잔향은 최대 10초까지 추가한다. 지연이 10초보다 크면 연결을 거부한다.

리눅스에서 C 컴파일러로 시험용 효과와 악기를 임시로 빌드하는 검사는 다음과 같이 실행한다.

```sh
cargo build --locked --bin amigo-musician
AMIGO_TEST_BIN="$PWD/target/debug/amigo-musician" cargo test --locked --bin amigo-musician plugin::session -- --include-ignored
```

시험용 효과의 게인을 0.25로 변경한 뒤 예상 스템과 모든 샘플을 대조한다. 악기는 120 BPM에서 0.25박에 시작해 0.75박에 끝나는 강도 0.75의 음을 사용한다. 48 kHz에서 6000 이상 18000 미만 프레임에만 0.1875가 나오는지 검사한다. 두 경우 모두 13프레임의 지연과 389프레임의 잔향 길이를 보고한다. 시험용 창은 생성과 표시, 해제 호출만 구현한다. 실제 타사 플러그인의 화면이나 오디오 장치별 지연을 검증하는 시험은 별도로 필요하다.

## 사용 조건과 제외 범위

프로젝트의 자체 코드와 외부 구성요소를 구분해 **앱 정보**에 고지한다. rustfft, ebur128, clack-host, clap-sys, mlua와 Lua의 라이선스는 저장소에 포함한 고지에서 확인할 수 있다. [CLAP](https://github.com/free-audio/clap/blob/main/LICENSE) 호스트는 외부 바이너리를 동봉하지 않는다. 별도 프로세스도 사용자 권한으로 동작한다. 사용하는 효과와 렌더한 음색의 재배포 조건을 확인한다.

외부 MIDI 출력·악기 제어·클록 동기화는 제외한다. MIDI 입력과 파일 가져오기는 유지한다. 독점 SDK와 별도의 상용 권한을 요구하는 구현은 포함하지 않는다. 개별 배포 국가의 특허 청구항 검토는 별도 과제다.

## English summary

Linked phrases share edits while playback uses ordinary notes. The mixer supports four sends, optional convolution on D, track, group, return and master insert automation, live spectrum and offline stereo loudness and true peak analysis. The sampler adds onset slicing, BPM estimation, independent time and pitch changes and instrument macros. The editor can transfer groove, run bounded Lua note transforms, preview banks and recover the two most recent self-contained snapshots. One editor track can preview a trusted stereo CLAP effect or instrument. Adjust parameters in the host or open a supported floating editor. Freeze the result before saving or exporting. Freezing compensates reported latency and captures up to ten seconds of declared tail. A separate worker provides crash isolation and retains normal user permissions. Playback needs no plugin. External MIDI output and hardware synchronization remain out of scope.
