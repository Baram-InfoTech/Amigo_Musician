# Amigo 套裝 · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [所有語言](../../docs/readme/README.md) · **粵語**

用手機打鼓，再用電腦鍵盤彈段旋律。就算手頭冇樂器，你都可以寫出自己第一首歌。

共用取樣聲音嘅 AMI 同 AMM 檔案，要用 0.2.0 或以上版本開。部分截圖嚟自 0.1.4 版。

[下載安裝檔](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [錄低你第一次演奏](#first-take) · [演奏同編輯](../../docs/playing.md) · [各平台截圖](../../docs/screenshots/README.md)

[使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=yue) · [搵樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [私隱政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[程式碼授權條款](../../LICENSE) · [音樂同樂器使用條款](../../MUSIC.md) · [字體聲明](../../assets/Korean-font-LICENSE.txt)

## 應該開邊個應用程式？

- [Amigo Musician](#musician) — 整件樂器，幫段旋律加伴奏。
- [Amigo Instrument](#instrument) — 用手機彈琴或者打鼓。
- [Amigo Player](#player) — 聽歌，整播放清單。

## 安裝

電腦版套裝包埋三個應用程式。喺 Android 上，Instrument 同 Player 會分開顯示。

- **Windows 10/11** — 裝好 64 位元 MSI 之後，喺「開始」功能表開啟。用免安裝版 ZIP 嘅話，要先解壓晒所有檔案至好執行。
- **Linux** — 用 Ubuntu 嘅話，請用 PPA 或者 DEB。Flatpak 套件就用軟件管理員開。
- **Android 8+** — 喺「下載」資料夾開個 APK 就可以安裝。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 用官方 PPA 可以一次過裝晒三個應用程式，亦有 Alpha 版提供。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

如果冇 `add-apt-repository` 呢個指令，請先順序執行 `sudo apt update` 同 `sudo apt install software-properties-common`。

喺應用程式選單開啟。之後可以用 Ubuntu 嘅軟件更新程式更新，再用 `apt policy amigo-suite` 睇已安裝嘅版本同候選版本。

### 喺 Linux 淨係用一個應用程式 · AppImage x86_64

儲存你想用嘅應用程式嘅 AppImage，畀佢執行權限，再撳兩下就可以開。想加到應用程式選單同檔案管理員嘅「開啟方式」清單，就將以下指令嘅檔名改成你下載嗰個檔名，再喺下載資料夾執行。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

再行一次同一個指令就可以取消註冊。冇對話框彈出嘅話，用 `--integrate` 註冊，用 `--unintegrate` 取消註冊。搬過或者換過個檔，就要重新註冊。 [唔用 FUSE 都可以執行](../../README.dev.md#linux-appimage)

## 轉換顯示語言

第一次開會跟系統語言。每個應用程式都可以分開改，改完即時生效，下次開都會保留。揀返第一項就會自動揀語言。

- **Amigo Musician** — `設定 → 語言 / Language`
- **Amigo Player** — 喺電腦撳滑鼠右鍵，喺 Android 就長撳「開啟」掣。 → `語言 / Language`
- **Amigo Instrument** — 喺樂器庫頂部揀語言。

歌名、歌詞同你自己改嘅樂器名都唔會變。部分訊息會用英文或者韓文顯示。昆雅語翻譯仲喺試驗階段。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

錄低拍手聲，試吓用琴鍵彈出嚟。將鋼琴同鼓分開錄喺唔同通道，就可以淨係重錄鼓聲或者校鼓嘅音量，鋼琴嗰部分會保持原樣。

[ACE Music](https://acemusic.ai) · [用 AI 作歌同寫樂句](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="睇演奏片段 · Jingle Bells (1:03)">
  </picture>
</a>

[睇演奏片段 · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 錄低你第一次演奏

[First Light · AMM](../../examples/first-light.amm) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=yue)

1. **開啟練習歌** — 下載上面內置咗樂器嘅 First Light。喺 檔案 → 開啟歌曲… 揀 first-light.amm，就會載入 Melody 通道同 Bell keys 樂器。
2. **試聽三個音符** — 喺 樂器 模式揀 Bell keys，睇吓係咪設咗做 Q=C4。順序撳低再放開 Q、E 同 T。睇吓波形上面嘅播放游標同琴鍵上面嘅 C4、E4、G4。
3. **加演奏通道** — 喺 演奏 模式嘅通道清單撳 + 通道。揀新通道，睇吓樂器欄係咪顯示 Bell keys。兩個通道用同一種音色，新通道仲未有音符。
4. **由第一個音開始錄** — 揀新通道，起始拍設做 0，再開 錄音量化。撳 ● 錄音，程式就會等你彈第一個音。順序彈 Q、E 同 T，每拍一個音，然後撳 ■ 停止。畫面會留低三格音符。
5. **移動音符格同調整長度** — 喺 編輯 嘅橫向檢視，拖住 G4 音符格中間向右移半拍，令佢喺第 2.5 拍開始。拖住右邊緣，將個音拉長到一拍。先撳 Ctrl+Z 復原啱啱改嘅長度，再撳 Ctrl+Y 重做。
6. **儲存你嘅錄音** — 揀 檔案 → 另存新檔…，輸入 my-first-take.amm 然後儲存。呢個例子包含一個內嵌樂器。保持歌曲開啟，直到你儲存編輯歷史。
7. **保留你嘅編輯歷史** — 唔好閂住個專案，揀 檔案 → 儲存編輯歷程…。將編輯記錄存做 my-first-take.amr，放喺啱啱整嗰首歌嘅資料夾。AMM 儲存首歌，AMR 儲存編輯記錄，方便你喺唔同嘅編輯時間點之間切換。
8. **將頭四拍匯出做 WAV** — 揀 檔案 → 匯出音訊…。選取 WAV、立體聲同 選取範圍，然後輸入 0 作為開始同 4 作為結束。揀 完整混音 同撳一下 匯出… 以儲存 my-first-take.wav。

### 由四個小節開始作曲同編曲

`檔案 → 開新歌` · Studio Kit / Studio Piano

1. 停止播放之後撳 F8，開啟 `作曲工具`。喺 Studio Kit 將一個小節分做 16 格，喺第 1、5、9、13 格放 C2，第 5、13 格放 D2。再將呢個小節複製多三次。
2. 喺 Studio Piano 順序輸入 C · G · Am · F，每個和弦四拍，再試吓將啲和弦拆成琶音。你仲可以睇吓有咩和弦啱呢段旋律。
3. 編曲入面連結咗嘅樂句會一齊變。想淨係改最後一句，就撳住 Ctrl 拖曳，整一份獨立副本。
4. 用交叉淡化駁埋重疊嘅音訊片段。同一部裝置嘅多路輸入可以分開錄，再逐路揀你最鍾意嗰次錄音。
5. 用模擬合成、FM 合成或者波表合成整聲音。你可以喺十種曲線入面揀一種，控制音色或者音量點樣變。
6. 喺主輸出分析綜合響度同真峰值，再同原曲比較。

[作曲工具](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#studio-1) · [編曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#studio-2) · [合成器](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#studio-3)

### 樂器 · 混音器

喺 匯入樂器… 開 AMI、SF2 或者 SF3，剔選想用嘅預設，再撳 揀咗嘅 · 加入。喺度亦可以由 Tracker 檔案抽出樂器。喺 匯出音色庫… 揀自己整嘅音色，儲存做 AMI 樂器組。

開啟低音結他嘅壓縮器，將側鏈輸入由本身嘅訊號轉做底鼓通道。將閾值調低，等低音結他淨係喺底鼓響嗰陣細聲少少。如果到下一拍仲係細聲，就試吓縮短釋放時間。

### [拍子同起拍位](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-1)

節拍器第一個標記就係強拍。停咗播放，節拍器都會繼續響。等緊錄音嗰陣，一彈第一個音，就會由嗰刻開始重新數拍。

喺「演奏」揀 4/4，開啟節拍器。數完四聲，再試吓轉做 6/8。 6/8 拍入面，兩個附點四分音符就係一小節。睇吓返到第一個標記嗰陣，係咪同時聽到高音嗰下拍子聲。

### [場景同片段](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-2)

「現場」個表每一橫行係一個場景，每一直欄係一個通道。每格都可以引用原曲嘅一段。轉場景嗰陣，如果嗰格係空嘅，對應嘅通道就會停。

揀首有幾個小節嘅歌，停咗播放先。喺「現場」撳「建議場景配置」，睇過結果再撳「套用建議」。用「自動填寫」定好起始拍同長度，填返啲空格。 啟動第一行，再預約第二行喺「下一小節」開始。到咗下一小節，播放標記就會移過去。淨係撳一格，就只會轉嗰個通道。

### [將演出加落編曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-3)

「錄低演出」會記低實際發生過嘅切換。撳「加落編曲」之後，首歌尾會加上音符同控制音量、聲像嘅資料。殘響同啲聲疊埋嘅效果可能會有分別。

開啟「錄低演出」，順住演奏兩個場景。將推桿拉低再推高，撳「全部停晒」之後再撳「加落編曲」。 聽吓新加嘅小節，撳一次「復原」，再撳「重做」。閂咗首歌，未加落編曲嘅演出就會冇咗。

### [轉換遊戲音樂](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-5)

緊張度有變，各個通道就會跟住加入或者退出。設定下一個場景同重播次數，再開啟條件，到切換嗰刻就會按緊張度決定行邊條路。

開啟「遊戲狀態」，將鼓嘅門檻值設做 0.7，再將緊張度由 0.6 調高到 0.7。將過渡長度設做 2 拍，喺十種曲線入面揀 Linear 同 Ease 比較吓。 聽吓「等功率」過渡到一半嗰陣嘅音量，再睇吓峰值。撳 ✦，喺背景音樂上面加播一次短樂句。一般播放器會播預設編曲。

[喺引擎即時控制](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [編輯人聲音高](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-6)

喺「人聲」匯入獨唱錄音，撳「自動分析」，就會見到實際音高曲線同代表目標音嘅方塊。短過 50 ms 或者音高唔確定嘅音會跳過。

自動揀好調性之後，撳「自動校正」。上下拖動方塊，調校校正強度同過渡時間。將震音設做 100% 就可以保留原本嘅音高起伏。 比較原音同校正後嘅聲，再將結果加落新通道。撳「轉做音符」，揀咗嘅樂器就會由而家呢一拍開始演奏目標音。

### [分離聲部](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-7)

HPSS 會將敲擊聲同持續音分開，唔可以淨係抽出人聲。ACE-Step Base 會用本機裝咗嘅模型，估算你揀嘅聲部。

匯入一首唔超過 10 分鐘嘅歌，逐個聽吓 HPSS 分離出嚟嘅聲部。有模型嘅話，淨係揀鼓嚟分離，再比較同一段嘅效果。 分離出嚟嘅聲太弱就睇吓警告。結果可能會夾雜原音，亦可能會漏咗啲音，所以淨係將需要嘅聲部加落新通道。 預設模式會保留原音嘅節奏同左右定位。AI 訊號太弱嗰陣，鼓同低音結他會另外列出淨係靠訊號分析得出嘅 HPSS 候選。淨係想聽模型輸出就單獨揀 ACE-Step。

### [資料庫同分享](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-8)

喺「我嘅檔案」登記資料夾，就可以搜尋直接放喺嗰度嘅 AMI、AMM、AML 檔案。下載官方資源嗰陣，會一併下載關聯檔案，再核對檔案大小同 SHA-256。

喺 GitHub 清單睇清楚 Disco Shark 嘅來源同使用條款先下載。ArcadeBand 都會一齊下載。用「另存新檔」改個檔名再編輯。 將要分享嘅檔案同關聯檔案放喺同一個資料夾。確認你有權分發所有內容，包括樂器同歌詞，並寫低來源同使用條款。「建立分享資料夾…」淨係會喺本機整個副本，唔會上傳。

<a name="ai"></a>

### 用 AI 作歌同寫樂句

喺電腦開啟 `AI → 安裝與連線…`。程式只係內置咗連接功能。冇模型同外部工具，一樣可以錄音、編輯同播放。

[ACE Music](https://acemusic.ai) V1 Flash — 想寫首新嘅器樂曲或者編輯聲部，就要裝 [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)。睇清楚 [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) 第 5 條同附錄 A，同意條款同下載之後，先撳 `在本機安裝 Flash`，再撳 `啓動或連線`。

**Lego** — 想加旋律或者換咗其中一段，請先睇 [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) 同 [基礎模型](https://huggingface.co/ACE-Music/acestep-v15-base) 嘅使用條款。揀好運算裝置同安裝位置，同意條款之後再安裝。已經裝好嘅環境，揀返佢個資料夾就可以連接。

模型會由官方發佈網站直接下載到你部裝置。Amigo 嘅 MIT 授權條款唔適用於外部工具同模型。 [AI · MCP](../../docs/ai-integration.md)

### 儲存同分享

停止播放，喺 `檔案 → 匯出音訊…` 揀 `整首歌曲` 同 `完整混音`。儲存做 MP3、WAV、FLAC 或者 Ogg，冇 Amigo 都聽到。

喺 樂譜 揀一個樂器聲道，去預覽 A4 嘅頁面。揀 適合寬度，然後撳 PDF 儲存…，將選中樂器嘅所有頁面儲存為向量 PDF。樂譜用 4/4 拍號，格線以十六分音符（1/16）為單位。

[琴鍵](../../docs/playing.md#pc-키보드-연주) · [編輯音符](../../docs/playing.md#타임라인-탐색) · [歌詞](../../docs/playing.md#곡-정보와-가사) · [混音器](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

輕觸鋼琴、鼓、低音結他或者長笛，撳到嗰度就會着燈，上面會顯示音名。整新樂器嗰陣，可以喺自己張相上面畫出觸控區域。演奏緊嗰陣，長撳角落嘅鉛筆圖示就可以編輯。

![撳個鼓嗰陣會顯示 C2](../../docs/screenshots/instrument-drums.png)

### 用手機錄鼓

1. 將電腦同手機連去同一個網絡。喺電腦嘅 Musician 開啟`輸入裝置 → 允許連線`，再喺手機撳`連去 Musician`揀電腦。連接之後，聲就會由電腦播出。
2. 兩部裝置嘅確認碼一樣，先至好喺電腦撳 `允許連線`。
3. 喺 `輸入裝置 → 編輯區域…` 揀你部手機。將 `目標` 設做 Studio Kit 通道，再撳 `套用`。
4. 喺手機開套鼓，再喺 Musician 嘅 `演奏` 模式撳「錄音」。由你打第一吓開始錄。

喺電腦上，Instrument 會用預設瀏覽器開。自己整嘅樂器會儲存喺嗰個瀏覽器入面。

### [用手機合奏](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#learn-4)

就算喺 PC 批准咗連線，打擊墊嘅操作權限預設都係關嘅。「自動 · 揀選」會揀獲分配嘅第一個通道。有齊權限就仲可以轉場景同用「全部停晒」。

連接 Amigo Instrument，淨係畀佢控制一個通道。喺手機開「現場打擊墊」，撳一格，再郁吓推桿。 喺 PC 睇吓係咪淨係嗰個通道有變。重新連線之後都要睇吓個配置，新裝置就要重新設定權限。

[樂器](../../docs/playing.md#터치-악기) · [輸入裝置](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

下載 [Parallax Postcard](../../samples/modules/parallax-postcard.amm)，撳資料夾掣開啟。音符經過中線嗰陣會發光。除咗 AMM，你仲可以聽 MIDI、MOD、XM、S3M 同 IT 檔案。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="睇演奏片段 · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[睇演奏片段 · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

喺 Amigo Player 開啟播放清單並加歌。拖曳行到想要嘅順序，儲存為 AML。對於有相對路徑嘅播放清單，保留資料夾結構，包含 AMM 檔案同任何連結嘅 AMI 音庫。如果自動播放跳過咗首歌，將滑鼠移到佢嘅警告圖示上面睇吓點解。

喺播放清單撳 + 加歌，再開啟重複播放或者隨機播放。你可以喺選單儲存清單。開 AML 會取代而家張清單，由第一首歌開始播。

喺電腦撳滑鼠右鍵，喺 Android 就長撳「開啟」掣。 → `儲存清單…`

喺 Android 鎖咗屏幕都會繼續播歌。你可以喺鎖定畫面控制播放。想退出，就喺最近用過嘅應用程式入面閂咗 Player。

## 試聽示範樂曲

每個 AMM 檔都包埋樂器。下載一個檔，就可以用 Player 聽，或者用 Musician 編輯。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — 呢首聖誕歌入面，班祖琴同鋼鼓一唱一和，仲有英文同韓文歌詞。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — 跟住呢首 City Pop 嘅低音結他同合成器節奏，夜晚揸車沿住海邊兜風。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — 單簧管伴住鋼琴圓舞曲唱出旋律，歌詞會逐個音節轉色。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 聽吓《胡桃夾子》呢段舞曲嘅鋼片琴同弦樂撥奏，每個樂句都有同步解說。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — 雙簧管喺豎琴伴奏下奏出主題。第二幕嘅場景分咗做 25 個聲道，可以逐個細聽。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — 低音結他彈出切分節奏，合成器跟住回應。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — 風琴喺弱拍響起，同立體聲鋪底音色疊埋一齊。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 逐件聽吓70件樂器，歌詞欄會顯示樂器名。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 去到0:58，主音會滑上去。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 去到1:31，底鼓停咗，淨返低音結他同合唱。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — 頭8個小節由結他同鐘聲輪流演奏。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — 將呢個播放清單同正上面嗰3首歌放喺同一個資料夾。

[各首樂曲嘅來源同使用條款](../../MUSIC.md)

## 要留低邊啲檔案？

| 檔案 | 用途         | 要一齊留低嘅嘢                                      |
|------|--------------|-----------------------------------------------------|
| AMM  | 可以編輯嘅歌 | 如果連結咗外部樂器，就要留返對應嘅 AMI。            |
| AMI  | 樂器組       | 要保留首歌同樂器組之間嘅相對路徑。                  |
| AML  | 播放清單     | 清單淨係儲存歌曲路徑，所以音樂檔都要留低。          |
| AMR  | 編輯記錄     | 同同名嘅 AMM 放喺同一個資料夾，就可以還原編輯記錄。 |

> 唔需要編輯記錄嘅話，可以淨係刪除 AMR。儲存喺 AMM 嘅歌仍然可以播放同編輯。

想將外部樂器同首歌放埋喺一個檔案度傳送，請揀 `檔案 → 儲存內嵌音源副本…`。

## 遇到問題點算？

- 聽唔到聲嘅話，喺文字輸入框出面撳一下，再試吓演奏。 試吓喺 音訊 → 輸出裝置 應用 裝置預設值。順次序睇吓 總音量（喺最上面）、全部靜音（喺 00 樂曲指令）、聲道嘅 靜音·獨奏 按鈕同操作系統嘅音頻輸出裝置。
- 喺檔案管理器，開啟 AMM 檔案或揀 Amigo Player 做分享目的地。如果清單入面冇呢個 app，用播放器嘅資料夾掣。如果 AML 播放清單顯示警告，撳住佢唔放，透過 連結音樂資料夾… 授予歌曲資料夾存取權。關咗畫面，播放都會繼續。你可以用通知欄嘅媒體卡暫停或退出。可用嘅掣可能視乎裝置而異。
- 改錯咗可以撳 Ctrl+Z 復原，或者喺 `編輯 → 編輯記錄` 揀想返去嘅時間點。
- 如果喺 GitHub 淨係見到歌曲或者影片嘅檔案資料，就撳下載掣。

## 喺瀏覽器學

- [使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=yue) — 一路睇演奏片段，一路熟習編輯畫面。
- [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=yue) — 跟住 8 個步驟嘅動畫，由撳琴鍵學到儲存首歌。
- [搵樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 搵出你鍾意嘅音色，再下載 AMI 樂器組。

想離線睇，就解壓 [成個儲存庫嘅 ZIP 壓縮檔](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)，用瀏覽器開 `docs/guide` 入面嘅 `index.html`、`tutorial.html` 同 `instruments.html`。保留原本嘅資料夾結構，啲影片同練習曲先至播到。

[私隱政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [開發同建置](../../README.dev.md)
