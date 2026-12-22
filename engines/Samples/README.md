# 디스코상어 · Disco Shark

## 재생하기

데모에는 디스코상어 한 곡과 직접 합성한 악기 9개가 들어 있습니다. 아래에서 사용하는 엔진의 씬을 열고 실행하세요.

- **Godot 4.5 이상** — 프로젝트에 `addons/amm`을 복사하고 에디터를 다시 엽니다. `addons/amm/Samples/DiscoShark.tscn`을 F6으로 재생합니다. 내보내기 때 리소스 이외 파일 필터에 `*.ami, *.amm, *.bytes, *.txt`를 추가하세요.
- **Unity 6** — `Assets/AmigoAudio/Samples/DiscoShark.unity`를 열고 Play를 누릅니다. UPM판은 Package Manager의 Samples에서 Disco Shark를 가져옵니다. 한 프로젝트에는 한 배포판만 사용하세요. Audio, IMGUI, Image Conversion 모듈을 켜세요.
- **Unreal 5.8** — AmigoAudio를 활성화하고 C++ 프로젝트의 Editor 타깃을 빌드합니다. 플러그인 콘텐츠를 표시하고 `/AmigoAudio/Samples/DiscoShark`를 열어 재생합니다. 게임으로 내보낼 때 이 맵을 쿠킹 목록에 넣으세요.

스페이스바나 PLAY로 재생과 일시정지를 전환합니다. RESET은 처음으로 돌아가 정지합니다. 좌우 건너뛰기 버튼으로 한 마디씩 이동하거나 재생 막대와 음량을 드래그하세요. LOOP를 끄면 곡이 끝날 때 멈춥니다.

120 BPM, 44마디, 88초 곡입니다. 8초에 첫 가사가 나옵니다. 영어는 위에서 민트색으로, 한국어는 아래에서 금색으로 노래한 부분이 채워집니다. 56초에 리듬이 가벼워지고 64초에 온음 위로 전조합니다. 80초에는 두 마디 동안 가사가 사라졌다가 84초에 마지막 인사가 나옵니다.

## Playback

Open the scene for your engine at the path above. In Godot restart the editor, press F6 and include the listed non-resource filters on export. In Unity use either the Assets package or the Package Manager sample with Audio, IMGUI and Image Conversion enabled. In Unreal build the C++ Editor target, enable Show Plugin Content and include the map in your cook list.

Space toggles playback. Reset stops and rewinds. Step a bar with the two beat buttons or drag the seek and volume sliders. Turn off Loop to stop after 88 seconds. Follow the English line in mint and Korean in gold from 0:08. Try seeking to the instrumental break at 1:20 and the farewell at 1:24.

## 파일 구성 / Assets

`DiscoShark.amm`과 `ArcadeBand.ami`는 같은 폴더에 둡니다. Unity의 두 파일은 일반 플레이어로 열 때만 뒤의 .bytes를 뗍니다. 한영 가사는 AMM에 같은 시각의 두 행으로 저장됩니다. 각 행은 독립적인 확장 LRC 음절 시각을 가집니다. 엔진은 재생 위치에서 각 행의 진행 글자 수를 읽어 표시합니다.

Keep DiscoShark.amm and ArcadeBand.ami in the same folder. DiscoShark.bytes contains 48 frames per bar with 96 waveform peaks and 32 spectrum bins per frame. Five visual lanes group the nine tracks. The final three-byte events pack the lane in the low three bits, the upper start bits in the remaining five, then the low start byte and the duration in sixteenths.

DiscoLyrics.bytes contains the rendered text for this song, so no Korean font installation is required. Each of 78 rows has 40 little-endian 16-bit prefix widths, followed by a single 960 × 3744 transparent PNG. The playback clock and both sung prefixes come from the AMM lyrics API. The texture contains no font files. Regenerate it when changing the lyrics.

## 권리 / Rights

디스코상어의 곡, 가사, 합성 음원과 시각화 자료에는 보유 권리 범위에서 CC0 1.0이 적용됩니다. 출처는 DiscoShark.txt에 있습니다. 데모 코드는 MIT이며 런타임의 고지는 Third-Party Notices.txt에 있습니다.

Disco Shark uses nine synthesized sounds and new lyrics inspired by an oral camp game. See DiscoShark.txt for sources and the CC0 1.0 dedication. Text was typeset with Noto Sans CJK KR Bold. Scene code is MIT. Retain licenses/Amigo-MIT.txt for the code. AI assisted music, lyrics, synthesis and scene development.

## 게임 상태로 믹스 바꾸기 / Adaptive mix

세 엔진 모두 연주 중 상단의 **EXPLORE** 버튼을 누르면 베이스와 타악기 음량이 20%로 내려갑니다. **BATTLE** 버튼은 선율과 화음을 22%로 낮추고 리듬을 원래 크기로 돌립니다. **ORIGINAL** 버튼은 전체 채널을 원래 크기로 복원합니다. 120 BPM에서 한 마디인 4박, 약 2초에 걸쳐 Ease-in-out으로 움직입니다. 전환 도중에 다른 버튼을 누르면 그 순간의 음량에서 이어집니다. 탐색하거나 처음으로 되돌리면 적용한 믹스가 초기화됩니다.

During playback, select **EXPLORE** for a softer rhythm section, **BATTLE** to bring the groove forward, or **ORIGINAL** to restore the song mix. These game events schedule four-beat gain changes on the audio clock. Seeking or resetting clears the changes. The waveform and spectrum show the original reference mix. The buttons use the nine original tracks and require no additional bank or scene data.

상단의 네 점은 엔진이 보낸 박 이벤트를 받아 현재 마디에서 몇 번째 박을 연주 중인지 표시합니다. The four lights in the header follow beat events from the runtime. The visual clock leads audible sound by the output buffer latency.
