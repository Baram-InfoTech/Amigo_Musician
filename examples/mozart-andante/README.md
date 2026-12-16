# 모차르트 교향곡 25번 K.183 · 2악장 안단테

아미고 실내 오케스트라의 18개 악기를 위한 편곡이다. 2/4박자, 4분음표 56으로 연주한다. 원곡의 두 부분을 한 번씩 연주해 72마디가 된다. 제1·제2바이올린이 한 악기를 공유하므로 트랙은 19개다.

첫 바이올린의 선율을 플루트와 클라리넷이 이어받고, 첼로와 바순은 원곡의 저음을 연주한다. 하프시코드와 하프는 서로 다른 구절에서 안쪽 성부를 강조한다. 금관과 팀파니는 종지에, 글로켄슈필과 비브라폰은 선율 사이에 들린다. 큰북과 심벌은 구절의 경계에서 연주한다.

## 악보와 음원

Breitkopf & Härtel의 1880년 악보를 Stelios Samelis가 입력한 Mutopia 1381번 판본을 사용했다. 동봉한 MIDI는 해당 판본이 제공하는 퍼블릭 도메인 파일이다. [판본·악보·MIDI](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1381)

이 예제에서 추가한 편곡은 CC0로 제공한다. 사용한 VSCO 2 CE, VCSL, Karoryfer × bigcat Cello의 CC0 음원 배포 표기는 AMM의 `credits/`에 포함한다. [오케스트라 모음 설명](../../docs/chamber-orchestra.md) · [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)

## AMM 생성

Python 3.14 이상(Zstandard 지원), mido 및 FFmpeg를 사용한다. 저장소 최상위 디렉터리에서 실행한다.

```sh
python3 examples/mozart-andante/arrange.py dist/amigo-chamber-orchestra-v4.ami dist/mozart-k183-andante.amm
```

생성한 AMM은 단독으로 열 수 있다. 파일 크기를 줄이기 위해 이 연주의 음높이·강도·주법에 해당하는 샘플과 해당 라운드로빈·릴리스 레이어만 담았다. 곡에 쓰이지 않은 음역과 주법까지 편집하려면 전체 AMI에서 해당 악기를 가져온다.
