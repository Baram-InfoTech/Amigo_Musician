# 아미고 트래커 신곡

- [새벽의 분기선 · Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) — 126 BPM. 엇갈리는 베이스와 유리 펄스에서 시작해 리드, 기타, 마지막 후렴으로 이어진다.
- [시차 엽서 · Parallax Postcard](../../samples/modules/parallax-postcard.amm) — 140 BPM. 저역 펄스, 짧은 오르간 화음, 넓게 펼쳐진 패드가 무중력 간주를 거쳐 다시 합류한다.
- [공용 악기 모음](../../samples/instruments/Amigo-Tracker-Originals.ami) — 두 곡의 악기 16종을 뮤지션에서 개별적으로 가져올 수 있다. 각 AMM은 단독 재생을 지원한다.

두 곡의 악보와 신스 음색 7종은 이 프로젝트에서 제작했다. 드럼 7종, 기타와 오르간은 프로젝트의 FluidR3 GM 렌더에서 선별했다. 음원별 출처는 AMM·AMI의 샘플 정보에 기록했다. 편곡과 직접 합성한 음원에는 프로젝트의 MIT 라이선스가 적용된다. FluidR3 GM도 MIT 조건으로 재배포할 수 있다. 재배포할 때는 파일 안의 두 라이선스 고지를 함께 보관한다. [프로젝트 라이선스](../../LICENSE) · [FluidR3 원저작자 고지](../../assets/FluidR3-LICENSE.txt)

저장소 루트에서 Python 3.14 이상, NumPy와 FFmpeg로 다음 명령을 실행하면 같은 악보와 악기 모음을 생성한다. 멜로디, 화음, 리듬 배치는 `compose.py`에, 신스와 샘플 설정은 `instruments.py`에 있다.

```sh
python3 examples/tracker-originals/compose.py
```
