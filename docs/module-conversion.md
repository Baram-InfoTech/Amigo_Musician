# 음악 모듈을 AMM으로 변환하기 / Converting music modules to AMM

곡을 편집하려면 아미고 뮤지션에서 **파일 → 곡 열기 / 가져오기**로 원본을 연다. 기록 모드에서 음표와 곡 제어를 확인하고 **파일 → 다른 이름으로 저장**에서 `.amm`으로 저장한다. 완성된 AMM에는 변환된 악기와 PCM이 들어 있어 원본 모듈이나 MIDI 신시사이저 없이 재생할 수 있다.

In Amigo Musician choose **File → Open Song / Import**, inspect the notes and control lane in Record mode, then **Save As** an `.amm` file. The resulting song carries its playable instruments and samples. The player can audition many source files directly. Saving an editable arrangement uses the Musician importer. [AMM and AMI specification](amm-ami-format.md)

## 첫 박과 곡 정보 / The first beat and song credits

뮤지션이 MIDI, MOD, S3M, XM, IT, MusicXML을 AMM으로 가져올 때 생성된 곡 제어 가운데 정확히 0박인 명령은 원래 순서대로 **곡 정보 → 시작 곡 제어**에 모은다. 이후의 명령은 **기록 → 00 곡 제어**에 남는다. 두 목록은 같은 재생 엔진에서 동작한다. 트래커의 곡 메시지, MIDI의 곡 이름·텍스트·가사, MusicXML의 작곡가처럼 원본에서 식별할 수 있는 정보도 해당 입력란에 옮긴다.

**English.** Imported controls at exactly beat zero are placed in song metadata in source order. Later events remain on the editable control lane. Both lists feed the same playback sequence.

## 어떤 경로로 열어야 하나 / Choosing an import path

| 입력 / Input        | 곡 가져오기 / Song   | 악기 추출 / Instruments | 플레이어 재생 / Playback |
| ------------------- | -------------------- | ----------------------- | ------------------------ |
| MOD, S3M, XM        | 가능 / Yes           | 가능 / Yes              | 가능 / Yes               |
| IT                  | 가능 / Yes           | 가능 / Yes              | 가능 / Yes               |
| OctaMED, MTM, 669   | —                    | —                       | 가능 / Yes               |
| MID, MIDI (SMF 0/1) | 박 기반 / Metrical   | —                       | 박 기반 / Metrical       |
| MusicXML (.xml too) | 파트 악보 / Partwise | —                       | —                        |
| AMI, SFZ, SF2, SF3  | —                    | 가능 / Yes              | —                        |

IT를 **곡 열기 / 가져오기**로 열면 첫 서브송의 연주 순서를 따라 각 채널에 편집 가능한 음표를 만든다. 같은 패턴을 두 번 방문하면 두 구간을 독립적으로 편집할 수 있다. **악기 가져오기**에서는 악기만 추출한다. AMI·SF2·SF3는 **악기 가져오기**에서 목록을 연 뒤 여러 악기를 골라 현재 프로젝트에 추가한다. SF2·SF3의 목록 단위는 프리셋이다. SFZ는 매핑과 그 매핑이 참조하는 음원을 읽는다. 소리를 AMM에 내장할 때는 복원 가능한 정수 PCM을 FLAC으로, 그 밖의 샘플을 zstd로 저장한다. 음원 형식과 PCM이 완전히 일치하면 [규격 1의 `pcm_ref`](amm-ami-format.md#shared-pcm)로 압축 데이터만 공유하고 악기별 음정과 반복점은 유지한다.

**English.** Open an IT module as a project to flatten the first subsong into editable channel notes. Instrument import extracts the patches separately. AMI and SF2/SF3 offer a selection list. SFZ imports its mapping and referenced samples. When embedding these instruments in an AMM, the writer chooses a lossless codec per sample. Version 1 can share identical PCM through `pcm_ref` while preserving each patch’s tuning and loop points.

### IT의 틱과 보이스 / IT ticks and voices

- 샘플 헤더의 C5Speed를 MIDI 72에 연결한다. Oxx/O00과 SAx의 채널 메모리를 해석하여 음표마다 시작 프레임을 저장한다. Gxx/G00 및 볼륨 열의 포르타멘토는 현재 보이스에서 목표음까지의 틱별 피치 지점이 된다. Lxx는 이전 글라이드 속도와 볼륨 슬라이드를 함께 사용한다.
- 다음 음이 시작되거나 키가 해제되면 이전 음의 종료 동작과 악기의 NNA 설정에 따라 끊기, 유지, 키 해제, 페이드를 적용한다. 각각의 보이스가 자기 음량 엔벌로프와 페이드 위치를 갖는다. 기록 모드의 **트래커 음표 표현**에서 시작 프레임과 피치를, 악기 모드의 **트래커 보이스 · 엔벌로프**에서 악기 동작을 수정한다.
- 곡의 헤더 음량·패닝, 샘플/악기 게인, 명시적인 음량·패닝과 Dxx 슬라이드를 가져온다. 변환 과정에서 해석한 모듈 메타데이터는 내장형 AMM의 `details`에 보관한다.
- 구형 ModPlug 서명이 있는 곡은 채널 수에 따른 프리앰프 감쇠와 정수 주기 레지스터를 사용한다. 피치 슬라이드도 이 레지스터에서 계산한 뒤 노트의 편집 가능한 반음 값으로 기록한다. SDx는 발음을 행 안의 지정 틱으로 늦추고 SCx는 해당 틱에 음을 자른다. 구형 ModPlug 방식의 SCx는 현재 음 볼륨을 0으로 만든다. S00은 직전 S 명령을 다시 쓴다.
- IT 샘플의 일반 루프와 건반을 누르는 동안의 서스테인 루프는 각각 순방향 또는 왕복으로 설정할 수 있다. 두 구간의 좌표와 샘플 오프셋은 원본 PCM 프레임을 기준으로 한다. 악기 모드의 **트래커 샘플 반복**에서 설정한다.
- 뮤지션에서 IT 프로젝트를 재생하면 출력 장치의 오디오 프레임에 맞춰 플레이어와 같은 스케줄러가 음을 배치한다. 점프 명령이 없는 가져오기 곡은 중간에서 시작할 때 앞선 이벤트를 따라 보이스, 엔벌로프, 글라이드와 샘플 위치를 복원한다. 일반 녹음에는 실시간 입력용 트랜스포트를 사용한다.
- DCT/DCA는 이전 보이스의 입력음·샘플·악기 식별자를 비교한다. S70/S71/S72는 남아 있는 보이스의 종료 이벤트로 옮긴다. Hxy·Uxy·Kxy와 볼륨 열 비브라토는 효과 메모리와 파형을 해석해 틱별 반음 변위로 기록한다. Qxy는 샘플 재시작 틱과 음량 변화로 분리한다. 악기 헤더의 패닝·피치·필터 엔벌로프는 지점, 두 종류의 루프, 위치 이어받기 설정을 가져온다.
- 난수 파형의 난수열, 볼륨 램프, 루프 경계의 보간과 필터 확장 모드는 원본 재생기와 차이가 날 수 있다. 비교 범위는 첫 서브송이다. [OpenMPT 효과 설명](https://wiki.openmpt.org/Manual:_Effect_Reference) · [OpenMPT 재생 엔진 소스](https://github.com/OpenMPT/openmpt/tree/master/soundlib)

**English.** Legacy ModPlug imports use integer period slides and channel-count-dependent preamp attenuation. SDx/SCx become timed note or volume changes. Normal and sustain sample loops independently support forward and bidirectional playback. Studio playback uses the audio device clock. Seeking a flattened tracker song without explicit jumps reconstructs its voices from prior events.

**로컬 비교 재현 / Local comparison.** 다음 명령은 저장 후 다시 연 AMM을 48 kHz 스테레오로 렌더링하고, 지정한 시각부터 3초씩 원본과 비교한다. FLAC 안에서는 원본, 0.5초 무음, AMM 순서로 들린다. 비교 도구에는 libopenmpt, FFmpeg, Python NumPy가 필요하다.

```sh
IT_QA_INPUT=/path/to/don-fg.it IT_QA_OUTPUT=build/it-check cargo test --bin amigo-musician round_trip_local_performance -- --ignored --nocapture
IT_QA_INPUT=/path/to/don-fg.it IT_QA_SECOND=48 IT_QA_OUTPUT=build/it-check/stems cargo test --bin amigo-musician render_channel_excerpts -- --ignored
python3 tools/compare-it.py /path/to/don-fg.it build/it-check/converted.wav build/it-check/clips 48 0 96 --stems build/it-check/stems
```

**효과별 대조 / Effect isolation.** `IT_QA_LIMIT=8`은 처음 8초만 렌더한다. 같은 명령을 `IT_QA_DISABLE=vibrato`로 다시 실행하면 저장된 AMM을 다시 연 다음 비브라토만 끈 `without-vibrato.wav`를 얻는다. 다른 대조 항목은 `dct`, `retrig`, `pan`, `pitch`, `filter`다. `tools/compare-it.py --length 1.92`처럼 짧은 발췌도 지정할 수 있다.

OpenMPT의 `dct_smp_note_test.it`는 서로 다른 악기와 매핑 전 음의 **불일치**를 검사한다. 실제 중복이 발생하는 양성 대조곡은 `python3 tools/it-duplicate-study.py dct_smp_note_test.it duplicate-study.it`로 만든다. 한 채널에서 같은 음 끊기, 같은 샘플 키 해제, 같은 악기 페이드를 차례로 실행한다. 비브라토는 `vibrato.it`, 리트리거는 `retrig.it`와 `retrig-short.it`, 피치는 `EnvLoopEscape.it`, 필터는 `env-flt-max.it`, 패닝은 `flashtiq.it`의 도입부로 대조했다. [OpenMPT 공식 IT 시험곡과 설명](https://wiki.openmpt.org/Development:_Test_Cases/IT)

**English.** Import expands H/U/K and volume-column vibrato into editable stepped pitch offsets, Q into sample restart ticks and note-volume controls, and S70–72 into actions on older voices. For an effect-isolated comparison, render the same saved project with and without one named effect, then compare both against libopenmpt at identical sample offsets. The duplicate study is an additional positive control derived from the official non-match test.

**48 kHz 스테레오 실측.** libopenmpt 0.8.4와 저장 후 다시 연 AMM의 같은 구간을 음량 정규화·시간 이동 없이 비교했다. 상관계수는 양쪽 채널 PCM을 합쳐 계산했고, ΔRMS는 AMM의 레벨에서 원본 레벨을 뺀 값이다. ‘끔’ 열은 해당 효과 한 가지만 제거한 AMM이다.

| IT sample            | Seconds   | Effect      | Corr. on | Corr. off | ΔRMS (dB) |
|----------------------|-----------|-------------|---------:|----------:|----------:|
| duplicate-study      | 0–3       | DCT/DCA     |    0.997 |     0.877 |     −0.30 |
| dct_smp_note_test    | 0–1.92    | non-match   |    0.998 |     0.998 |     −0.01 |
| vibrato              | 0–3       | Hxy         |    0.969 |     0.444 |     −0.08 |
| retrig               | 0–3       | Qxy         |    0.969 |     0.691 |     −0.13 |
| retrig-short         | 0–3       | Qxy         |    0.999 |     0.312 |     −0.06 |
| flashtiq             | 0–3       | pan env     |    0.971 |     0.966 |     −0.28 |
| EnvLoopEscape        | 0–3       | pitch env   |    0.966 |     0.437 |     −0.20 |
| env-flt-max          | 1–4       | filter env  |    0.997 |     0.886 |     −0.23 |

**don-fg.it 실측.** libopenmpt 0.8.4와 AMM의 음악 길이는 모두 125.9685초다. libopenmpt가 EOF까지 출력한 PCM에는 0.1초가 더 있다. 저장 후 다시 읽은 AMM에는 29채널, 25악기, 3,847음, 2,673개 곡 제어가 있다. 오프셋이 0보다 큰 음은 1,328개, 글라이드가 있는 음은 178개다. 0·8·24·48·72·96·116초에서 각각 3초씩 음량 보정과 시간 이동 없이 측정했다. 구형 ModPlug의 주기 레지스터와 채널 수별 감쇠를 적용한 뒤 일곱 구절의 스테레오 RMS 차이는 +0.02~+0.16 dB였다(이전 +1.48~+1.86 dB). 48초 구절의 파형 상관계수는 0.590에서 0.988로 올랐다. 같은 구절의 10번 플루트를 단독 출력하면 3초 RMS 오차는 0.02629에서 0.00310으로 줄었다. 원본과의 비교는 오프라인 출력 기준이다. 48초 위치에서 복원한 뮤지션 재생 콜백의 첫 1초를 AMM 연속 렌더와 대조한 상대 RMS 오차는 1.53%였다.

**English.** Both song clocks report 125.9685 seconds. Across seven unnormalized three-second excerpts, the AMM measured 0.02–0.16 dB louder. At 48 seconds the unshifted stereo correlation improved from 0.590 to 0.988. This measures the runtime render, independently of desktop audio-device timing.

### 볼륨 램프와 루프 경계 / Gain ramps and loop interpolation

믹서는 마스터·채널 게인의 남은 램프 길이를 출력 프레임으로 보관한다. 콜백이나 곡 제어 이벤트에서 버퍼가 나뉘어도 같은 램프가 이어진다. IT 보이스가 시작하거나 잘릴 때는 상승 363 µs, 하강 952 µs를 기준으로 하고, 지속 중인 엔벌로프 레벨 변화는 틱 길이에 맞춰 보간한다. 샘플 리더는 첫 진입 때 어택을 유지하며, 반복이 시작되면 sinc 보간에 필요한 이웃 샘플을 순방향 또는 왕복 루프에서 읽는다. 이미 만들어진 AMM에도 새 공용 재생 엔진을 사용할 수 있다.

**English.** Gain ramps run on the output frame clock. The sinc reader wraps or reflects its filter taps at the active loop, preserving the attack on first entry. The change is in the shared mixer and requires no new project fields.

**don-fg.it 재검증.** 각 빌드에서 IT를 가져와 AMM을 저장하고 다시 열어 48 kHz 스테레오로 처음부터 연속 렌더했다. 아래는 libopenmpt 0.8.4와 시각·음량 보정 없이 대조한 3초 구간이다. RMS 오차는 두 파형 차이의 선형 실효값이다.

| Seconds | Passage               | Correlation before | Correlation after | RMS error before | RMS error after |
|---------|-----------------------|-------------------:|------------------:|-----------------:|----------------:|
| 0–3     | Opening               |           0.999524 |          0.999569 |        0.0013612 |       0.0013367 |
| 22–25   | Sustained organ loops |           0.998575 |          0.998605 |        0.0025363 |       0.0025369 |
| 48–51   | Ensemble overlap      |           0.987548 |          0.987707 |        0.0072767 |       0.0072361 |

22–25초에는 1–4번 채널의 오르간이 첫 박에서 시작한 51박 길이의 음을 유지한다. 1번 채널만 양쪽에서 따로 렌더한 결과는 상관계수 0.984, 원본 대비 +0.07 dB였다. 전체 믹스의 루프 구간에서는 상관계수가 소폭 높아졌고 RMS 오차는 사실상 같았다.

## MOD·S3M·XM 곡 변환 / Tracker song conversion

1. **패턴의 실제 진행 순서를 따라간다.** 디코더가 만든 첫 번째 곡(서브송 0)의 타임라인을 시간순으로 읽는다. 각 원본 채널을 하나의 AMM 트랙으로 만들고, 이름을 `CH 01`부터 붙인다. 패턴 번호와 행 번호가 반복되더라도 음표는 방문한 시점의 절대 박에 놓인다. 곡 이름이 비어 있으면 파일 이름을 쓴다.

   **English.** Follow the decoded timeline for subsong zero. Create one track per source channel and place events at absolute beats. Revisited pattern rows occupy their visited positions. A missing title falls back to the filename.

2. **틱을 박으로 환산한다.** 디코더 타임라인에서 `beat = tick / 24`다. 예를 들어 speed가 6이면 한 행은 0.25박이다. 120 BPM에서 연속한 두 행의 시작은 0초와 0.125초다. 행별 BPM 변화는 그 위치의 `Tempo` 명령으로 남긴다. BPM 범위는 10–999다.

   **English.** Convert decoded ticks at 24 per quarter note. At speed 6 and 120 BPM, consecutive rows are 0.25 beats or 125 ms apart. Row BPM changes become Tempo controls. Row speed determines spacing independently of BPM.

3. **샘플과 건반 매핑을 복원한다.** 8비트 정수 샘플은 128로, 16비트는 32768로 나누어 읽고 I16으로 저장한다. 디코더가 제공하는 스테레오 실수 샘플은 F32로 유지한다. 멀티샘플 악기는 첫 유효 샘플의 패치를 대표 악기로 삼고, 다른 샘플은 입력 건반별 `keymap` 대상으로 연결한다. 원본에 음 치환이 있으면 `note_map`에 기록한다.

   **English.** Integer source samples become I16 with their decoded channel count. Stereo float samples remain F32. The first valid sample supplies the instrument patch. Remaining keyboard zones reference other patches, and pitch substitutions populate the note map.

4. **음정과 루프를 옮긴다.** 트래커 C-0은 MIDI 12로 대응한다. 기준음은 `clamp(60 − relative_pitch, 0, 127)`, 샘플레이트는 `round(8363 × 2^(finetune/12))`다. 유효한 서스테인 루프를 우선하고 그렇지 않으면 일반 루프를 사용한다. 핑퐁 루프는 내부 프레임을 역순으로 덧붙여 순방향 루프로 바꾼다. 이때 스테레오의 좌우 프레임 쌍을 유지한다.

   **English.** Map tracker C-0 to MIDI key 12. Fold relative pitch into the root key and fine tuning into the sample rate using the formulas above. Prefer the sustain loop over the normal loop. Expand ping-pong loops by appending the interior frames in reverse order, preserving channel alignment.

5. **음을 시작하고 닫는다.** 채널마다 마지막 악기와 열린 음을 기억한다. 다음 음, 릴리스 또는 행 시작의 음 종료에서 앞 음의 길이를 확정한다. 끝까지 열린 음은 마지막 행 끝에서 닫는다. 음을 시작할 때의 악기를 각 노트에도 기록하므로 한 트랙에서 여러 악기를 바꿔 쓸 수 있다. 대응하는 샘플 악기가 없으면 내장 GM 피아노를 사용한다.

   **English.** Maintain the current instrument and open note per channel. A new note, release or row-start note-off closes the previous note. Close remaining notes at the last row's end. Capture the instrument on each note. Missing sample instruments use the bundled GM piano.

6. **볼륨과 패닝을 곡 제어로 만든다.** 샘플 헤더의 초기 음 볼륨, 채널 음소거·초기 볼륨·패닝, XM 샘플 패닝, S3M의 선택적 헤더 패닝 표를 읽는다. 음 볼륨 설정·컷, 채널 볼륨, 패닝 및 지원되는 슬라이드는 필요한 틱에 `NoteVolume`, `Volume`, `Pan` 명령으로 기록한다. 같은 틱에 같은 매개변수와 같은 수치가 나온 채널은 하나의 `Mix.tracks`에 묶는다. 예를 들어 첫 두 채널의 음 볼륨이 절반이면 `{"Mix":{"tracks":[0,1],"parameter":"NoteVolume","percent":50}}` 하나로 표현할 수 있다.

   **English.** Translate sample levels, channel defaults and supported volume, cut, pan and slide effects into automation. S3M header pans and XM sample pans participate where available. Group equal values for the same parameter and tick across tracks. The manual track fader remains available after conversion.

### 직접 재생과 소리가 달라질 수 있는 지점 / Fidelity limits

원본 플레이어는 행과 효과 메모리를 실행하지만, AMM은 변환된 노트와 제어 명령을 재생한다. 변환된 볼륨·패닝 슬라이드는 틱 단위로 남는다. 피치 슬라이드, 비브라토, 복잡한 악기 엔벌로프, FM 합성처럼 AMM 명령이나 샘플로 옮기지 않은 동작은 소리가 달라질 수 있다. 여러 서브송이 있으면 첫 번째만 곡 타임라인으로 만든다. 디코더의 모듈 메타데이터는 샘플 페이로드를 제거한 뒤 `details`에 둔다. 이 정보는 재생 명령이 아니며 원본 파일 바이트도 포함하지 않는다.

The converter materializes notes and supported controls rather than running the source tracker during AMM playback. Pitch effects, complex envelopes and synthesis-only instruments may sound different. Only the first subsong supplies the arrangement. Decoded module metadata without the extracted sample payloads is informational. The original file is not embedded.

## MIDI·악보 / MIDI and scores

- **MIDI 시간과 악기.** 박 기반 SMF 형식 0·1을 읽으며 `beat = absolute_tick / PPQN`이다. 초기 템포 기본값은 120 BPM이다. Tempo 메타 이벤트를 변환하고 원본 트랙과 MIDI 채널의 조합별로 연주 트랙을 만든다. Program Change는 이후 음의 내장 GM 악기를 정한다. MIDI 채널 10은 타악기이며 내장 드럼 샘플 선택 범위는 음 번호 35–81이다. 무음 파일, SMPTE 시간, 형식 2 독립 시퀀스는 지원하지 않는다.

  **English.** Import metrical SMF types 0 and 1. Convert ticks using PPQN and start at 120 BPM unless overridden. Split tracks by source track and MIDI channel. Select bundled GM sounds from program changes and use drum samples 35–81 for channel 10. Files with no notes, SMPTE timing and type 2 sequences are rejected.
- **노트와 컨트롤러.** 노트 강도는 `velocity / 127`이다. 0 강도의 Note On은 Note Off로 취급한다. 같은 채널·음의 중첩은 먼저 시작한 음부터 닫고, 종료 이벤트가 없는 음은 0.25박을 유지한다. CC 1은 Wheel, 2는 Dynamics, 74는 Brightness, 7은 Volume, 10은 Pan, 11은 Expression, 64는 Pedal이 된다. 수치는 `value × 100 / 127`로 환산한다. 같은 MIDI 채널을 공유하는 트랙에는 해당 제어가 함께 적용된다. 채널 애프터터치는 Pressure로, 14비트 피치 벤드는 중앙 8192를 정확히 50%로 환산하여 Bend로 저장한다.

  **English.** Normalize velocity by 127. A zero-velocity Note On closes a note. Match repeated keys FIFO within a MIDI channel. Unclosed notes retain 0.25 beats. The listed CC messages generate Mix events for all tracks on their channel. Channel aftertouch maps to Pressure. Pitch bend maps to Bend at full 14-bit resolution, with the centre exactly 50 percent.
- **MIDI 가사와 추가 제어.** 줄바꿈이 있는 가사 트랙에서는 첫 음절의 시각을 LRC 줄 시작으로, 같은 줄의 후속 음절 시각을 A2 표식으로 기록한다. 줄바꿈이 없는 트랙은 가사 이벤트마다 한 줄을 만든다. 시각은 MIDI 템포 변화를 반영한다. 별도 이름이 없는 CC 0–119는 `{"MidiCc":번호}`로, 개별 건반 애프터터치는 `{"KeyPressure":음번호}`로 기록한다.

  **English.** MIDI lyric events become line-timed LRC, with inline timing for syllables in tracks containing line breaks. Other supported CCs below 120 and per-key pressure retain their controller or key number in Mix events.
- **MusicXML.** `score-partwise` 악보의 파트별로 트랙을 만들고 음높이, 길이, 쉼, 화음, 타이, 첫 파트의 템포 지시를 읽는다. 초기 악기는 내장 피아노다. 악보의 조판과 모든 표현 기호를 복제하는 변환은 지원하지 않는다.

  **English.** Partwise MusicXML supplies one track per part, with pitches, durations, rests, chords, ties and tempo directions from the first part. The initial instrument is a bundled piano. Engraving and arbitrary performance markings are outside this importer's scope.

## 변환 결과 확인 / Checking the result

**기록 모드**에서 처음과 마지막 음의 위치, 템포가 바뀌는 마디, **00 곡 제어**의 대상 채널·값을 확인한다. 루프나 여러 샘플을 쓰는 악기는 **악기 모드**에서 낮은음과 높은음을 각각 길게 눌렀다 놓아 본다. 저장한 AMM을 다시 열어 같은 구간을 듣고, 필요하면 플레이어의 원본 직접 재생과 비교한다. MIDI 경로는 저장소의 짧은 연주 예제로 시험할 수 있다. [GM Sequence](../examples/gm-sequence.mid)

In Record mode, check note endpoints, tempo changes and the target indices of automation. In Instrument mode, hold and release notes across the range of a mapped instrument. Reopen the saved AMM and compare the same passage with direct source playback. The linked MIDI fixture exercises the MIDI import path.
