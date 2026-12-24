# Amigo 套件 · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [所有語言](../../docs/readme/README.md) · **繁體中文**

用手機打鼓，再用電腦鍵盤彈一段旋律。就算手邊沒有樂器，也能寫出自己的第一首曲子。

共用取樣音檔的 AMI 和 AMM 檔案，請用 0.2.0 以上版本開啟。部分畫面擷取自 0.1.4 版。

[下載安裝檔](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [錄下第一次演奏](#first-take) · [演奏與編輯](../../docs/playing.md) · [各平台螢幕擷取畫面](../../docs/screenshots/README.md)

[使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hant) · [搜尋樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [隱私權政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[程式碼授權條款](../../LICENSE) · [音樂與樂器使用條款](../../MUSIC.md) · [字型聲明](../../assets/Korean-font-LICENSE.txt)

## 該開啟哪個應用程式？

- [Amigo Musician](#musician) — 製作樂器，為旋律加上伴奏。
- [Amigo Instrument](#instrument) — 用手機彈鋼琴或打鼓。
- [Amigo Player](#player) — 聽音樂，建立播放清單。

## 安裝

電腦版安裝套件包含三個應用程式。在 Android 上，Instrument 和 Player 會分開顯示。

- **Windows 10/11** — 安裝 64 位元的 MSI 套件，從「開始」功能表啟動。若使用免安裝版 ZIP，請先解壓縮所有檔案再執行。
- **Linux** — 在 Ubuntu 上請使用 PPA 或 DEB 套件。請用軟體管理員開啟 Flatpak 套件。
- **Android 8+** — 開啟「下載」資料夾裡的 APK 即可安裝。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 透過官方 PPA 就能一次安裝三個應用程式。官方 PPA 也提供 Alpha 版。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

如果沒有 `add-apt-repository` 指令，請先依序執行 `sudo apt update` 和 `sudo apt install software-properties-common`。

從應用程式選單啟動。日後可透過 Ubuntu 的軟體更新程式更新，並用 `apt policy amigo-suite` 查看已安裝的版本和候選版本。

### 在 Linux 上單獨使用一個應用程式 · AppImage x86_64

儲存所需應用程式的 AppImage，賦予執行權限後按兩下即可啟動。若要將它加入應用程式選單和檔案管理員的「開啟檔案」程式清單，請將下列指令中的檔名換成實際檔名，在下載資料夾中執行。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

再執行一次相同的指令即可取消註冊。若未出現對話方塊，請用 `--integrate` 註冊，用 `--unintegrate` 取消註冊。移動或替換檔案後，請重新註冊。 [不使用 FUSE 執行](../../README.dev.md#linux-appimage)

## 變更顯示語言

第一次開啟時會使用系統語言。各應用程式可分別設定，變更會立即生效，下次啟動時也會保留。選回第一項即可恢復自動選取。

- **Amigo Musician** — `設定 → 語言 / Language`
- **Amigo Player** — 在電腦上按滑鼠右鍵，在 Android 上長按「開啟」按鈕。 → `語言 / Language`
- **Amigo Instrument** — 在樂器庫頂端選擇語言。

曲名、歌詞和你自訂的樂器名稱都會維持原樣。部分訊息會以英文或韓文顯示。昆雅語翻譯仍在實驗階段。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

錄下拍手聲，試著用琴鍵彈奏。把鋼琴和鼓分別錄在不同通道，就能單獨重錄鼓聲或調整鼓的音量，不會影響鋼琴的部分。

[ACE Music](https://acemusic.ai) · [用 AI 創作樂曲與樂句](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="觀看演奏影片 · Jingle Bells (1:03)">
  </picture>
</a>

[觀看演奏影片 · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 錄下第一次演奏

[First Light · AMM](../../examples/first-light.amm) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hant)

1. **開啟練習歌曲** — 下載上方內含樂器的 First Light。在檔案 → 開啟歌曲…選取 first-light.amm，即可載入 Melody 通道和 Bell keys 樂器。
2. **試聽三個音符** — 在樂器模式下選擇 Bell keys，確認設定為 Q=C4。依序按下並放開 Q、E 和 T。觀察波形上的播放游標，確認琴鍵上的 C4、E4 和 G4。
3. **新增演奏通道** — 在演奏模式下，按通道清單中的+ 通道。選取新通道，確認樂器欄顯示 Bell keys。兩個通道使用相同的音色，新通道中還沒有音符。
4. **從第一個音開始錄音** — 選取新通道，將起始拍設為 0 並開啟錄音量化。按下● 錄音，程式就會等待第一個音。依序彈奏 Q、E、T，每拍一個音，再按■ 停止。畫面上會留下三個音符區塊。
5. **移動音符區塊並調整長度** — 在編輯的橫向檢視中，將 G4 音符區塊的中央向右拖曳半拍，讓起始拍變成 2.5。拖曳右邊緣，將音符延長到一拍。按 Ctrl+Z 復原剛才的長度變更，再按 Ctrl+Y 重做。
6. **儲存您的演奏** — 選擇檔案 → 另存新檔…，輸入 my-first-take.amm 並儲存。這首練習曲的檔案已內含樂器。儲存編輯歷程前，請先別關閉這首曲子。
7. **保留編輯歷程** — 讓同一個專案保持開啟，選擇檔案 → 儲存編輯歷程…。將編輯歷程存成 my-first-take.amr，放在剛才建立的樂曲所在的資料夾中。AMM 儲存樂曲，AMR 儲存編輯歷程，方便你在不同編輯時間點之間切換。
8. **將前四拍匯出為 WAV** — 選擇檔案 → 匯出音訊…。選擇 WAV、立體聲和選取範圍，再將開始設為 0，結束設為 4。選擇完整混音，按匯出…儲存 my-first-take.wav。

### 從四小節開始作曲與編曲

`檔案 → 新增歌曲` · Studio Kit / Studio Piano

1. 在播放停止時按 F8，開啟`作曲工具`。在 Studio Kit 將一小節分成 16 格，第 1、5、9、13 格放入 C2，第 5、13 格放入 D2。再把這一小節複製三次。
2. 在 Studio Piano 依序輸入 C · G · Am · F，每個和弦各占四拍，再試著把和弦展開成琶音。你也可以取得適合這段旋律的和弦建議。
3. 編曲中互相連結的樂句會一起變動。若只想改最後一個樂句，請按住 Ctrl 拖曳，建立獨立的副本。
4. 用交叉淡化銜接重疊的音訊片段。同一裝置的多路輸入可以分開錄音，再為每一路挑選喜歡的錄音版本。
5. 用類比合成、FM 合成或波表合成製作聲音。從十種曲線中挑選一種，控制音色或音量的變化。
6. 在主輸出分析整合響度和真峰值，再與原曲比較。

[作曲工具](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#studio-1) · [編曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#studio-2) · [合成器](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#studio-3)

### 樂器 · 混音器

透過匯入樂器…開啟 AMI、SF2 或 SF3，勾選想要的預設組，再按所選樂器 · 新增。這裡也可以從 Tracker 檔案擷取樂器。在匯出音色庫…中選取自己製作的音色，存成 AMI 樂器組。

開啟貝斯的壓縮器，將側鏈輸入從自身訊號切換成大鼓通道。調低閾值，讓貝斯只在大鼓響起時稍微降低音量。如果到了下一拍貝斯的音量仍然偏低，試著縮短釋放時間。

### [拍號與起拍位置](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-1)

節拍器的第一個標記代表強拍。停止播放後，節拍器仍會繼續打拍子。待命錄音時，一彈出第一個音，就會從那一刻重新數拍。

在「演奏」中選取 4/4，開啟節拍器。數完四聲後，試著切換到 6/8。 在 6/8 拍裡，兩個附點四分音符合起來是一小節。確認指示回到第一個標記時，是否同時聽到較高的節拍聲。

### [場景與片段](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-2)

「現場」表格的每一橫列代表一個場景，每一直欄代表一個通道。儲存格會參照原曲的某一段。切換場景時，空白儲存格對應的通道會停止播放。

選一首有好幾個小節的曲子，停止播放。在「現場」按「建議場景配置」，查看結果後按「套用建議配置」。用「自動填入」設定起始拍和長度，填好空白儲存格。 啟動第一列，預約第二列在「下一小節」啟動。進入下一小節時，播放標記就會移動。按一下個別儲存格，只會切換對應的通道。

### [將演出加入編曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-3)

「錄製演出」會記下實際發生的切換。按下「加入編曲」後，曲尾會新增音符和音量、聲像的控制資料。殘響和聲音重疊的效果可能會有些不同。

開啟「錄製演出」，依序演奏兩個場景。把推桿往下拉再往上推，按「全部停止」後，再按「加入編曲」。 聽聽新增的小節，按一次「復原」，再按「重做」。關閉歌曲時，尚未加入編曲的演出就會消失。

### [切換遊戲音樂](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-5)

各通道會隨著緊張度的變化加入或退出。設定下一個場景和循環次數，再啟用條件，系統就會在切換點依緊張度決定接下來的路徑。

開啟「遊戲狀態」，將鼓的門檻值設為 0.7。把緊張度從 0.6 提高到 0.7。將轉換長度設為 2 拍，從十種曲線中選出 Linear 和 Ease 來比較。 聽聽「等功率」轉換到一半時的音量，並檢查峰值。按 ✦，讓短樂句搭著背景音樂播放一次。一般播放器會播放預設編曲。

[在引擎中即時控制](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [編輯人聲的音高](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-6)

在「人聲」匯入獨唱錄音，按「自動分析」，就能看到實際音高曲線和目標音方塊。短於 50 ms 或音高不確定的音會略過。

自動選取調性後，按「自動校正」。上下拖曳方塊，調整校正強度和轉換時間。將顫音設為 100% 就能保留原本的音高起伏。 比較原音和校正後的聲音，將結果加入新通道。按「轉換為音符」後，選取的樂器就會從目前這一拍開始演奏目標音。

### [分離聲部](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-7)

HPSS 會將敲擊聲和持續音分開，無法單獨擷取人聲。ACE-Step Base 會使用本機已安裝的模型來推估所選聲部。

匯入一首長度不超過 10 分鐘的曲子，分別試聽 HPSS 分離出的聲部。如果有模型，請只選鼓來分離，比較同一段的效果。 分離出的聲音偏弱時，請查看警告。結果可能混入原音或漏掉某些音，請只將需要的聲部加入新通道。 預設模式保留原音的時序和立體聲定位。若 AI 輸出太弱，鼓和貝斯會另列僅由訊號分析產生的 HPSS 候選。只聽模型輸出時，單選 ACE-Step。

### [資料庫與分享](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-8)

在「我的檔案」登錄資料夾後，就能搜尋直接放在該資料夾裡的 AMI、AMM、AML 檔案。下載官方資源時，會一併下載關聯檔案，並核對檔案大小和 SHA-256。

在 GitHub 清單中確認 Disco Shark 的來源和使用條款後再下載。ArcadeBand 也會一併下載。請先用「另存新檔」換個檔名再編輯。 請將要分享的檔案和關聯檔案放在同一個資料夾。確認你有權散布所有內容，包含樂器和歌詞，並註明來源和使用條款。「建立共用資料夾…」只會在本機建立副本，不會上傳。

<a name="ai"></a>

### 用 AI 創作樂曲與樂句

在電腦上開啟`AI → 安裝與連線…`。應用程式只內建串接功能。即使沒有模型和外部工具，也能錄音、編輯和播放。

[ACE Music](https://acemusic.ai) V1 Flash — 若要創作新的器樂曲或編輯聲部，請安裝 [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)。請詳閱 [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) 第 5 條和附錄 A，同意條款及下載後，依序按下`在本機安裝 Flash`和`啓動或連線`。

**Lego** — 若要加入旋律或替換段落，請查看 [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) 和[基礎模型](https://huggingface.co/ACE-Music/acestep-v15-base)的使用條款。選好運算裝置和安裝位置，同意條款後再安裝。也可以選取現有環境的資料夾來連結該環境。

模型會直接從官方發布網站下載到你的裝置。Amigo 的 MIT 授權條款不適用於外部工具和模型。 [AI · MCP](../../docs/ai-integration.md)

### 儲存與分享

停止播放，在`檔案 → 匯出音訊…`中選擇`整首歌曲`和`完整混音`。存成 MP3、WAV、FLAC 或 Ogg，就算沒有 Amigo 也能聆聽。

在樂譜模式下選取樂器通道，預覽 A4 頁面。選擇適合寬度，再按PDF 儲存…，所選聲部的所有頁面就會存成向量格式的 PDF。樂譜使用 4/4 拍號與十六分音符（1/16）格線。

[琴鍵](../../docs/playing.md#pc-키보드-연주) · [編輯音符](../../docs/playing.md#타임라인-탐색) · [歌詞](../../docs/playing.md#곡-정보와-가사) · [混音器](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

輕觸鋼琴、鼓、貝斯或長笛，觸碰的位置就會亮起，上方會顯示音名。建立新樂器時，可以在自己的照片上畫出觸控區域。演奏時長按角落的鉛筆圖示即可編輯。

![輕觸鼓時顯示 C2](../../docs/screenshots/instrument-drums.png)

### 用手機錄鼓

1. 將電腦和手機連上同一個網路。在電腦的 Musician 啟用`輸入裝置 → 允許連線`，再於手機上輕觸`連線至 Musician`並選取電腦。連線後，聲音會從電腦播放。
2. 只有在兩台裝置顯示的確認碼相符時，才在電腦上按下`允許連線`。
3. 在`輸入裝置 → 區域 · 編輯…`選擇手機，將`目標`設為 Studio Kit 通道，再按下`套用`。
4. 在手機上開啟爵士鼓組，並在 Musician 的`演奏`模式下按「錄音」。系統會從第一次敲擊開始記錄。

在電腦上，Instrument 會在預設瀏覽器中開啟。自製的樂器也會儲存在該瀏覽器中。

### [用手機合奏](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#learn-4)

即使在 PC 上核准連線，打擊墊的操作權限預設仍是關閉的。「自動 · 選取」會選取獲配的第一個通道。取得完整權限後，還能切換場景及使用「全部停止」。

連接 Amigo Instrument，只開放一個通道的操作權限。在手機上開啟「現場打擊墊」，點一下儲存格，再移動推桿。 在 PC 上確認是否只有對應的通道發生變化。重新連線後也要確認配置，並為新裝置重新設定權限。

[樂器](../../docs/playing.md#터치-악기) · [輸入裝置](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

下載 [Parallax Postcard](../../samples/modules/parallax-postcard.amm)，按資料夾按鈕開啟。音符通過中線時會亮起。除了 AMM，也能播放 MIDI、MOD、XM、S3M 和 IT 檔案。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="觀看演奏影片 · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[觀看演奏影片 · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

在 Amigo Player 開啟播放清單，加入樂曲。拖曳各列來調整順序，再存成 AML。若清單使用相對路徑，請保留資料夾結構，將清單連同 AMM 檔案和連結的 AMI 樂器組一併傳送。若自動播放跳過某首曲子，將滑鼠指標移到警告圖示上即可查看原因。

在播放清單按 + 加入樂曲，開啟重複播放或隨機播放。你可以從選單儲存清單。開啟 AML 會取代目前的清單，並從第一首開始播放。

在電腦上按滑鼠右鍵，在 Android 上長按「開啟」按鈕。 → `儲存清單…`

在 Android 上，鎖定螢幕後音樂會繼續播放。你可以在鎖定畫面控制播放。若要結束，請從最近使用的應用程式中關閉 Player。

## 試聽範例曲目

每個 AMM 檔案都內含樂器。只要下載一個檔案，就能用 Player 播放或用 Musician 編輯。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — 斑鳩琴和鋼鼓交替演奏這首耶誕歌曲，英文與韓文歌詞同步顯示。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — 跟著貝斯和合成器的城市流行樂節奏，沿著夜色中的海岸兜風。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — 單簧管在鋼琴圓舞曲的伴奏下奏出歌唱般的旋律，歌詞逐音節變色。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 搭配隨樂曲顯示的解說，聽聽《胡桃鉗》裡的鋼片琴和弦樂撥奏。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — 雙簧管在豎琴伴奏下奏出主題。試著分軌聆聽第二幕場景的 25 條音軌。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — 合成器回應著貝斯的切分節奏。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — 管風琴在反拍上響起，與立體聲鋪底音色交織。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 依序試聽70種樂器，歌詞區會顯示樂器名稱。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58時，主奏的音高往上滑。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31時，大鼓停下，只剩貝斯與合唱。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — 開頭8小節由吉他和鈴聲交替演奏。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — 將這份播放清單和正上方的3首曲子存放在同一個資料夾。

[各曲目來源與使用條款](../../MUSIC.md)

## 哪些檔案要保留？

| 檔案 | 用途         | 須一併保留的項目                                  |
|------|--------------|---------------------------------------------------|
| AMM  | 可編輯的樂曲 | 若有連結外部樂器，請保留對應的 AMI。              |
| AMI  | 樂器組       | 保留樂曲和樂器組之間的相對路徑。                  |
| AML  | 播放清單     | 清單只存放樂曲路徑，因此也要保留音樂檔。          |
| AMR  | 編輯歷程     | 和同名的 AMM 放在同一個資料夾，即可還原編輯歷程。 |

> 若不需要編輯歷程，可以只刪除 AMR。儲存在 AMM 裡的樂曲仍能播放和編輯。

若要把外部樂器和樂曲合成一個檔案傳送，請選擇`檔案 → 儲存內嵌音源副本…`。

## 常見問題

- 若沒聽到聲音，請在文字輸入欄外按一下，再試著演奏。 試著在音訊 → 輸出裝置套用裝置預設值。依序檢查頂端的主音量、00 樂曲指令中的全部靜音、通道的靜音·獨奏按鈕和作業系統的音訊輸出裝置。
- 在檔案管理員中開啟 AMM，或選擇分享給 Amigo Player。若清單中沒有這個應用程式，請用 Player 的資料夾按鈕開啟。若 AML 播放清單出現警告，請長按並透過連結音樂資料夾…允許存取樂曲資料夾。關閉畫面後仍會繼續播放。你可以利用通知中的媒體卡片暫停播放或結束程式。可用的按鈕可能因裝置而異。
- 若編輯有誤，請按 Ctrl+Z 復原，或到`編輯 → 編輯歷程`選擇要還原的時間點。
- 若 GitHub 只顯示樂曲或影片的檔案資訊，請按下載按鈕。

## 用瀏覽器學習

- [使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hant) — 搭配演奏影片探索編輯畫面。
- [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hant) — 跟著 8 個步驟的動畫練習，從按下琴鍵到儲存樂曲。
- [搜尋樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 找出喜歡的音色，下載 AMI 樂器組。

若要離線瀏覽，請解壓縮[完整儲存庫 ZIP 壓縮檔](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)，再用瀏覽器開啟 `docs/guide` 裡的 `index.html`、`tutorial.html` 和 `instruments.html`。請維持原本的資料夾結構，讓影片和練習曲都能正常播放。

[隱私權政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [開發與建置](../../README.dev.md)
