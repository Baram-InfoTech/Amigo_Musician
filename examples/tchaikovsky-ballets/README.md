# 차이콥스키 전막 발레 AMM

두 작품 모두 악기와 샘플을 내장한다. 뮤지션에서 파트별 음표, 강약, 템포를 편집할 수 있다. 플레이어의 가사 표시에는 막과 장면 이름이 나온다.

개인 감상용 완성 파일은 `samples/modules/non-distributable/`의 `swan-lake-op20.amm`과 `nutcracker-op71.amm`이다. MIDI 시퀀스의 공개 재배포 허가는 확인되지 않았다. 공개 저장소에는 변환 스크립트만 포함한다.

백조의 호수 전막은 2막 정경 독립판(`samples/modules/swan-lake-scene.amm`)의 합주 음량을 기준으로 삼았다. 호숫가 주제에서는 하프가 오보에 뒤에 들리고, 여린 현악 반주는 강한 합주와 구별되도록 강약 곡선을 조정했다. 바이올린과 비올라의 빠른 반복음은 같은 녹음에서 세 가지 활 시작점을 번갈아 사용한다.

같은 폴더의 `nutcracker-sugar-plum-fairy.amm`은 〈사탕요정의 춤〉 한 곡을 담는다. 제2막 파드되의 두 번째 변주로, 현악 피치카토 위에 첼레스타 선율이 들어온다. 이 파일만 열어 약 2분 8초의 장면 전체를 재생하거나 편집할 수 있다.

호두까기인형 전막과 독립판은 〈사탕요정의 춤〉에서 맞춘 채널 음량을 공유한다. 첼로 48%, 비올라 43%, 바이올린 87%, 첼레스타 42%, 클라리넷 200%, 잉글리시 호른 42%, 바순 41%, 플루트 42%, 트럼펫 44%, 오보에 62%다.

## 연주 자료

- **백조의 호수 Op.20**은 Jean-François Lucarelli의 관현악 시퀀스로 서주부터 제29곡까지 네 막을 연주한다. 제3막의 추가 파드되와 러시아 춤도 들어 있다. 실제 파일 내부의 악곡 번호로 순서를 확인했다. [시퀀서의 전곡 목록](https://www.classicalmidiconnection.com/jfl.htm) · [제1·2막](https://www.midi-miti-mici.it/romantico/midi-lago_dei_cigni_Tchaikovsky_atti_1_2.asp) · [제3·4막](https://www.midi-miti-mici.it/romantico/midi-lago_dei_cigni_Tchaikovsky_atti_3_4.asp) · [제9·10곡](https://www.kunstderfuge.com/tchaikovsky.htm)
- **호두까기인형 Op.71**은 Elias Bustos Maure의 관현악 시퀀스로 서곡부터 제15곡까지 두 막을 연주한다. 제14d곡 코다는 Segundo G. Yogore의 피아노판 네 성부를 바이올린, 플루트, 첼로, 호른으로 편곡했다. [관현악 시퀀스 목록과 이용 안내](https://www.classicalmidi.co.uk/tchaikovsky.htm) · [코다 피아노판](https://www.kunstderfuge.com/tchaikovsky.htm) · [Kunst der Fuge 개인 이용 안내](https://www.kunstderfuge.com/public/feedback.htm)
- 현악과 주요 관악에는 기존 백조의 호수 정경과 같은 콘서트 오케스트라의 녹음을 사용한다. 긴 활, 피치카토, 짧은 활을 구분한다. 첼레스타, 잉글리시 호른, 합창 등의 추가 음색은 FluidR3 GM에서 가져왔다. 각 악기 모음의 크레디트는 AMM 안의 `credits/`에 보존한다.

## 재생성

Python 3.14 이상과 mido 1.3을 사용한다. 장면 MIDI를 작품별 디렉터리에 연주 순서대로 `01.mid`부터 두 자리 번호로 준비한다.

- 백조의 호수 입력 29개는 서주+1, 2, 3, 4, 5, 6, 7+8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 19b, 20, 20b, 21, 22, 23, 24, 25, 26, 27, 28+29 순서다.
- 호두까기인형 입력 22개는 서곡, 1, 2, 3, 4, 5, 6, 7+8, 9, 10+11, 12a–12f, 13, 14a–14d, 15 순서다. 자료 페이지 첫머리에 있는 스페인 춤 피아노판은 별개의 편곡이다.

저장소 루트에서 다음 명령을 실행한다.

```sh
python3 examples/tchaikovsky-ballets/arrange.py swan /path/to/swan-midi samples/instruments swan-lake-op20.amm
python3 examples/tchaikovsky-ballets/arrange.py nut /path/to/nut-midi samples/instruments nutcracker-op71.amm
python3 examples/tchaikovsky-ballets/arrange.py sugar-plum /path/to/nut-midi samples/instruments nutcracker-sugar-plum-fairy.amm
```

독립판을 만들 때는 호두까기인형 입력 중 `20.mid`(제14c곡)만 필요하다.
