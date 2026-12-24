# Amigo シリーズ · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [すべての言語](../../docs/readme/README.md) · **日本語**

スマートフォンでドラムをたたき、パソコンのキーボードでメロディーを重ねてみましょう。楽器が手元になくても、初めての曲を作れます。

サンプルを共有する AMI と AMM は、0.2.0 以降のバージョンで開いてください。一部の画面は 0.1.4 で撮影しています。

[インストーラーをダウンロード](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [初めての演奏を録音する](#first-take) · [演奏と編集](../../docs/playing.md) · [プラットフォーム別の画面](../../docs/screenshots/README.md)

[使い方ガイド](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja) · [チュートリアル](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ja) · [楽器を探す](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [プライバシーポリシー](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[コードのライセンス](../../LICENSE) · [音楽と楽器の利用条件](../../MUSIC.md) · [フォントに関する表記](../../assets/Korean-font-LICENSE.txt)

## どのアプリを開けばいい？

- [Amigo Musician](#musician) — 楽器を作り、メロディーに伴奏を付けます。
- [Amigo Instrument](#instrument) — スマートフォンでピアノやドラムを演奏します。
- [Amigo Player](#player) — 曲を聴いたり、再生リストを作ったりします。

## インストール

パソコン用の統合パッケージには 3 つのアプリが入っています。Android では Instrument と Player が別々のアプリとして表示されます。

- **Windows 10/11** — 64 ビット版の MSI をインストールし、スタートメニューから起動します。ポータブル版の ZIP はすべて展開してから起動してください。
- **Linux** — Ubuntu では PPA または DEB を使います。Flatpak バンドルはソフトウェアマネージャーで開いてください。
- **Android 8+** — ダウンロードフォルダーの APK を開いてインストールします。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 公式 PPA から 3 つのアプリをまとめてインストールできます。アルファ版も配布しています。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

`add-apt-repository` コマンドがない場合は、先に `sudo apt update` と `sudo apt install software-properties-common` を順に実行してください。

アプリケーションメニューから起動します。以降は Ubuntu の「ソフトウェアの更新」で更新できます。インストール済みのバージョンと候補は `apt policy amigo-suite` で確認できます。

### Linux でアプリを 1 つだけ使う · AppImage x86_64

使いたいアプリの AppImage を保存し、実行権限を付けてダブルクリックします。アプリケーションメニューとファイルマネージャーの「アプリケーションで開く」の一覧に登録するには、ファイル名を実際のものに合わせてダウンロードフォルダーで次のコマンドを実行します。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

同じコマンドで登録を解除できます。ダイアログが表示されない場合は、`--integrate` で登録し、`--unintegrate` で解除します。ファイルを移動または差し替えたら、もう一度登録してください。 [FUSE なしで実行する](../../README.dev.md#linux-appimage)

## 表示言語を変更する

初回はシステムの言語で表示されます。言語はアプリごとに変更でき、すぐに反映され、次回の起動時も維持されます。先頭の項目を選ぶと自動選択に戻ります。

- **Amigo Musician** — `設定 → 言語 / Language`
- **Amigo Player** — パソコンでは右クリックし、Android では「開く」ボタンを長押しします。 → `言語 / Language`
- **Amigo Instrument** — 楽器ライブラリの上部で選びます。

曲名や歌詞、自分で付けた楽器名は変わりません。一部のメッセージは英語または韓国語で表示されます。クウェンヤ語の翻訳は試験段階です。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

手をたたく音を録音して、鍵盤で演奏してみましょう。ピアノとドラムを別々のチャンネルに録音しておけば、ピアノはそのままで、ドラムだけを録り直したり音量を変えたりできます。

[ACE Music](https://acemusic.ai) · [AI で曲やフレーズを作る](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="演奏動画を見る · Jingle Bells (1:03)">
  </picture>
</a>

[演奏動画を見る · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 初めての演奏を録音する

[First Light · AMM](../../examples/first-light.amm) · [チュートリアル](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ja)

1. **練習曲を開く** — 上にある楽器内蔵版のFirst Lightをダウンロードします。ファイル → 曲を開く…からfirst-light.ammを選ぶと、Melodyチャンネルと楽器Bell keysが読み込まれます。
2. **3つの音を試聴する** — 楽器でBell keysを選び、Q=C4になっていることを確認します。Q、E、Tの順にキーを押して離します。波形上の再生カーソルと、鍵盤上のC4、E4、G4を確認します。
3. **演奏チャンネルを追加する** — 演奏でチャンネル一覧の+ チャンネルを押します。新しいチャンネルを選び、楽器欄にBell keysが表示されることを確認します。両チャンネルは同じ音色を使い、新しいチャンネルにはまだ音符がありません。
4. **最初の音から録音する** — 新しいチャンネルを選択し、開始拍を0にして録音時クオンタイズをオンにします。● 録音を押すと、最初の音を待つ状態になります。Q、E、Tを1拍ずつ間隔を空けて弾き、■ 停止を押します。ブロックが3つ残ります。
5. **ブロックを移動して長さを変える** — 編集の横表示でG4ブロックの中央を右へ半拍ドラッグし、開始拍を2.5に合わせます。右端をドラッグし、音の長さを1拍に伸ばします。Ctrl+Zで長さの編集を取り消し、Ctrl+Yでやり直してみましょう。
6. **演奏を保存する** — ファイル → 名前を付けて保存…を選び、my-first-take.ammと入力して保存します。この練習曲には楽器が内蔵されています。編集履歴を保存するまで曲を開いたままにします。
7. **編集履歴を残す** — 同じ曲を開いたまま、ファイル → 編集履歴を保存…を選択します。先ほど保存した曲と同じフォルダーにmy-first-take.amrという名前で履歴を保存します。AMMには曲が、AMRには編集時点を行き来できる履歴が保存されます。
8. **最初の4拍をWAVに書き出す** — ファイル → 音声を書き出す…を選択します。WAV、ステレオ、選択範囲を選び、開始に0、終了に4を入力します。全体ミックスを選び、書き出し…を押してmy-first-take.wavを保存します。

### 4 小節から始める作曲とアレンジ

`ファイル → 新しい曲` · Studio Kit / Studio Piano

1. 再生が停止した状態で F8 を押し、`作曲ツール`を開きます。Studio Kit で 1 小節を 16 マスに分け、1・5・9・13 番に C2、5・13 番に D2 を置きます。この小節をさらに 3 回コピーします。
2. Studio Piano で C · G · Am · F を 4 拍ずつ入力し、アルペジオに展開してみましょう。メロディーに合うコードの候補も表示できます。
3. アレンジでリンクしたフレーズは連動して変わります。最後のフレーズだけを変えるには、Ctrl を押しながらドラッグして独立したコピーを作ります。
4. 重なるオーディオクリップをクロスフェードでつなぎます。1 台の機器から複数の入力を別々に録音し、入力ごとに好みのテイクを選べます。
5. アナログ、FM、ウェーブテーブルの各方式で音を作りましょう。音色や音量の変化を 10 種類のカーブから選べます。
6. マスターで統合ラウドネスとトゥルーピークを分析し、原曲と比べます。

[作曲ツール](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#studio-1) · [アレンジ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#studio-2) · [シンセサイザー](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#studio-3)

### 楽器 · ミキサー

楽器を読み込む…でAMI、SF2、SF3のいずれかを開き、使いたいプリセットにチェックを入れて選択楽器 · 追加を押します。ここでトラッカーファイルから楽器を取り出すこともできます。自作の音色は音色集を書き出す…で選び、AMI楽器バンクとして保存します。

ベースのコンプレッサーをオンにし、サイドチェーンの入力を自身の信号からキックのチャンネルに切り替えます。キックが鳴るときだけベースの音量が少し下がるように、しきい値を下げます。次の拍まで音量が下がったままなら、リリース時間を短くしてみましょう。

### [拍子と数え始め](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-1)

メトロノームの最初の印が強拍です。停止中もクリック音は鳴り続け、録音待機中に最初の音を弾くと、その瞬間から拍を数え直します。

「演奏」で 4/4 を選び、メトロノームをオンにします。クリック音を4回数えたら 6/8 に変えてみましょう。 6/8 では付点4分音符2つで1小節です。最初の印に戻ると同時に高いクリック音が鳴るか確認しましょう。

### [シーンとクリップ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-2)

「ライブ」の表では各行がシーン、各列がチャンネルです。各マスは原曲の一部を参照します。空のマスに切り替わると、そのチャンネルは停止します。

数小節ある曲の再生を止め、「ライブ」で「シーン構成を提案」を押します。内容を確認し、「提案を適用」を押します。空のマスは「自動入力」で開始拍と長さを決めて埋めましょう。 最初の行を起動し、2行目を「次の小節」に予約します。小節の切れ目で再生表示が移ります。マスを1つ押すと、そのチャンネルだけが切り替わります。

### [演奏をアレンジに追加](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-3)

「演奏を録音」は実際に行われた切り替えを記録します。「アレンジに追加」で曲の末尾にノートと音量・パンの制御が加わります。残響や音の重なり方は変わることがあります。

「演奏を録音」をオンにし、2つのシーンを順に演奏します。フェーダーを下げてから上げ、「すべて停止」を押して「アレンジに追加」を選びます。 追加した小節を聴き、「元に戻す」を1回押してから「やり直す」を押しましょう。アレンジに追加しなかった演奏は曲を閉じると消えます。

### [ゲーム音楽の切り替え](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-5)

緊張度に応じて各チャンネルの音が鳴ったり止まったりします。次のシーンとリピート回数を指定して条件をオンにすると、切り替え時の緊張度で進む先が変わります。

「ゲーム状態」をオンにしてドラムのしきい値を 0.7 に設定し、緊張度を 0.6 から 0.7 に上げます。切り替えの長さを2拍にし、10種類のカーブから Linear と Ease を選んで比べましょう。 「等電力」で切り替えの中間の音量を聴き、ピークを確認します。✦ で背景の音楽に短いフレーズを1回重ねましょう。通常のプレーヤーでは基本のアレンジが流れます。

[エンジンでのリアルタイム制御](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [ボーカルのピッチ編集](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-6)

「ボーカル」に独唱を取り込み、「自動解析」を押すと、実際のピッチが線で、目標の音がブロックで表示されます。50 ms 未満の音や判定が不確かな音はスキップされます。

調を自動で選んでから「自動補正」を押します。ブロックを上下にドラッグし、補正の強さと到達時間を調節します。ビブラートを 100% にすると元の揺れが残ります。 原音と補正後の音を聴き比べ、新しいチャンネルに追加します。「ノートに変換」を押すと、選んだ楽器が現在の拍から目標の音を演奏します。

### [パートの分離](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-7)

HPSS は打撃音と持続音を分けます。ボーカルだけを取り出す機能ではありません。ACE-Step Base は端末にインストールしたモデルで選んだパートを推定します。

10分以内の曲を取り込み、HPSS の結果を別々に聴きます。モデルがあればドラムだけを選んで分離し、同じ箇所を聴き比べましょう。 音が弱い場合は警告を確認します。原音が混じったり音が抜けたりすることがあるので、必要なパートだけを新しいチャンネルに追加しましょう。 初期設定では原音のタイミングと定位を保ちます。AI の出力が弱すぎるときは、ドラムとベースに信号解析だけで得た HPSS 候補を別に表示します。モデルの出力だけを聴くには「ACE-Step」を選びます。

### [ライブラリと共有](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-8)

「マイファイル」にフォルダーを登録すると、直下の AMI、AMM、AML を検索できます。公式ダウンロードでは参照先のファイルも取得し、サイズと SHA-256 を確認します。

GitHub の一覧で Disco Shark の出典と利用条件を確認してダウンロードします。ArcadeBand も一緒にダウンロードされます。「名前を付けて保存」で別名にしてから編集しましょう。 共有するファイルと参照先のファイルは同じフォルダーに置きます。楽器や歌詞も含めて配布する権利を確認し、出典と利用条件を記入します。「共有フォルダーを作成…」は端末内にコピーを作るだけで、アップロードはしません。

<a name="ai"></a>

### AI で曲やフレーズを作る

パソコンで`AI → インストールと接続…`を開きます。アプリに含まれるのは連携機能のみです。モデルや外部ツールがなくても録音、編集、再生はできます。

[ACE Music](https://acemusic.ai) V1 Flash — 新しいインストゥルメンタル曲の作成やパートの編集には [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) をインストールします。[Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) の第 5 条と付録 A を確認し、利用条件とダウンロードに同意してから、`この端末に Flash をインストール`、`起動または接続`の順に押してください。

**Lego** — メロディーを追加したり区間を差し替えたりするには、[ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) と[ベースモデル](https://huggingface.co/ACE-Music/acestep-v15-base)の利用条件を確認してください。計算に使うデバイスとインストール先を選び、利用条件に同意してからインストールします。既存の環境はフォルダーを指定して接続できます。

モデルは公式配布元から端末に直接ダウンロードされます。Amigo の MIT ライセンスは外部ツールやモデルには適用されません。 [AI · MCP](../../docs/ai-integration.md)

### 保存して共有する

再生を止め、`ファイル → 音声を書き出す…`で`曲全体`と`全体ミックス`を選びます。MP3、WAV、FLAC、Ogg のいずれかで保存すれば、Amigo がなくても聴けます。

楽譜で楽器チャンネルを選び、A4のページをプレビューします。幅に合わせるを選んでPDF 保存…を押すと、選択したパートの全ページがベクター形式のPDFで保存されます。楽譜の表示には4/4拍子と16分音符（1/16）のグリッドを使います。

[鍵盤](../../docs/playing.md#pc-키보드-연주) · [ノート編集](../../docs/playing.md#타임라인-탐색) · [歌詞](../../docs/playing.md#곡-정보와-가사) · [ミキサー](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

ピアノ、ドラム、ベースギター、フルートに触れると、その場所が光り、上に音名が表示されます。新しい楽器を作るときは、自分の写真にタッチ領域を描きます。演奏中は隅の鉛筆アイコンを長押しすると編集できます。

![ドラムをタップしたときの C2 の表示](../../docs/screenshots/instrument-drums.png)

### スマートフォンでドラムを録音する

1. パソコンとスマートフォンを同じネットワークに接続します。パソコンのMusicianで`入力機器 → 接続を許可`を有効にし、スマートフォンで`Musician に接続`をタップしてパソコンを選びます。接続後はパソコンから音が出ます。
2. 両方の端末に表示された確認番号が一致した場合に限り、パソコンで`接続を許可`を押してください。
3. `入力機器 → ゾーン · 編集…`でスマートフォンを選びます。`対象`を Studio Kit のチャンネルに設定し、`適用`を押します。
4. スマートフォンでドラムセットを開き、Musician の`演奏`モードで「録音」を押します。最初の一打から記録されます。

パソコンでは既定のブラウザーで開きます。自作の楽器はそのブラウザーに保存されます。

### [スマホで合奏](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#learn-4)

PCで接続を承認しても、初期設定ではパッド操作は無効です。「自動 · 選択」では最初に割り当てられたチャンネルを使います。すべての権限があるとシーンの切り替えや「すべて停止」も使えます。

Amigo Instrument を接続して、1チャンネルだけ操作を許可します。スマホで「ライブパッド」を開き、マスをタップしてフェーダーを動かしましょう。 PCでそのチャンネルだけが変わるか確認します。再接続したら配置も確認し、新しい端末には改めて権限を設定してください。

[楽器](../../docs/playing.md#터치-악기) · [入力機器](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

[Parallax Postcard](../../samples/modules/parallax-postcard.amm) をダウンロードし、フォルダーボタンで開きます。音符が中央の線を通ると光ります。AMM のほか、MIDI、MOD、XM、S3M、IT も再生できます。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="演奏動画を見る · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[演奏動画を見る · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Amigo Playerで再生リストを開いて曲を追加します。行をドラッグして順番を決め、AMLとして保存します。相対パスを使うリストは、フォルダー構成を保ったままAMMファイルとリンク先のAMI楽器バンクも一緒に渡してください。自動再生で曲が飛ばされた場合は、警告アイコンにマウスポインターを合わせると理由がわかります。

再生リストの + で曲を追加し、リピートやシャッフルをオンにします。リストはメニューから保存できます。AML を開くと現在のリストが置き換わり、先頭の曲から再生されます。

パソコンでは右クリックし、Android では「開く」ボタンを長押しします。 → `リストを保存…`

Android では画面をロックしても再生が続きます。ロック画面で再生を操作できます。終了するには、最近使ったアプリの一覧で Player を閉じます。

## サンプル曲を聴く

楽器はすべてAMMに内蔵されています。ファイルを1つダウンロードするだけで、Playerで聴いたりMusicianで編集したりできます。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — バンジョーとスチールドラムが掛け合うクリスマスソング。英語と韓国語の歌詞が同時に表示されます。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — ベースとシンセが奏でるシティポップで、夜の海沿いをドライブ。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — ピアノのワルツに乗ってクラリネットが歌います。歌詞の色が音節ごとに変わります。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 『くるみ割り人形』のチェレスタと弦のピチカートを、演奏に合わせて表示される解説とともにお楽しみください。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — ハープの伴奏に乗ってオーボエが主題を奏でます。第2幕の情景を25トラックで聴き比べられます。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — シンコペーションを刻むベースにシンセが応えます。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — ステレオのパッドに裏拍のオルガンが重なります。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 70種類の楽器を順に聴きながら、歌詞欄で名前を確認できます。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58でリードの音が滑らかに上がります。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31でキックが止まり、ベースと合唱が残ります。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — 冒頭の8小節はギターとベルが交互に鳴ります。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — このプレイリストとすぐ上の3曲を同じフォルダーに保存してください。

[各曲の出典と利用条件](../../MUSIC.md)

## どのファイルを残せばいい？

| ファイル | 用途       | 一緒に保管するもの                                               |
|----------|------------|------------------------------------------------------------------|
| AMM      | 編集中の曲 | 外部楽器をリンクした場合は、対応する AMI が必要です。            |
| AMI      | 楽器バンク | 曲と楽器バンクの相対パスを維持してください。                     |
| AML      | 再生リスト | リストには曲のパスだけが保存されるため、音楽ファイルも必要です。 |
| AMR      | 編集履歴   | 同名の AMM と同じフォルダーに置くと履歴が復元されます。          |

> 編集履歴が不要なら、AMR だけを削除できます。AMM に保存した曲は引き続き再生、編集できます。

外部楽器も含めて 1 つのファイルで送るには、`ファイル → 音源を埋め込んで保存…`を選びます。

## 困ったときは

- 音が出ないときは、文字入力欄の外をクリックしてもう一度演奏してみてください。 オーディオ → 出力機器でデバイスの既定値を適用してみてください。上部のマスター音量、00 曲のコマンドの全消音、チャンネルのミュート·ソロ、OSの出力デバイスを順に確認します。
- ファイルマネージャーでAMMを開くか、共有先にAmigo Playerを選びます。一覧にアプリがなければ、Player のフォルダーボタンから開いてください。AMLの再生リストに警告が出たら、長押しして音楽フォルダーを接続…から曲のフォルダーへのアクセスを許可します。画面を閉じても再生は続きます。通知のメディアカードから一時停止や終了ができます。表示されるボタンは機器によって異なります。
- 編集を間違えたら、Ctrl+Z で元に戻すか、`編集 → 編集履歴`で戻りたい時点を選びます。
- GitHub で曲や動画のファイル情報しか表示されない場合は、ダウンロードボタンを押してください。

## ブラウザーで学ぶ

- [使い方ガイド](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ja) — 演奏動画を見ながら編集画面を確認しましょう。
- [チュートリアル](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ja) — 鍵盤の入力から曲の保存まで、8 ステップのアニメーションに沿って操作しましょう。
- [楽器を探す](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 好みの音色を探して AMI 楽器バンクをダウンロードします。

オフラインで見るには、[リポジトリ全体の ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)を展開し、`docs/guide` 内の `index.html`、`tutorial.html`、`instruments.html` をブラウザーで開きます。動画や練習曲を再生できるよう、フォルダー構成はそのままにしてください。

[プライバシーポリシー](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [開発とビルド](../../README.dev.md)
