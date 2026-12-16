# 아미고의 화면 가속과 샘플 편집·오디오 렌더링 성능

Linux 데스크톱에서 2026년 12월 14일에 측정했다. CPU는 Ryzen 7 3700X, GPU는 Radeon RX 9070 XT다. 이 결과는 한 시스템에서 측정한 개발 빌드의 비교이며 다른 기기의 성능을 보장하지 않는다.

## 적용 범위

1. 뮤지션과 플레이어는 `AMIGO_PROFILE=1`일 때 60프레임마다 UI 구성 시간과 GL 완료까지의 경과 시간을 기록한다. 이 모드에서만 연속 갱신과 `glFinish`를 요청한다.
2. 뮤지션은 채널별로 음표 시작 시각과 누적 최대 종료 시각을 색인한다. 화면 진입 전에 시작한 긴 음표도 찾는다. 파형 패널은 32프레임부터 단계별로 최솟값과 최댓값을 저장하고 양 끝의 불완전한 구간을 원본에서 읽는다.
3. 뮤지션은 악기 파형과 타임라인 음표 배경을 OpenGL 3.3 인스턴스로 그린다. 서로 겹치는 음표는 기존 그리기 순서를 유지한다. 글자와 마우스 판정은 egui가 맡는다.
4. 데스크톱 플레이어는 파형 잔광, 스펙트럼 막대와 피크, 채널 선과 음표를 셰이더로 그린다. Android 플레이어는 하드웨어 가속 Canvas를 사용하도록 설정하고 각 미터의 격자선 10개를 한 번에 전달한다.
5. 인스트루먼트는 데스크톱과 Android에서 공유하는 연주면의 사진과 터치 효과를 서로 다른 캔버스에 그린다. 크기, 옥타브, 글꼴, 악기 또는 터치면 편집에 따라 배경을 갱신한다.
6. 뮤지션에서 ‘파형 처리 · 반복과 기준음 분석’을 펼치면 별도 스레드에서 wgpu 연산 장치를 준비한다. 피치 변환, 시간 조절 시 조각의 정렬 위치 탐색, 반복점의 1차 탐색과 기준음 분석에 사용한다. 최종 겹침 합성과 경합하는 반복점·기준음 후보의 정밀 비교는 CPU가 맡는다.

1~6단계에서는 실시간 믹싱, AMM 탐색 체크포인트, 파일 형식과 게임 엔진 런타임을 유지했다. GPU로 변환해서 저장한 음원에는 부동소수점 계산 차이가 남을 수 있다.

## 화면 비교

쇼팽 피아노 협주곡 전 악장 파일을 두 앱에서 동시에 열었다. 뮤지션 1540×1000, 플레이어 700×370에서 측정했다. 두 조건 모두 egui 자체의 GL 렌더링과 2단계 캐시를 사용했다. 기존 방식은 `AMIGO_GRAPHICS=classic`으로 전용 셰이더를 끈 상태다.

| 화면             | 기존 UI ms | 가속 UI ms | 기존 완료 ms | 가속 완료 ms | 시간 감소 |
| ---------------- | ---------: | ---------: | -----------: | -----------: | --------: |
| 기록 타임라인    |     10.174 |     10.001 |       13.408 |       13.064 |      2.6% |
| 악기 파형        |      6.705 |      6.685 |       13.526 |       12.747 |      5.8% |
| 플레이어 재생 중 |      1.024 |      1.079 |        2.526 |        1.825 |     27.8% |

- UI는 앱 화면 구성에 걸린 CPU 경과 시간이다. 완료 시간은 UI 진입부터 마지막 진단 콜백에서 GL 작업이 끝날 때까지이며, 화면에 표시되기까지의 지연이나 순수 GPU 실행 시간과는 다르다.
- 개발 프로필에서 egui 검사 기능을 켰다. 60프레임 묶음별 중앙값을 다시 중앙값으로 집계했다. 기록 모드는 7~15번째 묶음, 전환 후 악기 모드는 2~10번째, 플레이어는 로딩이 끝난 46~85번째 묶음을 사용했다. 초기 로딩 구간의 플레이어 완료 시간은 1.991 → 1.717ms였다.
- 타임라인의 차이는 작아 부하 변동에 영향을 받는다. 플레이어는 CPU에서 데이터를 준비하는 시간이 소폭 늘었지만 프레임 완료 시간이 줄었다.
- 별도의 1180×790 초기 비교에서 전용 셰이더를 끄고 색인과 파형 캐시를 추가했을 때 기록 화면은 13.034 → 12.391ms, 악기 화면은 9.527 → 8.716ms였다. 창 크기가 달라 위 표의 감소율과 합산하지 않는다.
- Chromium에서 1200×780의 2단 피아노를 네 곳 누른 채 50회씩 30묶음 그렸다. 자바스크립트 호출당 중앙값은 0.018 → 0.008ms, 추가 사진 그리기는 총 3,000 → 0회였다. GPU 완료 시간은 포함하지 않는다. 390×800 편집 화면의 캔버스 정렬과 터치 위치도 확인했다.

## 샘플 편집 비교

아미고 뮤지션 패키지만 테스트 프로필 최적화 수준 3으로 빌드했다. Linux Vulkan에서 48kHz 스테레오 10초 합성 신호를 사용했다. 기준음 분석에는 16kHz의 440Hz 단음 5,000프레임을 사용했다. 각 작업은 5회 중앙값이며 호스트와 장치 간 전송, 결과 읽기, CPU 후처리를 포함한다.

| 작업                         |  CPU ms | GPU 경로 ms | 배속 |
| ---------------------------- | ------: | ----------: | ---: |
| 1.25배속 리샘플링            | 312.604 |       3.220 | 97.1 |
| 음높이 유지, 길이 120%       | 119.126 |      81.723 |  1.5 |
| 길이 유지, 3반음 올리기      | 434.238 |      73.792 |  5.9 |
| 반복점 탐색                  |   2.090 |       1.153 |  1.8 |
| 기준음 자기상관              |   1.635 |       0.946 |  1.7 |

장치 초기화를 포함한 첫 리샘플링은 107.945ms였다. 장치 준비 중에는 CPU가 바로 처리한다. 시간 늘리기의 최대 PCM 절대 오차는 0, 리샘플링은 0.00000030, 길이 유지 이조는 0.00000036이었다. 반복점은 양쪽 모두 184000~308794프레임이었다. 다른 음원의 경계에 가까운 후보는 계산 정밀도에 따라 선택이 달라질 수 있다.

측정 환경의 RADV 드라이버가 Vulkan 적합성 미인증 경고를 출력했다. Windows의 DX12와 Android 실기기 성능은 별도로 측정하지 않았다. Android는 리소스 링크와 Java 소스 컴파일을 확인했다.

## 재현 및 문제 진단

```sh
cargo build --locked --features eframe/inspection --bin amigo-musician --bin amigo-player
song=samples/modules/chopin-op11/chopin-op11-complete.amm
AMIGO_PROFILE=1 AMIGO_GRAPHICS=classic target/debug/amigo-musician "$song"
AMIGO_PROFILE=1 target/debug/amigo-musician "$song"
AMIGO_PROFILE=1 AMIGO_GRAPHICS=classic target/debug/amigo-player "$song"
AMIGO_PROFILE=1 target/debug/amigo-player "$song"
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' \
  --bin amigo-musician compute::tests::compare_hardware -- --ignored --nocapture
```

기존 인스턴스를 닫고 각 조건에서 같은 크기와 구간으로 비교한다. 동시 측정은 앱별로 별도 터미널에서 실행한다. 실제 GPU 테스트는 소프트웨어 어댑터만 있으면 실패하도록 만들었다.

- `AMIGO_GRAPHICS=classic`은 두 데스크톱 앱에서 전용 GL 그리기를 끈다. 미지원 GL 환경과 셰이더 초기화 실패 시에도 기존 그리기를 쓴다.
- `AMIGO_COMPUTE=cpu`는 뮤지션의 샘플 편집 연산을 CPU로 고정한다. 장치 오류, 지원하지 않는 채널 수, 입출력 버퍼당 800만 값을 초과하는 처리 등에도 CPU로 돌아간다. 피치 변환은 출력 65,536프레임 이상에서, 조각 정렬은 후보 구간이 1,024개 이하인 범위에서 GPU를 검토한다.

## 7단계 · 내보내기와 정수 PCM

뮤지션에서 전체 믹스, 구간, 스템과 트랙 음원화를 렌더할 때 10초 간격으로 완성된 4,096프레임 블록 경계의 상태를 보관한다. 재생 탐색과 내보내기의 블록 경계가 달라 별도 키를 쓴다. 스템의 마스터 처리 여부, 음량, 장치와 일괄 처리 크기도 구분한다. 점프 등으로 캐시를 안전하게 재사용할 수 없으면 처음부터 계산한다.

48 kHz 스테레오로 33초 + 157프레임부터 3초를 잘랐다. 시간은 곡을 연 뒤의 렌더링 한 회이며 파일 인코딩은 제외했다. 두 곡 모두 메모리와 디스크에서 1,441,792프레임 지점으로 복원했다. 모든 출력 샘플의 f32 비트가 기준과 일치했다. 이 단축은 CPU 체크포인트만으로 얻었다. 첫 실행에는 저장 비용이 든다.

| 곡           | 캐시 끔 ms | 첫 생성 ms | 메모리 ms | 디스크 ms |
| ------------ | ---------: | ---------: | --------: | --------: |
| 쇼팽 협주곡  |   4091.839 |   4253.014 |   676.634 |   659.161 |
| 운명 1악장   |   3850.381 |   4022.615 |   716.351 |   723.033 |

WAV·FLAC용 정수 변환은 경계값과 클리핑을 포함한 262,144개 값을 사용했다. 첫 회를 제외한 9회 중앙값은 16비트에서 CPU 0.860 ms, GPU 1.104 ms이고 24비트에서 CPU 0.920 ms, GPU 1.089 ms였다. 정수 결과는 모두 같았다. 이 장치에서는 전송을 포함하면 느려서 자동 모드가 CPU를 선택한다. 인코딩은 계속 CPU에서 수행한다.

## 8단계 · 긴 컨볼루션 잔향과 선행 렌더링

데스크톱에서 256프레임 파티션이 128개 이상인 임펄스 응답(IR)에만 적용한다. CPU가 FFT와 앞 16개 파티션, 역변환을 처리한다. GPU는 이미 확정된 입력 이력으로 뒤쪽 잔향을 16블록씩 계산한다. 짧은 IR과 IR이 없는 곡은 기존 믹서를 쓴다.

두 AMM은 파일을 수정하지 않고 메모리에서만 동일한 2초짜리 합성 스테레오 IR과 트랙별 전송량 0.3을 적용했다. 첫 4초를 48 kHz로 렌더한 3회 중앙값이다. 아래는 7~9단계 최종 비교 실행 값이다. 장치와 플레이어 준비 시간은 제외했다. 별도 첫 실행에서 GPU 초기화를 포함한 쇼팽 플레이어 준비에 82.3 ms가 걸렸다. 오차는 [-1, 1] PCM의 CPU 기준 절대 최댓값과 차이의 RMS다.

| 곡           |  CPU ms |  GPU ms | 시간 감소 | 최대 오차 | RMS 오차 |
| ------------ | ------: | ------: | --------: | --------: | -------: |
| 쇼팽 협주곡  | 694.611 | 560.473 |     19.3% |  5.066e-6 | 8.489e-7 |
| 운명 1악장   | 574.303 | 464.443 |     19.1% |  5.402e-6 | 5.602e-7 |

별도 3보이스 시험에서 CPU 체크포인트를 GPU가 사용하지 않는 것을 확인했다. GPU가 저장한 상태를 483,328프레임에서 복원한 뒤, 처음부터 GPU로 계산한 결과와 PCM 차이가 0이었다.

## 9단계 · 실시간 블록 실험

128보이스 지속음과 위의 IR을 사용했다. 각 조건에서 256프레임씩 512회 렌더했다. 한 블록의 시간 예산은 5.33 ms다. 각 GPU 모드 직전에 CPU 대조군을 다시 측정했다. 첫 출력 시각은 별도 실험에서 실제 플레이어 큐를 512프레임 단위로 200회 읽어 측정했다. 처음 채우는 구간을 제외한 버퍼 부족은 네 조건 모두 0회였다. 실제 사운드카드의 지연 측정은 아니다.

| 모드          | 평균 ms | P99 ms | 최대 ms | 예산 초과 | 첫 출력 ms |
| ------------- | ------: | -----: | ------: | --------: | ---------: |
| CPU 선행 기준 |  1.7311 | 2.6359 |  2.7986 |     0/512 |       32.0 |
| GPU 16블록    |  1.5146 | 2.5536 |  8.7442 |     1/512 |       53.3 |
| CPU 단일 기준 |  1.8281 | 2.7717 |  2.9305 |     0/512 |       21.3 |
| GPU 1블록     |  2.0016 | 2.8554 |  3.0396 |     0/512 |       32.0 |

두 GPU 모드 모두 마지막까지 GPU로 동작했다. 최대 오차는 6.892e-8, RMS 오차는 1.247e-8이었다. 16블록 모드는 큐 목표를 최소 160 ms로 유지한다. 단일 블록 모드는 평균 9.5% 느렸다. 초기 이력 전송 후 GPU 대기 제한을 4 ms로 설정했다. 장치 오류나 시간 초과, 유효하지 않은 연산 결과가 발생하면 해당 블록부터 CPU가 계산한다. 단일 블록 처리 시간이 3회 연속 예산을 소진하면 다음 블록부터 CPU로 전환한다. 7.1채널의 17,321프레임에서 강제 전환한 두 시험의 최대 오차는 1.863e-9였다. 장치 콜백과 뮤지션의 실시간 건반 입력은 GPU를 기다리지 않는다.

## 자동 선택

평소에는 환경변수를 지정할 필요가 없다. 화면과 파형 도구에는 앞서 설명한 가속 조건을 적용한다. 데스크톱 오디오는 다음 두 연산의 성능을 각각 검사한다. GPU 사용 여부를 AMM에 기록하지 않으므로 다른 PC에서는 그 장치에 맞게 다시 결정한다.

- **긴 컨볼루션 잔향**은 플레이어의 곡 로딩·출력 채널 수 변경과 뮤지션의 믹스 내보내기 때 판단한다. 해당 버스로 보내는 트랙이 없거나 IR이 128파티션 미만이거나 처리할 분량이 4,096프레임 묶음 8개 미만이면 CPU를 쓴다. 장치 초기화 전에는 묶음 수 × IR 파티션 수 × 출력 채널 수가 32,000 미만인 작업도 CPU에 맡긴다.
- **WAV·FLAC 정수 변환**은 262,144개 값이 한 묶음이다. 파형 연산 장치가 준비돼 있으면 32묶음 이상, 준비 전에는 512묶음 이상에서만 시험한다. 16비트와 24비트 각각에 대해 CPU와 GPU의 변환 결과가 정확히 같아야 한다. 두 처리 시간을 앱 실행 중 재사용한다.

잔향은 해당 IR로 시험하며 CPU에서 한 블록에 걸린 시간을 16배 해 일괄 처리 비용을 추정한다. GPU는 전송과 읽기를 포함해 16블록을 실제로 계산한다. 세 번 측정한 중앙값을 비교해 GPU 처리 시간이 CPU 추정치의 85% 미만이고, 예상 절약 시간이 초기화와 시험 비용 합계의 1.25배를 넘을 때 GPU를 선택한다. 정수 변환도 같은 기준을 쓴다. 곡의 무음 구간이나 다른 앱의 부하에 따라 실제 절약 시간은 달라질 수 있다.

자동으로 GPU를 선택한 후에도 잔향 한 묶음의 처리 시간이 CPU 기준 이상인 상태가 3회 연속 이어지면 현재 묶음부터 CPU로 돌아간다. 재생 시작과 위치 복원 직후의 전체 이력 전송은 이 횟수에서 제외한다. 실시간 연주와 단일 블록 GPU 실험은 자동 전환 대상에서 제외한다.

### 자동 선택 확인

GPU 관련 환경변수를 비우고 `auto_audio` 시험을 단독 실행했다. 128보이스와 2초짜리 합성 IR로 48 kHz 스테레오 6초를 렌더했다. 각 조건 1회이며 초기화와 선택 시간이 포함돼 있다. 같은 256프레임 렌더 루프에 두 작업의 선택 정책을 적용했으므로 파일 인코딩과 오디오 장치 출력 시간은 포함하지 않는다.

- CPU 기준은 2.136초였다. 내보내기 정책은 첫 장치 준비와 판정 76.0 ms를 포함해 1.865초, 선행 렌더 정책은 장치를 재사용해 판정 3.8 ms를 포함해 1.799초였다. 둘 다 16블록 GPU를 선택했고 끝까지 유지했다. CPU 기준 최대 PCM 오차는 7.823e-8, RMS는 1.442e-8이었다.
- 같은 시험에서 하드웨어 GPU 접근이 없는 환경은 두 조건 모두 CPU로 완료했고 PCM은 비트 단위로 일치했다.
- 정수 변환 자동 판정에서 16비트는 CPU 0.893 ms와 GPU 1.106 ms, 24비트는 CPU 0.898 ms와 GPU 1.069 ms로 측정돼 둘 다 CPU를 선택했다.

## 진단 옵션과 재현

- 기본 설정은 자동 선택과 내보내기 체크포인트 사용이다. 아래 환경변수는 비교 실험용이다. `AMIGO_EXPORT_CACHE=off`로 내보내기 캐시를 끌 수 있다.
- `AMIGO_GPU_AUDIO=offline`은 뮤지션 전체 믹스와 구간 내보내기의 긴 잔향을, `ahead`는 데스크톱 플레이어의 긴 잔향을 16블록씩 처리한다.
- `AMIGO_GPU_AUDIO=quantize`는 정수 변환만 실험한다. `all`은 offline, ahead, quantize를 함께 켠다. `realtime`은 별도로 선택하는 플레이어 단일 블록 실험이다.
- `AMIGO_GPU_AUDIO=cpu`로 오디오 가속만 끌 수 있다. `AMIGO_COMPUTE=cpu`는 파형 연산까지 CPU로 고정하며 다른 옵션보다 우선한다. GPU가 없거나 준비에 실패해도 CPU로 재생한다. 자동 선택은 데스크톱 앱에 적용된다. Android와 게임 엔진 런타임은 기존 오디오 경로를 유지한다.

Vulkan RADV Mesa 26.2.4에서 드라이버가 Vulkan 적합성 미확인 경고를 냈다. 실기기 GPU 계산 결과를 해당 환경에서만 검증했다. 두 AMM은 `samples/modules/chopin-op11/chopin-op11-complete.amm`과 `samples/modules/studio-classics/beethoven-fifth-i.amm`에 둔다. 환경 옵션을 해제하고 다음 명령을 실행한다.

```sh
cargo test --locked -p amm-runtime --lib
cargo test --locked --bin amigo-musician --bin amigo-player --bin amigo-instrument
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' \
  --bin amigo-musician acceleration_tests:: -- --ignored --nocapture --test-threads=1
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' \
  --bin amigo-player gpu_bench:: -- --ignored --nocapture --test-threads=1
```

## English summary

The desktop apps use instanced OpenGL rendering with an egui fallback. Instrument separates static photos from touch highlights. Musician prepares a compute device in the background when the waveform tools open. Desktop audio automatically compares CPU and GPU timings for long convolution tails and large integer PCM exports. It selects the GPU only if it saves over 15% per batch and the projected savings cover setup and calibration with a 25% margin. Three consecutive slow batches switch convolution back to the CPU. Desktop exports reuse checkpoints automatically. On this system, batching 16 blocks saved about 19% in offline tests with a synthetic two-second impulse response. Single-block GPU processing was slower than CPU rendering. The audio device callback never waits for GPU work. Use `AMIGO_GRAPHICS=classic` or `AMIGO_COMPUTE=cpu` to disable the respective paths. The tables report median elapsed milliseconds on one Linux machine. The first GPU resampling call took 107.945 ms including initialization. Android device and Windows performance remain unmeasured.

## CPU 처리 경로와 출력 검증 / CPU processing and output checks

2026년 12월 14일 Linux에서 같은 곡과 설정으로 보간 최적화 전후를 비교했다. 첫 네 초를 48 kHz 스테레오, 단일 렌더 스레드로 처리했다. 한 번에 256프레임씩 750블록을 렌더링한 시간의 합을 세 번 구해 중앙값을 기록했다. 곡 로딩, 위치 탐색과 해시 계산은 제외했다. 보이스 128개는 합성 시험 신호이며 앱의 최대 발음 수를 뜻하지 않는다.

| 시험 음원                 | 이전 ms | 이후 ms | 시간 감소 | PCM SHA-256 |
| ------------------------- | ------: | ------: | --------: | :---------- |
| 지속음 128개              | 3986.44 | 1457.40 |     63.4% | 일치        |
| First Light               |   20.89 |   11.14 |     46.6% | 일치        |
| Switchyard at Dawn        |   66.04 |   31.44 |     52.4% | 일치        |
| 쇼팽 피아노 협주곡 1번    |  565.22 |  365.52 |     35.3% | 일치        |
| 베토벤 교향곡 5번 1악장   |  417.98 |  285.31 |     31.7% | 일치        |

- **음원 보간**에서 32개의 입력 프레임이 연속하는 모노·스테레오 구간은 경계를 한 번만 검사한다. 루프의 접합부, 왕복 경계와 잘린 음원의 양 끝은 개별 인덱스 규칙을 따른다. 좌우 누산 순서는 유지한다.
- **스펙트럼**은 Hann 창, FFT 계획과 임시 버퍼를 재사용한다. 플레이어의 주파수별 표시 범위는 출력 샘플레이트가 바뀔 때만 계산한다. 2,000회씩 다섯 번 갱신한 중앙값은 프레임당 26.373 → 4.322 µs였다. 분석에 걸린 시간만 측정했다. 화면이 파형을 읽고 있으면 오디오 스레드는 그 시점의 표시 갱신을 건너뛴다.
- **MusicXML**은 각 성부에서 이미 끝난 음표를 제외하고 마디를 넘어가는 음표를 다음 마디에도 남긴다. 음표 32,000개에 9박짜리 긴 음을 섞은 악보의 XML 생성 시간은 80.00 → 8.58 ms였다. 생성한 XML의 SHA-256이 일치했다. 파일 쓰기는 제외했다.
- **GPU 합성 잔향 시험**은 별도로 진행했다. 동일한 IR을 추가한 쇼팽과 베토벤 시험에서 CPU와 GPU 사이의 최대 절대 PCM 차이는 각각 5.07×10⁻⁶, 5.40×10⁻⁶이었다. 16·24비트 정수 변환은 이 기기에서 CPU가 더 빨라 자동으로 CPU를 선택했다.

### 재현 / Reproduction

저장소 루트에서 아래 명령을 실행한다. 없는 예제 곡은 `skip missing`으로 표시한다. 단일 실행에서도 세 번의 렌더 결과가 다르면 시험이 실패한다. 변경 전후의 해시는 두 버전에서 같은 시험 코드를 실행해 비교한다.

```sh
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' --bin amigo-player mixer_regression_profile -- --ignored --nocapture --test-threads=1
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' --bin amigo-player spectrum_profile -- --ignored --nocapture
cargo test --locked --config 'profile.test.package.amigo-musician.opt-level=3' --bin amigo-musician musicxml_profile -- --ignored --nocapture
```

Each row compares three single-thread runs of the first four seconds at 48 kHz stereo. All five comparisons produced identical PCM hashes with the faster contiguous sample reader. The FFT test measures analysis alone. The 32,000-note export test compares MusicXML bytes before disk I/O. GPU convolution is a separate tolerance-based comparison, with a maximum measured absolute error of 5.40×10⁻⁶ across the two synthetic IR music tests. These figures depend on workload and hardware.
