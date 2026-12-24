# Amigo シリーズ · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [イタㇰ（全言語）](../../docs/readme/README.md) · **アイヌ イタㇰ**

スマホ アニ タイコ、PC のキーボード アニ メロディを重ねて シノッチャ ヤン。楽器 イサㇺ（楽器がなくても）、初めてのウポポを作れます。

サンプルを共用する AMI ネワ AMM は 0.2.0 以降で開いて ヤン。画面の一部は 0.1.4 で撮影しました。

[インストーラーをダウンロード](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [初めてのシノッチャを録音する](#first-take) · [シノッチャ（演奏）と編集](../../docs/playing.md) · [機種ごとの画面 ヌカㇻ](../../docs/screenshots/README.md)

[マニュアル](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain) · [レッスン](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ain) · [イェイェㇷ゚（楽器）を探す](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [プライバシーポリシー](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[コードのライセンス](../../LICENSE) · [ウポポ ネワ イェイェㇷ゚（曲と楽器）の利用条件](../../MUSIC.md) · [フォントに関する表記](../../assets/Korean-font-LICENSE.txt)

## どのアプリを開きますか？

- [Amigo Musician](#musician) — イェイェㇷ゚ カㇻ ヤン。メロディに伴奏を付けます。
- [Amigo Instrument](#instrument) — スマホ アニ ピアノ、タイコ シノッチャ ヤン。
- [Amigo Player](#player) — ウポポ ヌ ヤン。ウポポ リスト カㇻ ヤン。

## インストール

PC 用パッケージ オㇿ タ アプリが 3 つ入っています。Android オッタ、Instrument ネワ Player は別々に表示されます。

- **Windows 10/11** — 64 ビット版 MSI をインストールし、スタートメニューから起動 ヤン。ポータブル ZIP はすべて展開してから起動します。
- **Linux** — Ubuntu オッタ、PPA または DEB を使います。Flatpak バンドルはソフトウェアマネージャーで開いて ヤン。
- **Android 8+** — ダウンロードフォルダ オッタ APK を開いてインストール ヤン。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 公式 PPA アニ 3 つのアプリをシネ スイ（一度に）インストールできます。アルファ版もあります。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

`add-apt-repository` コマンド イサㇺ（ないとき）は、先に `sudo apt update`、`sudo apt install software-properties-common` の順に実行 ヤン。

アプリのメニューから起動 ヤン。次からは Ubuntu の「ソフトウェアの更新」で更新します。インストール済みの版と候補は `apt policy amigo-suite` アニ ヌカㇻ ヤン。

### Linux オッタ アプリ シネㇷ゚ パテㇰ（1 つだけ） · AppImage x86_64

使いたいアプリの AppImage を保存し、実行権限を付けてダブルクリック ヤン。アプリのメニューとファイルマネージャーの「アプリケーションで開く」の一覧に登録するには、ファイルのレヘ（名前）を合わせてダウンロードフォルダ オッタ 次のコマンドを実行します。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

同じコマンドをスイ（もう一度）実行すると登録を解除できます。ダイアログ イサㇺ なら `--integrate` で登録、`--unintegrate` で解除します。移動または差し替えたファイルはスイ 登録 ヤン。 [FUSE なしで実行](../../README.dev.md#linux-appimage)

## 画面のイタㇰ（表示言語）を変える

初めはシステムのイタㇰです。アプリ シネㇷ゚ シネㇷ゚（それぞれ）イタㇰを変えるとすぐに反映され、次に開いたときも同じです。最初の項目を選ぶと自動選択に戻ります。

- **Amigo Musician** — `設定 → イタㇰ / Language`
- **Amigo Player** — PC オッタ 右クリック、Android オッタ「開く」ボタンを長押し ヤン。 → `イタㇰ / Language`
- **Amigo Instrument** — 「楽器 オㇱケ」の上でイタㇰを選択 ヤン。

ウポポのレヘ（曲名）、ウポポ イタㇰ（歌詞）、自分で付けたイェイェㇷ゚のレヘは変わりません。イギリス イタㇰ、カンコㇰ イタㇰで出るメッセージもあります。クウェンヤ語の翻訳は試験段階です。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

手をたたいたハウェ（音）を録音して、鍵盤 アニ シノッチャ ヤン。ピアノ ネワ タイコを別々のチャンネルに録ると、ピアノはそのままでタイコ パテㇰ（ドラムだけ）録り直したり音量を変えたりできます。

[ACE Music](https://acemusic.ai) · [AI アニ ウポポやフレーズを作る](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="シノッチャの動画 ヌカㇻ · Jingle Bells (1:03)">
  </picture>
</a>

[シノッチャの動画 ヌカㇻ · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 初めてのシノッチャを録音する

[First Light · AMM](../../examples/first-light.amm) · [レッスン](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ain)

1. **練習ウポポを開く** — 上の First Light はイェイェㇷ゚（楽器）内蔵版。ダウンロード ヤン。 ファイル → ウポポを開く… オッタ first-light.amm を選ぶと、Melody チャンネルと楽器 Bell keys が用意されます。
2. **3 つのハウェを試しに聴く** — 楽器 オッタ Bell keys を選び、Q=C4 を ヌカㇻ ヤン。 Q、E、T の順に押して離します。 波形の再生カーソルと鍵盤の C4、E4、G4 を ヌカㇻ ヤン。
3. **シノッチャのチャンネルを加える** — 演奏 オッタ チャンネル一覧の + チャンネル を押して ヤン。 アシㇼ チャンネルを選び、楽器欄の Bell keys を ヌカㇻ ヤン。 トゥ チャンネルは同じハウェを使います。アシㇼ チャンネルにはまだノート イサㇺ。
4. **初めのハウェから録音** — アシㇼ チャンネルを選び、開始ハクを 0 にして 録音クオンタイズ をオンにします。 ● 録音 を押すと最初のハウェを待ちます。 Q、E、T をシネ ハクずつ間を空けて弾き、■ 停止 を押して ヤン。 ブロックが 3 つ残ります。
5. **ブロックの移動と長さの編集** — 編集 の横表示で G4 ブロックの中央を右へ半拍引き、開始ハクを 2.5 にします。 右端を引いてシネ ハクまで伸ばして ヤン。 Ctrl+Z で長さの編集を取り消し、Ctrl+Y でやり直します。
6. **シノッチャを保存する** — ファイル → 別名で保存… を選び、my-first-take.amm と入力して保存 ヤン。 このウポポには楽器が入っています。 編集履歴を保存するまでウポポを開いたままにしてください。
7. **編集履歴を保持する** — 同じプロジェクトを開いたまま ファイル → 編集履歴を保存… を選択 ヤン。 先ほどのウポポと同じフォルダに my-first-take.amr のレヘで履歴を保存します。 AMM にはウポポ、AMR には編集した時点を行き来する履歴が入ります。
8. **初めのイネ ハクを WAV に書き出す** — ファイル → 音声を書き出す… を選択 ヤン。 WAV、ステレオ、選択範囲 を選び、開始に 0、終了に 4 を入れます。 全体ミックス を選び、書き出し… で my-first-take.wav を保存 ヤン。

### イネ ショウセツ（4 小節）から始める作曲とアレンジ

`ファイル → アシㇼ ウポポ` · Studio Kit / Studio Piano

1. 再生を止めた状態で F8 を押し、`シノッチャ ウカラㇷ゚`を開いて ヤン。Studio Kit オッタ、シネ ショウセツを 16 マスに分け、1・5・9・13 番に C2、5・13 番に D2 を置きます。このショウセツをあと 3 回コピー ヤン。
2. Studio Piano オッタ、C · G · Am · F をイネ ハク（4 拍）ずつ入れ、アルペジオに展開して ヌ ヤン。メロディに合うコードの候補も表示できます。
3. アレンジでリンクしたフレーズは一緒に変わります。オシケ（最後）のフレーズ パテㇰ 変えるには、Ctrl を押しながらドラッグして独立コピーを作ります。
4. 重なったハウェのクリㇷ゚はクロㇲフェードでつなぎます。シネ 機器の複数の入力を別々に録り、入力 シネㇷ゚ シネㇷ゚ 好きなテイㇰを選べます。
5. アナログ、FM、ウェーブテーブル アニ ハウェ カㇻ ヤン。音色や音量がどう変わるか、10 種類のカーブから選びます。
6. マスター オッタ 統合ラウドネスとトゥルーピークを分析し、元のウポポと比べ ヤン。

[シノッチャ ウカラㇷ゚](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#studio-1) · [アレンジ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#studio-2) · [シンセサイザー](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#studio-3)

### 楽器 · ミキサー

楽器読み込み… オッタ AMI、SF2、SF3 のどれかを開き、使うプリセットにチェックを入れて セレクト · 追加 を押して ヤン。 ここでトラッカーファイルからイェイェㇷ゚も取り出せます。 作ったハウェは 音色集書き出し… で選び、AMI の楽器集に保存します。

ベースのコンプレッサーを有効にし、そのサイドチェーンソースを自身の信号からキックドラムチャンネルに変更します。 キックが鳴ったときだけベースがわずかに減衰するまでしきい値を下げます。 次のハクでまだベースが静かなら、リリース時間を短くします。

### [拍子とハクの始まり](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-1)

メトロノームの最初の印は強拍。停止中もクリックのハウェは続く。録音待機中に最初のハウェを出すと、そこからハクを数え直す。

「演奏」で 4/4 を選び、メトロノームをオンにして ヤン。クリックのハウェを4回数え、6/8 に変え ヤン。 6/8 は付点4分音符2つでシネ ショウセツ。最初の印に戻る時、高いクリックのハウェも一緒に戻るか ヌ ヤン。

### [シーン オㇿ クリㇷ゚](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-2)

「ライブ」の表は横一列がシーン、縦一列がチャンネル。マスは元のウポポのトゥムを参照。シーン切替時、クリㇷ゚ イサㇺ のマスではそのチャンネルが止まる。

ショウセツがいくつもあるウポポを止め、「ライブ」で「シーンの提案」の結果を ヌカㇻ ヤン。「提案を使う」を押し、空いたマスは「自動入力」で開始ハクと長さを決めて入れ ヤン。 最初の行を開始し、2行目を「次の小節」に予約 ヤン。ショウセツの境で再生の印が移る。シネ マスを押すと、そのチャンネル パテㇰ 切り替わる。

### [シノッチャを編曲に加える](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-3)

「シノッチャ 録音」は実際に起きた切替を記録。「編曲に加える」でウポポの終わりにノートと音量・パンの制御が加わる。残響やハウェの重なりは変わることがある。

「シノッチャ 録音」をオンにし、シーンを2つ順に演奏 ヤン。フェーダーを下げて上げ、「すべて停止」の後「編曲に加える」を押して ヤン。 加えたショウセツを ヌ ヤン。「元に戻す」を1回押し、次に「やり直す」。編曲に加えなかったシノッチャは、ウポポを閉じると消える。

### [ゲームのウポポ切替](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-5)

「ハウェの強さ」に合わせて、チャンネルのハウェが出たり止まったりする。次のシーンと繰り返し回数を決めて条件をオンにすると、境目の「ハウェの強さ」で行き先が変わる。

「ゲーム状態」をオンにし、タイコの基準を 0.7 に設定 ヤン。「ハウェの強さ」を 0.6 から 0.7 に上げ、切替の長さを2ハクにして、10種のカーブから Linear と Ease を比べ ヤン。 「等電力」の切替の真ん中で音量を ヌ ヤン。ピークも ヌカㇻ ヤン。✦ で背景のウポポに短いウポポを1回重ねる。通常のプレーヤーでは基本の編曲が聞こえる。

[エンジンでリアルタイム制御](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [ウポポ ハウェの高さを直す](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-6)

「ウポポ ハウェ」に独唱を取り込み、「自動解析」で実際のハウェの高さが線に、目標のハウェがブロックになる。50 ms より短いものと高さが不確かなものは飛ばす。

調を自動で選び、「自動補正」を押して ヤン。ブロックを上下に引き、補正の強さと切替時間を調整 ヤン。ビブラート 100% で元のハウェの揺れを残す。 元のハウェと補正後のハウェを比べ、アシㇼ チャンネルに加え ヤン。「ノートに変える」で選んだ楽器が今のハクから目標のハウェを出す。

### [パートを分ける](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-7)

HPSS は打撃音と持続音を分ける。ウポポ ハウェ パテㇰ 取り出す機能ではない。ACE-Step Base は機器に入れたローカルモデルで選んだパートを推定する。

10分以内のウポポを取り込み、HPSS で分けたハウェをシネㇷ゚ シネㇷ゚ ヌ ヤン。モデルがあればタイコ パテㇰ 選んで分け、同じトゥムを比べ ヤン。 ハウェが弱い時は警告を ヌカㇻ ヤン。元のハウェが混じることも、抜けることもある。必要なパート パテㇰ アシㇼ チャンネルに加え ヤン。 初期設定 アナㇰ 原音 ノ タイミング トゥラ 左右 ノ 位置 アン。AI 信号 ポロンノ 弱イ チキ、ドラム タ ベース タ 信号解析 パテㇰ コㇿ HPSS 候補 エネ 別表示。モデル出力 パテㇰ ヌ クス ACE-Step パテㇰ エヤイコシㇻㇺスイ。

### [ライブラリと共有](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-8)

「ク ファイル」にフォルダーを登録すると、すぐ下の AMI、AMM、AML を探せる。公式ダウンロードはリンク先のファイルも受け取り、大きさと SHA-256 を確認する。

GitHub のリストで Disco Shark の出典と利用条件を ヌカㇻ ヤン。ダウンロードすると ArcadeBand も一緒に届く。「別名で保存」でレヘを変えてから編集 ヤン。 共有するファイルとリンク先のファイルは同じフォルダーに アヌ ヤン。楽器と歌詞も含めて配布の権限を ヌカㇻ ヤン。出典と利用条件を記入 ヤン。「共有フォルダー カㇻ…」は機器の中でコピーを作る パテㇰ。アップロード イサㇺ。

<a name="ai"></a>

### AI アニ ウポポやフレーズを作る

PC オッタ `AI → インストールと接続…` を開いて ヤン。入っているのは連携機能 パテㇰ。モデルや外部ツールがなくても録音、編集、再生ができます。

[ACE Music](https://acemusic.ai) V1 Flash — イェイェㇷ゚ パテㇰ（楽器だけ）でアシㇼ ウポポを作るときや、パートを編集するときは [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) をインストールします。[Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) の第 5 条と付録 A を ヌカㇻ ヤン。利用条件とダウンロードに同意してから、`タン デバイス · Flash インストール`、`パ / 接続`の順に押して ヤン。

**Lego** — メロディを加えたりウポポのトゥム（区間）を入れ替えたりするには、[ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) と[ベースモデル](https://huggingface.co/ACE-Music/acestep-v15-base)の利用条件を ヌカㇻ ヤン。計算に使う機器とインストール先を選び、条件に同意してからインストールします。すでにある環境はフォルダを選んで接続できます。

モデルは公式配布元から機器に直接ダウンロードされます。外部ツールとモデルには Amigo の MIT ライセンスは適用されません。 [AI · MCP](../../docs/ai-integration.md)

### ウポポを保存して共有する

再生を止め、`ファイル → 音声を書き出す…` で `曲全体` と `全体ミックス` を選択 ヤン。MP3、WAV、FLAC、Ogg のどれかで保存すれば、Amigo がなくてもウポポを聴けます。

楽譜 で楽器チャンネルを選択して A4 ページをプレビューする。 幅に合わせる を選択し、PDF 保存… をクリックして選択されたパートのすべてのページをベクター PDF として保存する。 楽譜 オッタ、4/4拍子と16分ノート（1/16）のグリッドを使います。

[鍵盤](../../docs/playing.md#pc-키보드-연주) · [ノート編集](../../docs/playing.md#타임라인-탐색) · [ウポポ イタㇰ](../../docs/playing.md#곡-정보와-가사) · [ミキサー](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

ピアノ、タイコ、ベースギター、フルートに触れると、触れたところが光って上にハウェのレヘ（音名）が出ます。アシㇼ イェイェㇷ゚を作るときは自分の写真にタッチ領域を描きます。シノッチャの途中で編集するには隅の鉛筆を長押し ヤン。

![タイコに触れたトキの C2 表示](../../docs/screenshots/instrument-drums.png)

### スマホ アニ タイコを録音する

1. PC ネワ スマホ、シネ ネットワークに接続 ヤン。PC の Musician オッタ `入力 → 接続を許可` をオンにし、スマホ オッタ `Musician 接続` を押して PC を選択 ヤン。接続すると PC オㇿワ ハウェ アㇱ。
2. トゥ 機器（2 台）の確認番号を ヌカㇻ ヤン。同じときだけ PC オッタ `接続を許可` を押してください。
3. `入力 → ゾーンを編集…` オッタ スマホを選択。`対象` を Studio Kit のチャンネルにして `適用` を押して ヤン。
4. スマホ オッタ ドラムセットを開き、Musician の `演奏` モードで「録音」を押して ヤン。初めの一打から録音されます。

PC では既定のブラウザで開きます。自分で作ったイェイェㇷ゚はそのブラウザ オッタ 保存されます。

### [スマホでウコ シノッチャ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#learn-4)

PCで接続を許可しても、最初はパッド操作の権限 イサㇺ。「自動 · 選択」は最初の割当チャンネルを使う。全権限ならシーン切替と「すべて停止」もできる。

Amigo Instrument をつなぎ、シネ チャンネル パテㇰ 操作を許可 ヤン。スマホで「ライブパッド」を開き、マスを押してフェーダーを動かし ヤン。 PCでそのチャンネル パテㇰ 変わるか ヌカㇻ ヤン。つなぎ直した後も配置を ヌカㇻ ヤン。アシㇼ 機器には権限をあらためて設定 ヤン。

[楽器](../../docs/playing.md#터치-악기) · [入力](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

[Parallax Postcard](../../samples/modules/parallax-postcard.amm) をダウンロードし、フォルダボタンで開いて ヤン。ノートが真ん中の線を通るトキに光ります。AMM のほかに MIDI、MOD、XM、S3M、IT も聴けます。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="シノッチャの動画 ヌカㇻ · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[シノッチャの動画 ヌカㇻ · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Amigo Player オッタ ウポポ リストを開き、ウポポを加えて ヤン。 行を引いて順番を決め、AML として保存します。 相対パスのリストはフォルダ構成を保ち、AMM とリンク先の AMI 楽器集も一緒に渡します。 自動再生でウポポが飛んだら、警告アイコンにポインターを置いて理由を ヌカㇻ ヤン。

ウポポ リストの + でウポポを加え、リピートやシャッフルをオンにして ヤン。メニューからリストを保存できます。AML を開くと今のリストが入れ替わり、最初のウポポから再生します。

PC オッタ 右クリック、Android オッタ「開く」ボタンを長押し ヤン。 → `リスト保存…`

Android オッタ、画面をロックしてもウポポは続きます。ロック画面で再生を操作できます。終了するときは最近使ったアプリの一覧で Player を閉じて ヤン。

## ウポポ アヌ

AMM ファイル オㇿ タ イェイェㇷ゚ オカ。シネ ファイル Player アニ アヌ、Musician アニ アカㇻ。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — クリスマス ウポポ タ バンジョー ウタㇻ スチールドラム ウコイタㇰ。イギリス イタㇰ、カンコㇰ イタㇰ アニ アエウタㇻ。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — アンチカㇻ アトゥイ サモロ アラパ。シティポップ オㇿ タ ベース、シンセ アヌ。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — ピアノ ワルツ オㇿ タ クラリネット シノッチャ。イタㇰ シネ シネ ヘネ シリ アシㇼ。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 「くるみ割り人形」オㇿ タ チェレスタ、ピチカート アヌ。ウポポ トゥラ 解説 アヌカㇻ。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — ハープ トゥラ オーボエ シノッチャ。第2幕「情景」オㇿ タ 25 チャンネル アヌ。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — ベース シンコペーション オㇿ タ シンセ エイタㇰ。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — オルガン ウラハ ポン タㇷ゚、ステレオ パッド トゥラ アヌ。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 70 イェイェㇷ゚ シネㇷ゚ シネㇷ゚ アヌ。ウポポ イタㇰ オㇿ タ レヘ アヌカㇻ。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58 タ リード ハウェ リㇰ オマン。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31 タ キック イサㇺ。ベース ネワ コーラス アヌ。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — パテㇰ 8 小節 ギター ネワ ベル シネㇷ゚ シネㇷ゚ アヌ。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — タㇺ AML ネワ エトコ タ アン 3 ウポポ シネ フォルダー オㇿ タ アヌ。

[ウポポ ウパㇱクマ、利用条件](../../MUSIC.md)

## どのファイルを残しますか？

| ファイル | 使い道               | 一緒に残すもの                                                                   |
|----------|----------------------|----------------------------------------------------------------------------------|
| AMM      | 編集できるウポポ     | 外部のイェイェㇷ゚をリンクしたときは、対応する AMI も必要です。                    |
| AMI      | イェイェㇷ゚（楽器集） | ウポポと楽器集の相対パスは変えないでください。                                   |
| AML      | ウポポ リスト        | ウポポのパス パテㇰ（パスだけ）なので音楽ファイルも必要です。                    |
| AMR      | 編集の履歴           | 同じレヘの AMM とシネ フォルダ オㇿ タ（一緒のフォルダに）置けば履歴が戻ります。 |

> 編集の履歴がいらなければ、AMR パテㇰ（AMR だけ）消してもかまいません。AMM オㇿ タ 保存したウポポは引き続き再生、編集できます。

外部のイェイェㇷ゚も含めてシネ ファイル（1 ファイル）で送るには、`ファイル → 音源を埋め込んで保存…` を選択 ヤン。

## 困ったとき

- ハウェが聞こえなければ、文字を入れる欄の外をクリックし、スイ シノッチャ ヤン（もう一度演奏してください）。 ハウェ → 出力 で デバイスの既定値 を適用してみる。 上部の マスター、00 ソング コマンド の オール ミュート、チャンネルの 消音·ソロ ボタン、および OS のオーディオ出力デバイスの順に確認する。
- ファイルマネージャーで AMM ファイルを開くか、Amigo Player を共有先として選択します。 アプリがリストにない場合は、プレイヤーのフォルダボタンを使用します。 AML プレイリストに警告が表示されている場合、長押しして 音楽フォルダー接続… を通じて曲フォルダへのアクセスを許可します。 スクリーンを閉じても再生は続きます。 通知のメディアカードを使用して一時停止または終了できます。 利用可能なボタンはデバイスによって異なります。
- 編集を間違えたら、Ctrl+Z で戻すか、`編集 → 履歴` オッタ 戻りたい時点を選択 ヤン。
- GitHub でウポポや動画の情報 パテㇰ 表示されるときは、ダウンロードボタンを押して ヤン。

## ブラウザ オッタ 学ぶ

- [マニュアル](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ain) — シノッチャの動画 トゥラ 編集画面 ヌカㇻ ヤン。
- [レッスン](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ain) — 鍵盤を押すところからウポポの保存まで、8 ステㇷ゚のアニメーションに沿って試して ヤン。
- [イェイェㇷ゚（楽器）を探す](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 好きなハウェを探し、AMI の楽器集をダウンロード ヤン。

インターネットなしで見るには、[リポジトリ全体の ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) を展開し、`docs/guide` オㇿ タ アン `index.html`、`tutorial.html`、`instruments.html` をブラウザで開いて ヤン。動画や練習用のウポポが再生できるよう、フォルダの構成を変えないでください。

[プライバシーポリシー](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [開発とビルド](../../README.dev.md)
