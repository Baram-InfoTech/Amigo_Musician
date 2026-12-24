# Amigo 系列 · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [所有的語言](../../docs/readme/README.md) · **Tâi-gí**

用手機拍鼓，閣用電腦鍵盤彈一段旋律。就算手頭無樂器，嘛會當做出家己的頭一首歌。

共用取樣音源的 AMI 佮 AMM 檔案，請用 0.2.0 抑是較新的版本開。有一寡畫面是對 0.1.4 版擷取的。

[下載安裝檔](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [錄家己頭一擺的演奏](#first-take) · [演奏佮編輯](../../docs/playing.md) · [逐个平台的畫面](../../docs/screenshots/README.md)

[使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=nan) · [揣樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [隱私權政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[程式碼授權條款](../../LICENSE) · [音樂佮樂器的使用條件](../../MUSIC.md) · [字型聲明](../../assets/Korean-font-LICENSE.txt)

## 欲開佗一个程式？

- [Amigo Musician](#musician) — 家己做樂器，替旋律加伴奏。
- [Amigo Instrument](#instrument) — 用手機彈鋼琴抑是拍鼓。
- [Amigo Player](#player) — 聽歌，做播放清單。

## 安裝

電腦版的安裝套件有包三个程式。佇 Android，Instrument 佮 Player 會分開顯示。

- **Windows 10/11** — 裝好 64 位元的 MSI，對「開始」選單開程式。若是用免安裝版的 ZIP，愛先共檔案攏解壓縮才執行。
- **Linux** — 佇 Ubuntu 請用 PPA 抑是 DEB。Flatpak 套件就用軟體管理員開。
- **Android 8+** — 佇「下載」資料夾開 APK 就會當安裝。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 用官方的 PPA 會當一擺共三个程式攏裝起來。遮嘛有發行 Alpha 版。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

若無 `add-apt-repository` 這个指令，請先照順序執行 `sudo apt update` 佮 `sudo apt install software-properties-common`。

對應用程式選單開。後擺會當用 Ubuntu 的軟體更新程式更新，用 `apt policy amigo-suite` 看已經裝的版本佮候選版本。

### 佇 Linux 干焦用一个程式 · AppImage x86_64

共欲用的程式的 AppImage 存起來，予伊執行權限，閣連紲揤兩擺就會開。欲加去應用程式選單佮檔案管理員的開檔程式清單，請共下跤指令的檔名改做你下載的檔名，佇下載資料夾執行。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

仝一个指令閣執行一擺就會當取消註冊。若無對話框，就用 `--integrate` 註冊，用 `--unintegrate` 取消註冊。檔案若有徙位抑是換過，愛閣註冊一擺。 [免用 FUSE 來執行](../../README.dev.md#linux-appimage)

## 換顯示的語言

頭一擺開是綴系統的語言。逐个程式會當分開改，改了隨生效，後擺開嘛會留咧。揀轉去頭一項就會自動揀語言。

- **Amigo Musician** — `Siat-tīng → Gí-giân / Language`
- **Amigo Player** — 佇電腦揤滑鼠正爿的鈕，佇 Android 就按牢開檔的鈕。 → `Gí-giân / Language`
- **Amigo Instrument** — 佇樂器庫頂懸揀語言。

歌名、歌詞佮家己替樂器號的名攏袂變。有一寡訊息會用英文抑是韓文顯示。昆雅語的翻譯猶咧試驗。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

共拍手聲錄起來，用琴鍵彈看覓。鋼琴佮鼓分開錄佇無仝的聲道，就會當干焦共鼓閣錄一擺，抑是調鼓的音量，鋼琴留原狀。

[ACE Music](https://acemusic.ai) · [用 AI 做歌佮樂句](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="看演奏影片 · Jingle Bells (1:03)">
  </picture>
</a>

[看演奏影片 · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 錄家己頭一擺的演奏

[First Light · AMM](../../examples/first-light.amm) · [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=nan)

1. **開練習曲** — 下載頂懸內建樂器的 First Light。對 Tóng-àn → Khui koa… 揀 first-light.amm，Melody 聲道佮 Bell keys 樂器就準備好。
2. **試聽三个音** — 佇 Ga̍k-khì 揀 Bell keys，確認 Q=C4。照順序按 Q、E、T，逐个放開。看波形頂懸的播放游標佮琴鍵的 C4、E4、G4。
3. **加演奏聲道** — 佇 Chàu-ga̍k 的聲道清單按 + Im-tō。揀新聲道，確認樂器欄是 Bell keys。兩个聲道用仝款音色，新聲道猶無音符。
4. **對頭一个音開始錄** — 揀新聲道，共開始拍設做 0，開 錄音對拍。按 ● Lo̍k-im 等頭一个音。逐拍彈一个，照 Q、E、T 的順序，閣按 ■ Thêng。會賰三个音塊。
5. **徙音塊佮改長度** — 佇 Pian-siá 橫向檢視共 G4 本體向正爿拖半拍，開始拍設做 2.5。拖正爿的尾，加長做一拍。先按 Ctrl+Z 閣按 Ctrl+Y，試看覓復原佮重做長度的修改。
6. **存家己的演奏** — 揀 Tóng-àn → Kái-miâ chûn…，拍 my-first-take.amm 存起來。這个例的樂器囥佇歌檔內底。編輯記錄猶未存進前，歌莫關。
7. **留編輯分枝** — 仝一个專案開咧，揀 Tóng-àn → 儲存編輯歷程…。佇拄才做的歌邊仔存做 my-first-take.amr。AMM 是歌，AMR 是通佇無仝時點走來走去的記錄。
8. **頭四拍匯出做 WAV** — 揀 Tóng-àn → Su-chhut im…。揀 WAV、立體聲佮 選取範圍，開始拍 0，結束拍 4。揀 完整混音，按 Su-chhut… 存做 my-first-take.wav。

### 對四个小節開始作曲佮編曲

`Tóng-àn → Sin koa` · Studio Kit / Studio Piano

1. 停止播放了後按 F8，開 `Chok-khek kang-kū`。佇 Studio Kit 共一个小節分做 16 格，第 1、5、9、13 格囥 C2，第 5、13 格囥 D2。共這个小節閣複製三擺。
2. 佇 Studio Piano 照順序拍入 C · G · Am · F，逐个和弦四拍，閣試看覓共和弦拆做琶音。嘛會當予程式推薦佮旋律合的和弦。
3. 編曲內底連起來的樂句會做伙變。若欲干焦改上尾彼句，就按牢 Ctrl 拖曳，做一个獨立的副本。
4. 用交叉淡化共重疊的音訊片段接起來。仝一台裝置的幾若路輸入會當分開錄，閣逐路揀家己中意的彼擺錄音。
5. 用類比合成、FM 合成抑是波表合成做聲音。對十種曲線揀一種，看音色抑是音量欲按怎變。
6. 佇主控分析整體響度佮真峰值，閣佮原來的歌比較。

[Chok-khek kang-kū](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#studio-1) · [Pian-khik](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#studio-2) · [合成器](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#studio-3)

### Ga̍k-khì · Mixer

對 Su-ji̍p ga̍k-khì… 開 AMI、SF2 抑是 SF3，勾欲用的預設，按 Kéng ê · Ke。佇遮嘛會使對 Tracker 檔抽出樂器。佇 Su-chhut khò͘… 揀家己的音色，存做 AMI 樂器庫。

貝斯開壓縮器，側鏈對家己的訊號換做大鼓聲道。共門檻調低到干焦大鼓響的時貝斯較細聲一點仔。後一拍猶細聲就共釋放時間縮短。

### [拍號佮起拍的所在](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-1)

節拍器頭一个記號就是強拍。停落來的時，節拍器猶是會響。咧等錄音的時，頭一个音一下彈落去，就對彼時閣重算拍數。

佇「Chàu-ga̍k」揀 4/4，開節拍器。算四聲了後，試看覓共伊換做 6/8。 6/8 拍，兩个附點四分音符合做一小節。看覓轉來頭一个記號的時，音較懸彼聲敢有做伙響。

### [場景佮片段](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-2)

「Hiān-tiûnn」的表，一橫逝是一个場景，一直欄是一个音道。一个格仔對應原曲的一段。換場景的時，若拄著空格，彼个音道就會停。

揀一條有幾若小節的歌，先停落來。佇「Hiān-tiûnn」揤「Kiàn-gī tiûnn-kíng」，看過結果才揤「Iōng kiàn-gī」。用「Tsū-tōng thiām」定起拍佮長度，共空格填予滿。 先開頭一逝，閣排第二逝佇後一小節開始。到後一小節，播放的記號就會徙過去。干焦揤一个格仔，就干焦換彼个音道。

### [共演奏加落編曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-3)

「Lo̍k ián-tsàu」會記錄實際有換的所在。揤「Ke ji̍p pian-khik」，就會佇歌尾加音符佮控制音量、左右聲位的資料。殘響佮聲相疊的效果可能會無仝。

開「Lo̍k ián-tsàu」，照順序奏兩个場景。共推桿牽落來閣推懸，揤「Lóng thîng」了後，閣揤「Ke ji̍p pian-khik」。 聽看覓新加的小節，揤一擺「Thè-hôe」，閣揤「Chò koh」。歌關起來，猶未加落編曲的演奏就無去矣。

### [換遊戲音樂](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-5)

音道會綴緊張度的變化加入抑是退出。定好後一个場景佮重播的擺數，閣開條件，到欲換的時就照緊張度決定欲行佗一條路。

開「Iû-hì tsōng-thài」，共鼓的門檻設做 0.7。共緊張度對 0.6 調懸到 0.7。轉換的長度設做 2 拍，對十款曲線揀 Linear 佮 Ease 來比較。 聽看覓「Tíng kong-lu̍t」換到一半的音量，閣看峰值。揤 ✦，予一段短樂句佮背景音樂做伙奏一擺。一般的播放器會播預設的編曲。

[佇引擎即時控制](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [調整歌聲的音懸](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-6)

佇「Kua-siann」匯入獨唱的錄音，揤「Tsū-tōng hun-sik」，就會看著實際音懸的曲線佮目標音的方塊。比 50 ms 較短抑是音懸無確定的音會跳過。

自動揀好調性，才揤「Tsū-tōng kái-tsìng」。共方塊牽懸牽低，調整校正的強度佮轉換的時間。Vibrato 設做 100% 就會留原本歌聲的振動。 共原音佮校正過的聲比較看覓，閣共結果加落新音道。揤「Uānn tsò im-hû」，揀著的樂器就會對這馬這拍開始奏目標音。

### [分開聲部](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-7)

HPSS 會共敲拍聲佮持續音分開，袂當干焦提歌聲出來。ACE-Step Base 用本機裝好的模型來估計揀著的聲部。

匯入一條無超過 10 分鐘的歌，HPSS 分出來的聲部逐个聽看覓。若有模型，就干焦揀鼓來分，閣比較仝一段。 分出來的聲若傷弱，愛看警告。可能會摻著原音，嘛可能會漏音，干焦共需要的聲部加落新音道。 預設模式會留原音的時間佮左右位置。AI 訊號傷弱的時，鼓佮低音會另外列出干焦用訊號分析做的 HPSS 結果。欲聽模型的輸出就干焦揀 ACE-Step。

### [資料庫佮分享](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-8)

佇「Guá ê tóng-àn」登記資料夾，就會當揣直接囥佇內底的 AMI、AMM、AML 檔案。下載官方資料的時，會共有連結的檔案做伙載落來，閣核對檔案大細佮 SHA-256。

佇 GitHub 的清單看清楚 Disco Shark 的出處佮使用條件才下載。ArcadeBand 嘛會做伙載落來。用「Kái-miâ chûn」換一个名才編輯。 欲分享的檔案佮有連結的檔案愛囥佇仝一个資料夾。樂器佮歌詞嘛愛確認敢有權通散布，閣寫出處佮使用條件。「Khui hun-hióng ê kiap…」干焦佇本機做副本，袂上傳。

<a name="ai"></a>

### 用 AI 做歌佮樂句

佇電腦開 `AI → 安裝與連線…`。程式干焦有附連接的功能。無模型佮外部工具嘛會當錄音、編輯佮播放。

[ACE Music](https://acemusic.ai) V1 Flash — 欲做一首新的器樂曲抑是編輯聲部，請安裝 [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)。先看 [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) 第 5 條佮附錄 A，同意條款佮下載了後，先按 `Tī chit tâi an-chong Flash`，才閣按 `Khí-tōng á-sī liân-chiap`。

**Lego** — 欲加旋律抑是換一段，請先看 [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) 佮 [基礎模型](https://huggingface.co/ACE-Music/acestep-v15-base) 的使用條件。揀運算裝置佮欲安裝的所在，同意了後才安裝。若已經有環境，嘛會當揀伊的資料夾來連接。

模型對官方發行的所在直接下載到你的裝置。Amigo 的 MIT 授權條款無適用佇外部工具佮模型。 [AI · MCP](../../docs/ai-integration.md)

### 儲存佮分享

停止播放，佇 `Tóng-àn → Su-chhut im…` 揀 `整首歌曲` 佮 `完整混音`。存做 MP3、WAV、FLAC 抑是 Ogg，無 Amigo 嘛會當聽。

佇 Ga̍k-phó͘ 揀樂器聲道，預覽 A4 紙頁。揀 適合寬度，按 PDF Chûn…，這个聲部全部的頁就存做向量 PDF。樂譜用 4/4 拍，格線一个格是十六分音符（1/16）。

[Khîm-kiān](../../docs/playing.md#pc-키보드-연주) · [Kái im-hû](../../docs/playing.md#타임라인-탐색) · [Koa-sû](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

揤鋼琴、鼓、貝斯抑是長笛，揤著的所在會光起來，頂懸會顯示音名。做新樂器的時，佇家己的相片頂懸畫觸控區域。咧演奏的時，按牢角仔的鉛筆圖示就會當編輯。

![揤鼓的時顯示 C2](../../docs/screenshots/instrument-drums.png)

### 用手機錄鼓

1. 共電腦佮手機連仝一个網路。佇電腦的 Musician 開`Su-ji̍p → 允許連線`，閣佇手機揤`Liân Musician`，揀電腦。連好勢，聲就對電腦出來。
2. 兩台裝置的確認碼仝款，才會使佇電腦按 `允許連線`。
3. 佇 `Su-ji̍p → 編輯區域…` 揀手機。共 `目標` 設做 Studio Kit 聲道，閣按 `Ēng`。
4. 佇手機開鼓組，佇 Musician 的 `Chàu-ga̍k` 模式按錄音。對頭一下拍鼓就開始錄。

佇電腦，Instrument 會用預設的瀏覽器開。家己做的樂器會囥佇彼个瀏覽器內底。

### [用手機合奏](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#learn-4)

就算 PC 已經允准連線，拍板的操作權限起初猶是關咧。「Chū-tōng · 揀」會揀頭一个分配著的音道。權限若攏有，嘛會當換場景佮用「Lóng thîng」。

連接 Amigo Instrument，干焦允准控制一个音道。用手機開「Hiān-tiûnn phah-pán」，揤一个格仔，閣徙看覓推桿。 佇 PC 看覓敢干焦彼个音道有變。閣連線了後嘛愛看配置，新裝置愛閣設定權限。

[Ga̍k-khì](../../docs/playing.md#터치-악기) · [Su-ji̍p](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

下載 [Parallax Postcard](../../samples/modules/parallax-postcard.amm)，用資料夾的鈕開。音符過中央線的時會光起來。除 AMM 以外，MIDI、MOD、XM、S3M、IT 嘛攏會當聽。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="看演奏影片 · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[看演奏影片 · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

佇 Amigo Player 開播放清單，加入歌曲。拖逐逝排好，存做 AML。用相對路徑愛留資料夾結構，AMM 檔佮有連接的 AMI 樂器庫攏愛做伙附。自動播放若跳過一首歌，游標徙去警告圖示就會知原因。

佇播放清單按 + 加歌，開重複播放抑是隨機播放。會當對選單共清單存起來。開 AML 會換掉這馬的清單，對頭一首開始播。

佇電腦揤滑鼠正爿的鈕，佇 Android 就按牢開檔的鈕。 → `Chûn koa-toaⁿ…`

佇 Android，螢幕鎖起來猶原會繼續播歌。會當佇鎖定畫面控制播放。欲結束，就佇最近用過的程式內底共 Player 關掉。

## 試聽範例樂曲

逐个 AMM 檔案攏有附樂器。下載一个檔案，就會當用 Player 聽，抑是用 Musician 編輯。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — 這首聖誕歌內底，斑鳩琴佮鋼鼓一來一往，歌詞有英文佮韓文。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — 綴這首 City Pop 的貝斯佮合成器的節奏，暗時佇海墘駛車兜風。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — 單簧管綴鋼琴的圓舞曲唱出旋律。歌詞會逐个音節變色。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 聽看覓《胡桃鉗》這段舞曲的鋼片琴佮弦樂撥奏，逐个樂句攏有解說。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — 雙簧管綴豎琴的伴奏奏出主題。第二幕的場景分做 25 个聲道。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — 貝斯彈出切分節奏，合成器隨咧應。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — 風琴佇弱拍響起，佮立體聲的襯底音疊做伙。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 70種樂器逐項聽，歌詞欄會顯示樂器名。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 到0:58，主旋律的音滑懸去。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 到1:31，大鼓停落來，賰貝斯佮合唱。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — 頭8小節吉他佮鐘聲輪流奏。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — 共這份播放清單佮頂懸彼3首歌囥佇仝一个資料夾。

[逐首樂曲的來源佮使用條件](../../MUSIC.md)

## 佗幾个檔案愛留咧？

| 檔案 | 用途         | 愛做伙留的物件                                |
|------|--------------|-----------------------------------------------|
| AMM  | 會當編輯的歌 | 若有連接外部樂器，就愛留對應的 AMI。          |
| AMI  | 樂器庫       | 歌佮樂器庫的相對路徑愛留原狀。                |
| AML  | 播放清單     | 清單干焦存歌的路徑，音樂檔嘛愛留咧。          |
| AMR  | 編輯記錄     | 共伊囥佇仝名的 AMM 邊仔，就會當復原編輯記錄。 |

> 若無需要編輯記錄，會使干焦刣掉 AMR。存佇 AMM 內底的歌猶原會當播佮編輯。

欲共外部樂器佮歌囥做一个檔案傳予人，請揀 `Tóng-àn → 儲存內嵌音源副本…`。

## 拄著問題的時

- 若聽無聲，揤文字輸入欄外口，閣彈一擺看覓。 佇 Im-siaⁿ → Su-chhut 試看覓套用 裝置預設值。對頂懸的 Master 看起，閣依序檢查 00 Khòng-chè 的 Choân chēng、聲道的 Chīⁿ-im·To̍k-chàu 按鈕佮系統的聲音輸出裝置。
- 佇檔案管理員開 AMM，抑是揀分享予 Amigo Player。清單若無這个程式，就用播放器的資料夾鈕。AML 清單若有警告，按牢，對 Liân chiap im-ga̍k kiap… 同意讀歌的資料夾。關螢幕嘛會繼續播。通知的媒體卡會使暫停抑是離開。無仝裝置按鈕可能無仝。
- 若改毋著，按 Ctrl+Z 復原，抑是佇 `Pian-siá → Le̍k-sú` 揀欲倒轉去的時間點。
- 若佇 GitHub 干焦看著歌抑是影片的檔案資訊，請按下載鈕。

## 佇瀏覽器內底學

- [使用手冊](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=nan) — 一面看演奏影片，一面熟似編輯畫面。
- [教學](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=nan) — 綴 8 个步驟的動畫做，對揤琴鍵一直到共歌存起來。
- [揣樂器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 揣家己中意的音色，下載 AMI 樂器庫。

欲離線看，先共 [規个儲存庫的 ZIP 壓縮檔](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) 解壓縮，用瀏覽器開 `docs/guide` 內底的 `index.html`、`tutorial.html` 佮 `instruments.html`。資料夾的結構愛留原狀，影片佮練習曲才會當播。

[隱私權政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [開發佮建置](../../README.dev.md)
