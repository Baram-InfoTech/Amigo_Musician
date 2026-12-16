# 백조의 호수 · 제2막 정경

차이콥스키의 발레 《백조의 호수》 Op. 20 중 제2막 제10곡을 아미고용으로 편곡했다. 모음곡 Op. 20a의 첫 곡에 해당한다. Eugene Gajewski가 CC0로 공개한 2024년 총보에서 첫 번째 MusicXML 파일을 사용했다. 원본은 이 디렉터리의 `scene.mxl`이다. [IMSLP 총보 및 편집 파일 #917974](https://imslp.org/wiki/Swan_Lake_(suite),_Op.20a_(Tchaikovsky,_Pyotr))

70마디의 25개 파트를 개별 트랙으로 구성했다. 클라리넷·호른·트럼펫·콘트라베이스는 실음으로 옮겼다. 도입부에서는 오보에 주제를 앞에 두고 하프와 현의 트레몰로를 받쳤다. 현이 활과 피치카토를 바꾸는 곳에는 주법 제어 명령을 넣었다. 트레몰로 횟수는 마디 안의 실제 음 길이와 기보된 획수로 정했다. 녹음 음역을 조금 벗어나는 음은 이웃 샘플을 조율해 악보의 음높이를 지켰다.

바이올린 I·II의 일반 활 음은 자연 아르코 섹션으로 연주한다. 같은 녹음을 짧게 반복하는 안정된 아르코 섹션도 배포 AMM에서 선택할 수 있다.

템포는 편집본의 84%로 잡아 첫 주제를 4분음표 90.72 BPM으로 시작한다. 46마디의 스트린젠도에서 차츰 빨라지고, 48마디의 *Più mosso*는 124.74 BPM이다. 마지막 두 마디에는 종지를 위한 감속을 더했다. 강약, 크레셴도와 디미누엔도는 음의 세기와 트랙별 익스프레션 명령에 반영했다.

## 재생 및 재생성

`dist/swan-lake-scene.amm`에는 이 곡에 쓰는 악기와 샘플이 내장되어 있다. 아미고 뮤지션으로 편집하거나 아미고 플레이어로 재생한다. 같은 폴더의 `swan-lake-scene.ogg`는 아미고 재생 엔진으로 출력한 스테레오 감상본이다.

Python 3.14 이상과 FFmpeg가 설치된 환경에서 저장소 루트를 기준으로 실행한다.

```sh
python3 examples/swan-lake/arrange.py dist/amigo-expressive-orchestra.ami dist/swan-lake-scene.amm
```

샘플은 표현 확장 오케스트라의 VSCO 2 CE 및 Karoryfer × bigcat 음원에서 가져왔다. 원래 모음의 크레디트를 AMM에 포함했다. [오케스트라 모음 설명](../../docs/chamber-orchestra.md)

## 콘서트 AMI 연결판과 비교 청취

`dist/concert-banks/Swan-Lake-Scene.amm`은 같은 폴더의 `Amigo-Concert-Orchestra.ami`를 상대 경로와 악기 해시로 참조한다. 두 파일을 함께 복사하면 다른 폴더에서도 재생할 수 있다.

기존 짧은 활 편곡의 악보와 템포를 사용한다. 도입부 트레몰로와 선율에는 자연음의 어택을 살린다. 제2바이올린·비올라는 19–26마디와 48–52마디의 긴 받침음에, 콘트라베이스는 19–26·38–45·52·64–67마디의 긴 음에 짧은 반복판을 쓴다. 전환 대상은 아르코로 켜는 1.45박 이상의 음이다. 원래 프리셋의 녹음 음역을 벗어나는 제1바이올린의 고음 45개는 플루트로, 테너 트롬본의 F♯4 14개는 호른으로 같은 음높이에서 연주한다.

저장소 루트에서 다음 순서로 재현한다. 비교 클립에는 NumPy와 FFmpeg가 필요하다.

```sh
cargo build --example swan-lake-concert
tool=target/debug/examples/swan-lake-concert
bankdir=dist/concert-banks
before=dist/swan-lake-scene-short-bows.amm
after="$bankdir/Swan-Lake-Scene.amm"
mkdir -p build/swan-concert
"$tool" arrange "$before" "$bankdir/Amigo-Concert-Orchestra.ami" "$after"
"$tool" render "$before" build/swan-concert/before.wav
"$tool" render "$after" build/swan-concert/after.wav
ffmpeg -i build/swan-concert/after.wav -c:a libvorbis -q:a 7 "$bankdir/Swan-Lake-Scene.ogg"
python3 examples/swan-lake/compare_concert.py "$after" build/swan-concert/before.wav build/swan-concert/after.wav "$bankdir/Swan-Lake-AB.ogg"
```

비교 파일은 2–5, 19–22, 48–51, 64–67마디를 각각 기존판(A), 콘서트판(B) 순으로 들려준다. 같은 구절의 평균 제곱근 음량(RMS)에 맞춰 큰 쪽만 낮추고, 클립 사이에는 0.5초 간격을 둔다. 전곡 파일에는 음량 보정을 적용하지 않는다.
