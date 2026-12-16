# Prairie Frontier 캐럴과 겨울 음악

Prairie Frontier의 **Christmas & Winter Songs** 목록에는 77개 링크가 있다. *Happiest Season*과 *Most Wonderful Time*이 같은 MIDI를 가리켜 원본 파일은 76개다. 서로 다른 편곡에는 원본 파일 이름을 그대로 쓴다. 운영자는 자신이 아는 한 퍼블릭 도메인이라고 설명한다. 개별 MIDI 편곡의 허가를 확인하기 전에는 개인 감상용으로 취급한다. [원본 목록](https://www.prairiefrontier.com/pfcards1/midipages/holiday.html)

각 AMM에는 편집 가능한 음표와 템포·컨트롤러, 사용한 FluidR3 GM 프리셋과 음원, 악기 크레디트가 들어간다. 드럼 키트는 원본의 프로그램 변경을 따르며, 모음에 없는 키트 번호는 GM 표준 키트를 사용한다. 곡 정보에는 원본 MIDI의 주소를, 매니페스트의 세부 정보에는 원본의 SHA-256을 기록한다.

징글벨 네 편곡은 각자의 선율이 시작하는 박과 템포 맵을 사용한다. 영어와 한국어는 같은 시각의 두 행으로 표시한다. 확장 LRC 표식은 영어 단어와 한국어 음절을 따라가며, 전주와 간주에는 빈 큐를 사용한다.

## 재생성

Python 3.14 이상과 Rust를 사용한다. 목록 파일명은 `catalog.json`에 들어 있다. 원본 MIDI를 `$work`에 준비하고, 영어 한 줄·한국어 한 줄 순서의 징글벨 가사(절 7쌍과 후렴 4쌍)를 `$work/lyrics.txt`에 둔다. 가사 표식은 이 편곡에 지정한 단어·음절 수를 기준으로 한다. 프로젝트 루트에서 실행한다.

```sh
cargo run -p amm-runtime --example midi_score -- "$work/scores" "$work"/*.mid
python3 examples/holiday-carols/arrange.py "$work" samples/instruments/FluidR3_GM.ami \
    "$work/lyrics.txt" samples/modules/non-distributable/prairie-frontier
```
