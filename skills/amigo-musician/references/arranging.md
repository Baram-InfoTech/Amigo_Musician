# 박과 편집 계약

- 첫 박 위치는 0이다. 4/4로 확인된 곡에서 3~4마디는 `[8,16)`이다. BPM으로 마디 길이를 추정하지 않는다. 템포 변화는 제어 목록에서 확인한다.
- `get_region` 예시 입력은 `{"revision":"REV","track":"T1","start":8,"end":16}`이다. 음표는 범위와 겹치는 순서대로 한 번에 256개, 제어는 구간 밖을 포함해 128개까지 읽는다. `next_offset`과 `next_control_offset`이 남아 있으면 다음 요청의 `offset`, `control_offset`에 넣는다. 각 목록에서 이미 읽은 페이지가 반복되면 중복을 제외한다. 위치순 분석을 위해 박으로 정렬해도 원래 `index`를 유지한다.
- `linked_phrases`는 같은 내용을 공유하는 구절이다. 한 슬롯의 편집은 다른 슬롯에도 반영되므로 한 곳만 수정한다.
- `REV`를 실제 조회한 값으로 바꾼다. `T1`은 첫 채널, `I1`은 첫 악기다. ID는 응답에서 가져온다.

## 전곡 변경

```json
{"revision":"REV","label":"현악 8인과 목관 균형","edits":[
  {"op":"ensemble","track":"T1","players":8},
  {"op":"volume","track":"T2","percent":110}
]}
```

`players`는 1~16명, 전체 채널 `percent`는 정수 0~200이다. 자동화가 있는 곡에서는 전체 설정만 바꾸면 해당 구간의 결과가 다를 수 있다.

## 구간 자동화

기존 볼륨 제어가 없고 기준이 100%인 채널의 예시다. 목적지에 지정한 보간이 앞 지점부터 적용된다.

```json
{"revision":"REV","label":"3~4마디 크레셴도와 복귀","edits":[
  {"op":"volume_point","track":"T2","at":8,"percent":100,"easing":"Jump"},
  {"op":"volume_point","track":"T2","at":12,"percent":115,"easing":"EaseIn"},
  {"op":"volume_point","track":"T2","at":16,"percent":100,"easing":"EaseOut"}
]}
```

`ensemble_point`에는 `percent` 대신 `players`를 쓴다. 보간은 Linear, Ease, EaseIn, EaseOut, EaseInOut, Spring, Elastic, Bounce, Back, Jump 중 선택한다. 0박은 시작 곡 제어에 들어간다. 같은 채널, 박, 종류의 기존 지점이 있으면 추가할 수 없다. 기존 곡선을 정확히 유지할 수 없을 때는 영향을 고지한다. 충돌을 피하려고 임의로 박을 미세 이동하지 않는다.

## 음표 변경

```json
{"revision":"REV","label":"긴 음을 줄이고 화음 추가","edits":[
  {"op":"update_note","track":"T1","index":3,"len":1.5},
  {"op":"add_note","track":"T1","at":8,"len":1.5,"key":67,"strength":0.7}
]}
```

`key`는 MIDI 0~127, C4는 60이다. `strength`는 0~1, 길이는 양수다. 삭제는 `{"op":"delete_note","track":"T1","index":4}`다. 한 시안은 1~128개 작업이며 기준 악보의 한 음표는 한 번만 수정한다. 이름은 64자 이내다.

## 비교 렌더링

원본은 `{"revision":"REV","start":8,"end":16}`, 시안은 같은 요청에 `preview_id`를 추가한다. 한 번에 30초 이내다. 반복 점프 없이 곡 시작부터 계산하므로 뒷부분은 오래 걸릴 수 있다. 출력은 48 kHz 스테레오 WAV다. `peak`, `rms`는 선형 진폭이고 `peak_voices_including_preroll`은 구간 앞부분을 포함한다. `apply_preview`는 `revision`과 `preview_id`만 받는다.
