# 베토벤 5번 사운드폰트 비교

## 재생 파일

`dist/fluidr3-orchestra.ami`는 Frank Wen의 FluidR3 GM에 들어 있는 189개 프리셋과 베토벤 편성을 위한 18개 악기를 담는다. `dist/beethoven-fifth-fluidr3-concert.amm`은 이 중 필요한 레이어를 내장한 19트랙 교향곡이다. 이전 편곡의 음표, 템포, 트랙 위치와 곡 제어 명령을 사용한다. 기존 채널 페이더는 유지하고, 곡에 내장된 레이어에 악기별 보정 게인을 적용했다. 보정값은 같은 음표의 시작 250 ms 스테레오 RMS 분포에서 중앙값과 90백분위 값의 차이를 평균해 정했다.

제1·제2바이올린은 같은 `Orchestra · Violin (steady bow)`를 사용한다. GM 현악 합주(0:48)의 활 시작 소리를 살리고, 긴 음에는 기본음 여섯 주기에 맞춰 양 끝 파형의 차이가 작은 반복 구간을 골랐다. 경계 한 주기를 크로스페이드한다. 지속음이 고르게 유지되는 대신 원래 합주 녹음의 시간에 따른 음색 변화도 줄어든다. 원래 합주는 `Strings [0:48]`, 독주 바이올린은 `Violin [0:40]`으로 비교할 수 있다. 피치카토는 별도의 GM 프리셋을 사용한다.

원본 Ubuntu 패키지는 `fluid-soundfont-gm_3.1-5.3build1_all.deb`이며 SHA-256은 `eb1aefa53bed8973d3d75bd7fdc6ada4eaf85f09d35585057efa5071595438f9`이다. 배포본의 MIT 허락문과 저작권자·기여자 고지를 AMI와 AMM 모두의 `credits/FluidR3/`에 포함했다. [Ubuntu 배포 파일](https://archive.ubuntu.com/ubuntu/pool/universe/f/fluid-soundfont/fluid-soundfont-gm_3.1-5.3build1_all.deb) · [MuseScore의 FluidR3 사용권 안내](https://musescore.org/en/handbook/2/soundfonts-and-sfz-files)

원음의 변화를 확인하려고 아미고 엔진에서 G4·A4·C5를 강도 0.8로 각각 6초간 울렸다. 1초 이후 기본음의 주파수 궤적(10~90백분위 폭)은 기존 VSCO 바이올린에서 휠 0%일 때 38.6·30.2·18.5센트, 휠 32%일 때 39.9·32.6·19.4센트였다. 변조 휠을 꺼도 녹음의 흔들림은 남았다. 새 지속 루프는 세 음 모두 측정 해상도(0.1센트) 이내였다. Matrix LDK 논비브라토는 같은 조건에서 3.9·4.0·6.4센트였다. 이는 합주 녹음 전체의 기본음 대역 측정치로 개별 연주자의 비브라토 깊이와 다를 수 있다.

`beethoven-violin-held-ab.ogg`는 A4를 6초 누르고 놓은 기존판과 수정판, `beethoven-fluidr3-ensemble-ab.ogg`는 교향곡 도입부와 첫 합주의 같은 구절을 각각 기존판 → 수정판 순서로 들려준다. 비교 클립은 구간별 −24 LUFS를 목표로 맞췄다.

## 추가 라이브러리 사용권과 로컬 변환 시험

- **Matrix SoundFont 2.1.5 / Matrix369.** 게시물에는 BY-SA로 표시된다. 동봉된 `MatrixSF - instruments, licenses.txt`는 개별 소스 조건을 따르고, 편집판 이름으로 표시하고, 원저작자 고지를 첨부해 무료 배포하라고 명시한다. 목록에는 비상업·불명 조건도 있다. 관현악 시험 AMI에는 기본 바이올린, 느린 바이올린, LDK 논비브라토, 현악 합주와 목관·금관·건반·타악기 등 22개 프리셋 및 동봉 고지를 넣었다. LDK의 실제 위치는 SF2 헤더상 **10:40**이다. 편성 요약에 적힌 11:40과 다르다. 이 악기의 원출처는 ldk1609이며 Matrix 문서는 Sampling Plus 1.0으로 표시한다. 이 조건은 창작을 위한 샘플링과 원본 전체의 비상업적 공유를 각각 다룬다. 한편 Freesound의 개별 G5 원본은 현재 CC0로 표시된다. 그 표기는 해당 녹음에 관한 것이며 Matrix 편집본 전체의 조건으로 일반화할 수 없다. [제작자 게시물](https://musical-artifacts.com/artifacts/3912) · [배포 메타데이터](https://musical-artifacts.com/artifacts/3912.json) · [원본 바이올린 녹음](https://freesound.org/people/ldk1609/packs/3559/) · [Sampling Plus 1.0](https://creativecommons.org/licenses/sampling+/1.0/) · [현재 G5 원본 고지](https://freesound.org/people/ldk1609/sounds/55913/)
- **Matrix SoundFont 2.1.5 LITE.** 제작자 Drive에서 받은 RAR의 SHA-256은 게시물의 값 `d96c84b977b2f9679e44a697f472cb04e13e880b68c463fc6efa0d0dcca224cd`와 일치한다. 같은 개별 소스 원칙이 적용된다. 기본·느린 바이올린과 현악 합주를 포함한 관현악 프리셋 21개를 변환했다. LDK 논비브라토는 LITE에 없다. [제작자 게시물](https://musical-artifacts.com/artifacts/3911) · [배포 메타데이터](https://musical-artifacts.com/artifacts/3911.json)
- **Tyroland / stgiga 외.** 업로더가 연결한 최신 RC(`TyrolandGS30finalfixedupGseriesFixedup13.sf2`)에서 바이올린·피치카토·현악 합주를 포함한 관현악 프리셋 20개를 변환했다. 제작자는 Tyros 4와 JV-1010 음색을 조합했다고 설명한다. Musical Artifacts의 라이선스 값은 `gray`이며 원천 샘플을 AMI로 재배포할 수 있다는 허락은 확인되지 않았다. [제작자 설명](https://stgiga.itch.io/tyroland) · [배포 메타데이터](https://musical-artifacts.com/artifacts/1305.json)
- **Super Mario 64 Soundfont V2 / PablosCorner.** 원 게시물은 사람 확인 화면을 반환해 제작자의 영상 설명에 있는 Drive 미러에서 ZIP을 받았다. 동봉 README가 동일한 게시물 주소를 가리킨다. 제작자는 개인 감상과 작곡 용도를 명시했고 영상에서 원작 게임 및 DS판의 샘플을 설명했다. 게임 음원 자체의 재배포 허락은 확인되지 않았다. 전체 113개 프리셋을 로컬 변환했고 README를 포함했다. [원 게시물](https://www.smwcentral.net/?p=viewthread&t=88116) · [제작자 배포 영상](https://www.youtube.com/watch?v=LDaE6C2sh9w)

### 사운드폰트 전체 변환본과 배포 조건

각 AMI는 원본 SF2의 모든 프리셋을 담는다. Matrix의 두 파일명에는 제작자가 요청한 편집판 표시를 넣었다. 아래 판정은 샘플을 추출할 수 있는 **AMI 파일 자체**를 공개하거나 설치 패키지에 포함하는 경우에 적용한다.

- `dist/FluidR3_GM.ami`는 MIT 조건으로 유·무료 재배포할 수 있다. 저작권과 허락문을 사본에 함께 제공해야 한다. AMI 안의 `credits/source/copyright`와 `README`에 이를 보존했다.
- `dist/amigo-expressive-orchestra.ami`의 녹음은 VSCO CE, VCSL, Karoryfer × bigcat의 CC0 배포본에서 가져왔다. 바이올린의 루프만 편집해 외부 녹음을 추가하지 않았다. 이 모음은 상업적 배포도 가능하며 원본 고지를 동봉한다. [VSCO CE](https://github.com/sgossner/VSCO-2-CE) · [VCSL](https://github.com/sgossner/VCSL)
- `build/soundfont-catalogs/MatrixSF_v2.1.5 (Amigo edit).ami`와 `MatrixSF_v2.1.5 LITE (Amigo edit).ami`는 각 판의 원저작자 목록을 포함한다. 무료 배포·편집판 이름·저작자 표시 요구와 별도로 출처별 조건이 적용된다. 권리 미상의 샘플이 있어 전체 뱅크의 무료 또는 유료 재배포 권한을 확인할 수 없다.
- 같은 폴더의 `Tyroland.ami`와 `SM64SF V2.ami`는 로컬 비교용이다. 위에 인용한 제작자 설명과 동봉 자료에서 제삼자 샘플 전체를 다른 악기 뱅크로 배포할 권한이 확인되지 않았다.


## 변환 범위와 재현

변환기는 SF2의 PCM16, 프리셋·악기 전역/지역 존, 음역과 강도 레이어, 루프, 샘플 조율, 스테레오 패닝, 기본 볼륨 엔벌로프와 필터 차단 주파수를 AMI로 옮긴다. 패닝은 샘플 채널에 적용하고 미세 조율은 재생률에 반영한다. SF2의 임의 모듈레이터, 리버브·코러스 센드, 배타 그룹, 키별 엔벌로프 추종은 재현하지 않는다. 100센트가 아닌 키 스케일은 존 중앙의 피치를 기준으로 근사한다. 음량과 필터 응답은 아미고 엔진을 따른다.

Python 3.14, NumPy, SoX(FLAC 지원)가 필요하다. 교향곡을 함께 만들 때에는 FFmpeg도 사용한다. 저장소 루트에서 실행한다.

```sh
python3 tools/build-fluid-orchestra.py \
  build/fluid-orchestra/source/usr/share/sounds/sf2/FluidR3_GM.sf2 \
  build/fluid-orchestra/source/usr/share/doc/fluid-soundfont-gm \
  dist/fluidr3-orchestra.ami dist/beethoven-fifth-skidmore-full.amm \
  dist/beethoven-fifth-fluidr3-concert.amm
```

다른 SF2에서 특정 프리셋만 변환하려면 `--catalog --preset BANK:PROGRAM`을 사용한다. 프리셋 번호는 0부터 시작한다. `--catalog`의 세 위치 인자는 SF2 경로, 함께 보존할 고지 파일, 출력 AMI 경로다. `--preset`을 생략하면 전체 프리셋을 변환한다.
