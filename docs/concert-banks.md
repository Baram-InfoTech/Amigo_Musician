# 짧은 반복 현악기를 포함한 연주용 AMI

`dist/concert-banks/Amigo-Concert-Orchestra.ami`에는 기존 오케스트라 악기 19개와 짧은 반복판 5개가 있다. 바이올린 섹션, 비올라 섹션, 독주 첼로, 콘트라베이스, 하프에서 이름 끝에 **짧은 반복**이 붙은 악기를 선택할 수 있다. 바이올린의 자연·안정 아르코도 각각 남아 있다. 복제 악기는 강약 레이어, 음역, 주법 전환과 라운드로빈을 공유한다. 이미 지속 루프가 있던 첼로 아르코는 복제판에서도 그 루프를 사용한다. 피치카토처럼 자연히 사라지던 음은 짧은 반복판에서 키를 누르고 있는 동안 이어진다.

오케스트라의 리버브 기본 전송량은 현 8.5%, 관 9.5%, 건반 6.5%, 타악기 5.5%이다. CC91로 최대 35%p의 리버브 전송량을 더하고, CC93으로 최대 25%의 코러스 전송량을 더할 수 있다. 채널 압력은 필터를 최대 240센트 연다. 음량·표현·패닝·피치 벤드와 기존 악기별 엔벌로프·휠·밝기 설정을 함께 사용한다. Q키의 기본 옥타브는 악기의 첫 주법에서 컴퓨터 건반 두 줄로 가장 많은 음을 연주할 수 있는 위치를 기준으로 골랐다.

`dist/concert-banks/FluidR3_GM.ami`에는 FluidR3 GM 원본 SF2에서 가져온 189개 프리셋과 **Pizzicato Section**, **Palm Muted Guitar**, **Banjo**의 짧은 반복판이 있다. 최신 뮤지션 가져오기 코드를 사용해 원본의 모듈레이터, 영역별 전송량, 배타 그룹을 보존했다. 예를 들어 Standard 키트의 닫힌 하이햇이 열린 하이햇의 소리를 끊는다. 이 기능들은 뮤지션·플레이어의 공유 Rust 엔진에서 연주할 수 있다. 기존 AMM이 옛 악기 해시를 참조한다면 해당 AMI를 함께 보관한다.

## 제작 및 검증

Python 3.14+, NumPy, FFmpeg, Rust 워크스페이스가 필요하다. 아래 명령은 프로젝트 루트에서 실행하며 출력 AMI에는 새 경로를 사용한다.

```sh
mkdir -p build/concert-ami dist/concert-banks
cargo run --offline --example soundfont-bank -- /usr/share/sounds/sf2/FluidR3_GM.sf2 build/concert-ami/FluidR3-source.ami
python3 tools/build-concert-banks.py dist/amigo-expressive-orchestra.ami dist/concert-banks/Amigo-Concert-Orchestra.ami --downloads "$HOME/Downloads"
python3 tools/build-concert-banks.py build/concert-ami/FluidR3-source.ami dist/concert-banks/FluidR3_GM.ami --sf2 /usr/share/sounds/sf2/FluidR3_GM.sf2 --credits dist/FluidR3_GM.ami
cargo run --offline --example check-concert-bank -- dist/concert-banks/Amigo-Concert-Orchestra.ami dist/concert-banks/orchestra-original-loop.wav
cargo run --offline --example check-concert-bank -- dist/concert-banks/FluidR3_GM.ami dist/concert-banks/fluidr3-original-loop.wav
```

원본 샘플의 어택 뒤에서 주기와 에너지가 비슷한 두 파형 구간을 찾아 한 주기를 교차 페이드한다. 루프 복제는 별도 패치가 같은 샘플 번호를 가리킨다. 콘트라베이스는 저음의 활 움직임을 살리기 위해 우선 24주기를 사용한다. 나머지는 우선 6주기를 사용한다.

각 샘플에 대해 기존 FLAC과 대체 인코딩을 비교하고 패딩을 제거한 뒤 더 작은 비트스트림을 저장했다. 오케스트라는 최종 FLAC의 디코딩 결과를 배포 ZIP의 원래 16·24비트 WAV 데이터와 바이트 단위로 비교했다. FluidR3는 디코딩한 PCM을 원본 SF2의 같은 이름 샘플의 SHA-256과 대조하고 최종 FLAC을 다시 풀어 일치 여부를 검사했다. 각 원본의 저작권 및 출처 고지는 AMI 내부의 `credits/`에 포함했다.

완성 파일을 네이티브 라이브러리에서 다시 열어 모든 루트의 해시를 계산·할당하고 실제 음표를 렌더링했다. 새 루프 보이스는 건반을 누른 채 루프 끝을 지난 뒤에도 드라이 출력이 살아 있는지 검사했다. 두 WAV에는 악기별로 같은 음의 원본과 짧은 반복판이 차례로 담겨 있다. 각 음은 4초간 누른 뒤 놓는다.

## Matrix, Matrix Lite, Tyroland, SM64

`dist/concert-banks/local-originals/`에는 원본 SF2를 뮤지션의 사운드폰트 가져오기로 다시 읽은 AMI가 있다. 영역별 모듈레이터, 코러스·리버브 전송량과 배타 그룹이 원본을 따른다. 원본에 설정된 전송량이 0이면 그대로 둔다. 각 AMI에는 기존 모음의 출처 고지를 담았다.

`dist/concert-banks/replacements/`에는 배포용 대체 음원을 그대로 사용한 네 모음이 있다. FluidR3 레이어는 녹음 이름·프레임 수·건반 범위·강약 범위로 후보를 찾고, 제작 기록에 명시된 FluidR3 프리셋과 기준음이 일치하는 후보를 우선한다. 동률 후보의 효과 설정까지 일치하면 해당 레이어의 모듈레이터·전송량·배타 그룹을 복원한다. 대체판의 녹음과 영역에 이미 반영된 정적 패닝·감쇠·조율은 유지한다. 생성 음원이나 후보가 불명확한 영역은 기존 엔벌로프·음색 편집을 살리고 표준 벨로시티·컨트롤러 경로를 사용한다. 이 판의 FLAC과 크레디트는 기존 대체판에서 가져온다.

짧은 반복판은 건반이나 강약에 따라 루프가 없는 현악기 레이어가 하나라도 있는 경우 추가한다. 기타·베이스·하프·민속 발현악기도 대상이다. 특수 뱅크에서 일반 악기와 같은 프로그램 번호를 쓰는 GS 드럼 키트, 기타 잡음 효과를 구분한다. 새 프리셋은 같은 샘플 번호를 참조하며 기존 반복 레이어와 건반·강약 배정을 유지한다. 기존 AMM이 이전 해시로 연결되어 있다면 이전 AMI를 계속 함께 둘 수 있다.

아래 수치는 원래 슬롯 수와 그 뒤에 추가한 프리셋 수다. 같은 이름의 원본판과 대체판도 녹음·레이어와 루프 유무가 달라 추가 개수가 다르다.

| 모음        | 기존 슬롯 | 원본판 짧은 반복 | 대체판 짧은 반복 |
|-------------|----------:|-----------------:|-----------------:|
| Matrix      |       248 |               12 |               13 |
| Matrix Lite |       228 |                8 |                6 |
| Tyroland    |     1,877 |              224 |               81 |
| SM64        |       113 |                4 |                4 |

예를 들어 저장소 루트에서 SM64 두 판은 다음과 같이 재현한다. 출력은 빈 경로를 지정한다.

```sh
mkdir -p build/catalog-refresh-example
d=build/catalog-refresh-example
cargo run --offline --example soundfont-bank -- 'build/fluid-orchestra/SM64SF V2.sf2' "$d/native.ami"
python3 tools/refresh-catalog-banks.py "$d/native.ami" 'dist/local-originals/SM64SF V2.ami' "$d/SM64SF V2.ami"
r=dist/replacements/Amigo-SM64.ami
python3 tools/refresh-catalog-banks.py "$r" "$r" "$d/Amigo-SM64.ami" --donor dist/concert-banks/FluidR3_GM.ami
cargo run --offline --example check-concert-bank -- "$d/Amigo-SM64.ami" "$d/sm64-loop-check.wav"
```
