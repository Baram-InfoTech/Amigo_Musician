# Amigo 套件 · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [所有语言](../../docs/readme/README.md) · **简体中文**

用手机打鼓，再用电脑键盘弹一段旋律。即使没有乐器，也能创作出自己的第一首曲子。

请用 0.2.0 或更高版本打开共享采样的 AMI 和 AMM 文件。部分截图来自 0.1.4 版。

[下载安装包](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [录下第一次演奏](#first-take) · [演奏与编辑](../../docs/playing.md) · [各平台截图](../../docs/screenshots/README.md)

[使用手册](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans) · [教程](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hans) · [查找乐器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [隐私政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[代码许可证](../../LICENSE) · [音乐与乐器使用条款](../../MUSIC.md) · [字体声明](../../assets/Korean-font-LICENSE.txt)

## 该打开哪个应用？

- [Amigo Musician](#musician) — 制作乐器，为旋律配上伴奏。
- [Amigo Instrument](#instrument) — 用手机弹钢琴或打鼓。
- [Amigo Player](#player) — 聆听乐曲，创建播放列表。

## 安装

电脑端的安装包包含全部三个应用。在 Android 上，Instrument 和 Player 分别显示为两个应用。

- **Windows 10/11** — 安装 64 位 MSI 包，从开始菜单启动应用。如果使用便携版 ZIP，请先解压全部文件再运行。
- **Linux** — 在 Ubuntu 上，请使用 PPA 或 DEB 包。用软件管理器打开 Flatpak 安装包。
- **Android 8+** — 打开「下载」文件夹里的 APK 即可安装。

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — 通过官方 PPA 可以一次安装三个应用。这里也提供 Alpha 版。

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

如果找不到 `add-apt-repository` 命令，请先依次运行 `sudo apt update` 和 `sudo apt install software-properties-common`。

从应用菜单启动应用。以后可通过 Ubuntu 的软件更新器获取更新，用 `apt policy amigo-suite` 查看已安装版本和候选版本。

### 在 Linux 上单独使用一个应用 · AppImage x86_64

保存所需应用的 AppImage，赋予执行权限后双击运行。要将它添加到应用菜单和文件管理器的「打开方式」列表，请在下载文件夹中运行以下命令，记得替换成实际文件名。

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

再次运行同一命令即可取消注册。如果没有弹出对话框，请用 `--integrate` 注册，用 `--unintegrate` 取消注册。移动或替换文件后，请重新注册。 [无需 FUSE 即可运行](../../README.dev.md#linux-appimage)

## 更改显示语言

首次启动时，应用会使用系统语言。每个应用都可以单独设置，所做更改立即生效，下次启动时依然保留。选择第一项即可恢复自动选择。

- **Amigo Musician** — `设置 → 语言 / Language`
- **Amigo Player** — 在电脑上点击鼠标右键，在 Android 上长按「打开」按钮。 → `语言 / Language`
- **Amigo Instrument** — 在乐器库顶部选择语言。

曲名、歌词和你给乐器起的名字保持不变。部分消息会以英语或韩语显示。昆雅语翻译尚处于实验阶段。

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

录下拍手声，试着用琴键弹奏。把钢琴和鼓录到不同的通道，就可以单独重录鼓声或调整鼓的音量，钢琴部分不受影响。

[ACE Music](https://acemusic.ai) · [用 AI 创作乐曲和乐句](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="观看演奏视频 · Jingle Bells (1:03)">
  </picture>
</a>

[观看演奏视频 · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### 录下第一次演奏

[First Light · AMM](../../examples/first-light.amm) · [教程](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hans)

1. **打开练习曲** — 下载上面内置乐器的 First Light。在文件 → 打开歌曲…中选择 first-light.amm，即可载入 Melody 通道和 Bell keys 乐器。
2. **试听三个音符** — 在乐器模式下选择 Bell keys，确认设置为 Q=C4。依次按下并松开 Q、E 和 T。观察波形上的播放光标，确认琴键上的 C4、E4 和 G4。
3. **添加演奏通道** — 在演奏模式下，点击通道列表中的+ 通道。选择新通道，确认乐器栏显示 Bell keys。两个通道使用相同的音色，新通道中还没有音符。
4. **从第一个音开始录音** — 选择新通道，把起始拍设为 0，开启录音量化。点击● 录音后，应用会等待第一个音。每拍弹一个音，依次弹奏 Q、E 和 T，然后点击■ 停止。此时会留下三个音符块。
5. **移动音符块并调整长度** — 在编辑的横向视图中，将G4音符块的主体向右拖半拍，使起始拍变为2.5。拖移其右边缘以将音符延长到一个节拍。按 Ctrl+Z 然后 Ctrl+Y 撤销和重做长度变化。
6. **保存您的演奏** — 选择 文件 → 另存为…，输入 my-first-take.amm 并保存。这首练习曲的文件中已经包含所用乐器。保持歌曲打开，直到您保存编辑历史记录。
7. **保留您的编辑历史** — 保持当前项目打开，选择文件 → 保存编辑历史…。把编辑历史保存为 my-first-take.amr，放在刚才创建的乐曲所在的文件夹中。AMM 保存乐曲，AMR 保存编辑历史，方便你切换到不同的编辑时间点。
8. **将前四拍导出为 WAV** — 选择 文件 → 导出音频…。选择 WAV、立体声和 选区，然后输入 0 作为开始，输入 4 作为结束。选择 完整混音 并点击 导出… 保存 my-first-take.wav。

### 从四小节开始作曲和编曲

`文件 → 新建歌曲` · Studio Kit / Studio Piano

1. 在停止播放的状态下按 F8，打开`作曲工具`。在 Studio Kit 中把一小节分成 16 格，在第 1、5、9、13 格放置 C2，在第 5、13 格放置 D2。再把这一小节复制三次。
2. 在 Studio Piano 中依次输入 C · G · Am · F，每个和弦持续四拍，再试着把它们展开成琶音。你还可以获取与旋律相配的和弦建议。
3. 编曲中相互链接的乐句会一起变化。如果只想修改最后一个乐句，请按住 Ctrl 拖动，创建独立副本。
4. 用交叉淡化衔接重叠的音频片段。你可以分别录制同一设备的多路输入，再为每一路挑选满意的录音版本。
5. 用模拟合成、FM 合成或波表合成制作声音。从十种曲线中选择一种，控制音色或音量的变化。
6. 在主输出上分析综合响度和真峰值，再与原曲比较。

[作曲工具](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#studio-1) · [编曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#studio-2) · [合成器](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#studio-3)

### 乐器 · 混音器

通过导入乐器…打开 AMI、SF2 或 SF3，勾选所需的预设，然后点击所选乐器 · 添加。这里也可以从 Tracker 文件中提取乐器。在导出音色库…中选择自己制作的音色，保存为 AMI 乐器库文件。

开启贝斯的压缩器，把侧链输入从自身信号切换到底鼓通道。降低阈值，让贝斯只在底鼓响起时稍微减小音量。如果到了下一拍贝斯音量仍然偏低，试着缩短释放时间。

### [拍号与起拍点](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-1)

节拍器的第一个标记表示强拍。停止播放后节拍器仍会响。在等待录音时弹出第一个音，节拍器就从那一刻重新计拍。

在“演奏”中选择 4/4，打开节拍器。数完四声后，试着切换到 6/8。 在 6/8 拍中，两个附点四分音符占一小节。确认指示回到第一个标记时，节拍器是否同时发出较高的声音。

### [场景与片段](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-2)

“现场”表格中每一行代表一个场景，每一列代表一个通道。单元格引用原曲中的一段。切换场景时，空单元格对应的通道会停止播放。

停止播放一首有多个小节的曲子，在“现场”中点击“推荐场景布局”，查看结果后点击“应用推荐布局”。用“自动填写”设定起始拍和长度，填入空单元格。 启动第一行，安排第二行在“下一小节”启动。进入下一小节时，播放标记会随之移动。单击一个单元格只会切换对应的通道。

### [将演出添加到编曲](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-3)

“录制演出”会记录实际发生的切换。点击“添加到编曲”后，曲末会追加音符和音量、声像控制数据。混响和声音叠加的效果可能会有变化。

打开“录制演出”，依次演奏两个场景。把推子拉低再推高，点击“全部停止”，然后点击“添加到编曲”。 听一听新增的小节，点击一次“撤销”，再点击“重做”。关闭歌曲后，未添加到编曲的演出就会消失。

### [游戏音乐切换](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-5)

各通道随紧张度的变化加入或退出。设定下一场景和循环次数后开启条件，系统就会在切换点根据紧张度选择后续路径。

打开“游戏状态”，将鼓的阈值设为 0.7。将紧张度从 0.6 提高到 0.7。将过渡时长设为 2 拍，从十种曲线中选出 Linear 和 Ease 进行比较。 听一听“等功率”过渡到一半时的音量，并检查峰值。点击 ✦，在背景音乐上叠加播放一次短乐句。普通播放器会播放默认编曲。

[在引擎中实时控制](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [编辑人声音高](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-6)

在“人声”中导入独唱录音，点击“自动分析”即可看到实际音高曲线和目标音块。时长不足 50 ms 或音高不确定的音会被跳过。

自动选择调性后，点击“自动校正”。上下拖动音块，调整校正强度和过渡时间。将颤音设为 100% 可保留原来的音高波动。 对比原音和校正后的声音，将结果添加到新通道。点击“转换为音符”后，所选乐器会从当前拍开始演奏目标音。

### [分离声部](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-7)

HPSS 将打击声与持续音分开，无法单独提取人声。ACE-Step Base 使用本机已安装的模型估算所选声部。

导入一首不超过 10 分钟的曲子，分别试听 HPSS 分离出的声部。如果已安装模型，只选鼓进行分离，对比同一段的效果。 分离出的声音较弱时，请查看警告。结果中可能混有原音，也可能缺少部分声音，请只将需要的声部添加到新通道。 默认模式保留原声的时序和立体声位置。若 AI 输出太弱，鼓和贝斯会单独显示仅用信号分析得到的 HPSS 候选。只听模型输出时，单选 ACE-Step。

### [资源库与共享](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-8)

在“我的文件”中登记文件夹后，即可搜索直接存放在该文件夹中的 AMI、AMM、AML 文件。下载官方资源时，还会一并下载关联文件，并核对文件大小和 SHA-256。

在 GitHub 列表中查看 Disco Shark 的来源和使用条款，再下载。ArcadeBand 也会一并下载。用“另存为”换个文件名后再编辑。 请将要共享的文件与关联文件放在同一文件夹内。确认你有权分发所有内容，包括乐器和歌词，并注明来源和使用条款。“创建共享文件夹…”只会在本机创建副本，不会上传。

<a name="ai"></a>

### 用 AI 创作乐曲和乐句

在电脑上打开`AI → 安装与连接…`。应用仅内置了对接功能。即使没有模型和外部工具，也能录音、编辑和播放。

[ACE Music](https://acemusic.ai) V1 Flash — 要创作新的器乐曲或编辑声部，请安装 [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)。阅读 [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) 第 5 条和附录 A，同意条款并确认下载后，依次点击`在本机安装 Flash`和`启动或连接`。

**Lego** — 要添加旋律或替换某个段落，请查看 [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) 和[基础模型](https://huggingface.co/ACE-Music/acestep-v15-base)的使用条款。选择计算设备和安装位置，同意条款后安装。也可以选择已有环境所在的文件夹进行连接。

模型从官方发布渠道直接下载到你的设备。Amigo 的 MIT 许可证不适用于外部工具和模型。 [AI · MCP](../../docs/ai-integration.md)

### 保存与分享

停止播放，在`文件 → 导出音频…`中选择`整首歌曲`和`完整混音`。保存为 MP3、WAV、FLAC 或 Ogg 后，没有 Amigo 也能收听。

在乐谱模式下选择乐器通道，预览 A4 页面。选择适合宽度并点击PDF 保存…，即可将所选声部的所有页面保存为矢量 PDF。乐谱使用 4/4 拍号和十六分音符（1/16）网格。

[琴键](../../docs/playing.md#pc-키보드-연주) · [编辑音符](../../docs/playing.md#타임라인-탐색) · [歌词](../../docs/playing.md#곡-정보와-가사) · [混音器](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

轻触钢琴、鼓、贝斯或长笛，触碰处会亮起，上方会显示音名。创建乐器时，可以在自己的照片上画出触控区域。演奏时，长按角落的铅笔图标即可编辑。

![轻触鼓时显示 C2](../../docs/screenshots/instrument-drums.png)

### 用手机录鼓

1. 将电脑和手机连接到同一网络。在电脑的 Musician 中启用`输入设备 → 允许连接`，然后在手机上轻点`连接 Musician`并选择电脑。连接后，声音从电脑播放。
2. 仅当两台设备上的确认码一致时，才在电脑上点击`允许连接`。
3. 在`输入设备 → 区域 · 编辑…`中选择手机。把`目标`设为 Studio Kit 通道，然后点击`应用`。
4. 在手机上打开架子鼓，在 Musician 的`演奏`模式下点击「录音」。从第一次敲击开始记录。

在电脑上，Instrument 会在默认浏览器中打开。自制乐器也会保存在该浏览器中。

### [用手机合奏](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#learn-4)

即使在 PC 上批准了连接，打击垫控制权限默认仍为关闭状态。“自动 · 选择”会选中分配的第一个通道。拥有全部权限时，还能切换场景和使用“全部停止”。

连接 Amigo Instrument，只允许控制一个通道。在手机上打开“现场打击垫”，点按一个单元格，再移动推子。 在 PC 上确认是否只有对应的通道发生变化。重新连接后也要检查布局，新设备需要重新分配权限。

[乐器](../../docs/playing.md#터치-악기) · [输入设备](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

下载 [Parallax Postcard](../../samples/modules/parallax-postcard.amm)，用文件夹按钮打开。音符经过中线时会亮起。除了 AMM，还能播放 MIDI、MOD、XM、S3M 和 IT 文件。

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="观看演奏视频 · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[观看演奏视频 · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

在 Amigo Player 中打开播放列表，添加乐曲。拖动各行调整顺序，再保存为 AML。如果列表使用相对路径，请保留文件夹结构，把列表和 AMM 文件、关联的 AMI 乐器库文件一起发送。如果自动播放跳过了某首乐曲，把鼠标悬停在警告图标上即可查看原因。

在播放列表中点击 + 添加乐曲，开启循环播放或随机播放。你可以从菜单保存列表。打开 AML 会替换当前列表，并从第一首开始播放。

在电脑上点击鼠标右键，在 Android 上长按「打开」按钮。 → `保存列表…`

在 Android 上，锁屏后音乐会继续播放。你可以在锁屏界面控制播放。要退出，请在最近使用的应用中关闭 Player。

## 试听示例曲目

每个 AMM 文件都内置了乐器。只需下载一个文件，即可用 Player 播放或用 Musician 编辑。

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — 班卓琴与钢鼓交替演奏这首圣诞歌曲，英文和韩文歌词同步显示。
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — 跟随贝斯与合成器的城市流行乐节奏，沿着夜色中的海岸兜风。
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — 单簧管在钢琴圆舞曲的伴奏下奏出歌声般的旋律，歌词逐音节变色。
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — 跟随乐曲解说，聆听《胡桃夹子》中钢片琴与弦乐拨奏的呼应。
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — 双簧管在竖琴伴奏下奏出主题。可分轨聆听第二幕场景的 25 条音轨。
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — 合成器回应着贝斯的切分节奏。
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — 管风琴在反拍上奏响，与立体声铺底音色交织。
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — 依次试听70种乐器，歌词区会显示乐器名称。
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58时，主奏的音高向上滑动。
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31时，底鼓停下，只剩贝斯与合唱。
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — 开头8小节由吉他和铃声交替演奏。
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — 将此播放列表和上方紧邻的3首曲子保存在同一文件夹中。

[曲目来源与使用条款](../../MUSIC.md)

## 哪些文件需要保留？

| 文件 | 用途         | 保存时的注意事项                                  |
|------|--------------|---------------------------------------------------|
| AMM  | 可编辑的乐曲 | 如果链接了外部乐器，请保留对应的 AMI。            |
| AMI  | 乐器库文件   | 保持乐曲和乐器库文件之间的相对路径不变。          |
| AML  | 播放列表     | 列表只保存乐曲路径，因此还需要保留音乐文件。      |
| AMR  | 编辑历史     | 将它和同名 AMM 放在同一文件夹中即可恢复编辑历史。 |

> 如果不需要编辑历史，可以只删除 AMR。保存在 AMM 中的乐曲仍然可以播放和编辑。

要把外部乐器和乐曲打包成一个文件发送，请选择`文件 → 保存内嵌音源副本…`。

## 常见问题

- 听不到声音时，点击文本输入框以外的区域，再试着演奏。 尝试在 音频 → 输出设备 中应用 设备默认值。按顺序检查顶部的 主音量、00 乐曲命令 中的 全部静音、通道的 静音·独奏 按钮和操作系统的音频输出设备。
- 在文件管理器中，打开 AMM 文件或选择 Amigo Player 作为共享目标。如果列表中缺少该应用程序，请使用播放器的文件夹按钮。如果 AML 播放列表显示警告，请按住它，并通过 关联音乐文件夹… 授予对歌曲文件夹的访问权限。关闭屏幕时，播放将继续进行。您可以使用通知中的媒体卡暂停或退出。可用按钮可能因设备而异。
- 如果编辑有误，请按 Ctrl+Z 撤销，或在`编辑 → 编辑历史`中选择要恢复到的时间点。
- 如果 GitHub 只显示乐曲或视频的文件信息，请点击下载按钮。

## 在浏览器中学习

- [使用手册](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=zh-Hans) — 结合演奏视频了解编辑界面。
- [教程](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=zh-Hans) — 跟着 8 步动画练习，从按下琴键到保存乐曲。
- [查找乐器](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — 找到喜欢的音色，下载 AMI 乐器库文件。

要离线查看，请解压[完整代码仓库 ZIP 压缩包](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip)，用浏览器打开 `docs/guide` 下的 `index.html`、`tutorial.html` 和 `instruments.html`。请保留原有文件夹结构，以便播放视频和练习曲。

[隐私政策](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [开发与构建](../../README.dev.md)
