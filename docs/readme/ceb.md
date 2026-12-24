# Mga app sa Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Tanang pinulongan](../../docs/readme/README.md) · **Cebuano**

Pagdrums sa imong telepono ug dugangi og melodiya gamit ang keyboard sa kompyuter. Makahimo ka sa imong unang kanta bisan wala kay instrumento.

Ablihi ang mga file nga AMI ug AMM nga naggamit sa samang mga sample sa tingog sa bersiyon 0.2.0 o mas bag-o pa. Ang pipila ka screenshot gikuha sa bersiyon 0.1.4.

[I-download ang mga installer](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Irekord ang imong unang pagtugtog](#first-take) · [Pagtugtog ug pag-edit](../../docs/playing.md) · [Mga screenshot matag plataporma](../../docs/screenshots/README.md)

[Giya sa paggamit](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ceb) · [Pangita og instrumento](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Patakaran sa pagkapribado](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Lisensiya sa code](../../LICENSE) · [Mga kondisyon sa paggamit sa musika ug mga instrumento](../../MUSIC.md) · [Mga pahibalo bahin sa font](../../assets/Korean-font-LICENSE.txt)

## Unsang app ang akong ablihan?

- [Amigo Musician](#musician) — Paghimo og mga instrumento ug dugangi og duyog ang melodiya.
- [Amigo Instrument](#instrument) — Pagtugtog og piyano o drums sa imong telepono.
- [Amigo Player](#player) — Paminaw og mga kanta ug paghimo og mga playlist.

## Pag-instalar

Apil ang tulo ka app sa pakete para sa kompyuter. Sa Android, managlahing app ang Instrument ug Player.

- **Windows 10/11** — I-install ang 64-bit nga MSI ug ablihi ang app gikan sa Start menu. Kon portable nga ZIP ang imong gigamit, kuhaa una ang tanang file gikan sa ZIP sa dili pa paandaron ang app.
- **Linux** — Sa Ubuntu, gamita ang PPA o DEB. Ablihi ang pakete sa Flatpak sa imong software manager.
- **Android 8+** — Ablihi ang APK sa folder nga Downloads aron ma-install kini.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Mahimo nimong i-install ang tulo ka app sa usa ka higayon gikan sa opisyal nga PPA. Anaa usab didto ang mga bersiyong alpha.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Kon walay sugo nga `add-apt-repository`, padagana una ang `sudo apt update` ug dayon ang `sudo apt install software-properties-common`.

Ablihi ang app gikan sa menu sa mga app. Sunod, gamita ang Software Updater sa Ubuntu alang sa mga update. Susihon sa `apt policy amigo-suite` ang bersiyong naka-install ug ang kandidato nga bersiyon.

### Paggamit og usa lang ka app sa Linux · AppImage x86_64

Tipigi ang AppImage sa app nga imong gusto. Hatagi kini og pagtugot nga modagan, dayon i-double-click. Aron madugang kini sa menu sa mga app ug sa listahang Open With sa file manager, ipahaom ang ngalan sa file ug padagana kining mga sugo sa folder nga Downloads.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Mahimo nimong tangtangon ang rehistro gamit ang mao rang sugo. Kon walay dialog nga mogawas, gamita ang `--integrate` aron magparehistro ug ang `--unintegrate` aron tangtangon ang rehistro. Iparehistro pag-usab ang file kon imong ibalhin o ilisan. [Pagpadagan nga walay FUSE](../../README.dev.md#linux-appimage)

## Pag-usab sa pinulongan sa interface

Sa sinugdan, ang pinulongan sa sistema ang gamiton sa matag app. Ang kausaban sa pinulongan sa usa ka app moepekto dayon ug magpabilin sa sunod nimong pag-abli. Pilia ang unang kapilian aron mobalik sa awtomatikong pagpili.

- **Amigo Musician** — `Mga setting → Pinulongan / Language`
- **Amigo Player** — Sa kompyuter, pag-right-click. Sa Android, pindota ug kupti ang buton sa pag-abli. → `Pinulongan / Language`
- **Amigo Instrument** — Pilia ang pinulongan sa ibabaw sa koleksiyon sa mga instrumento.

Dili mausab ang mga titulo ug liriko sa kanta, ingon man ang mga ngalan nga imong gihatag sa mga instrumento. Ang ubang mensahe makita sa Iningles o Kinoreano. Gisulayan pa ang hubad sa Quenya.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Irekord ang tingog sa pagpakpak ug patunoga kini gamit ang mga tekla. Irekord ang piyano ug drums sa managlahing channel aron matugtog nimog usab ang drums lang o mausab ang kakusog niini nga dili maapektuhan ang piyano.

[ACE Music](https://acemusic.ai) · [Paghimo og kanta ug mga hugpong sa nota gamit ang AI](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Tan-awa ang video sa pagtugtog · Jingle Bells (1:03)">
  </picture>
</a>

[Tan-awa ang video sa pagtugtog · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Irekord ang imong unang pagtugtog

[First Light · AMM](../../examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ceb)

1. **Ablihi ang kantang pangpraktis** — I-download ang bersiyon sa First Light sa ibabaw nga apil na ang instrumento. Pilia ang first-light.amm sa Payl → Ablihi ang awit… aron ma-load ang channel nga Melody ug ang instrumento nga Bell keys.
2. **Paminawa ang tulo ka nota** — Sa Instrumento, pilia ang Bell keys ug siguroha nga Q=C4. Pindota ug buhii ang Q, E ug T sa tinagsa ug nianang han-aya. Bantayi ang playback cursor sa waveform ug susiha ang C4, E4 ug G4 sa mga tekla sa piyano.
3. **Idugang ang channel sa pagrekord** — Sa Tukar, i-click ang + Kanal sa listahan sa mga channel. Pilia ang bag-ong channel ug siguroha nga Bell keys ang makita sa kahon sa instrumento. Pareho og tingog ang duha ka channel ug wala pay mga nota ang bag-ong channel.
4. **Irekord gikan sa unang nota** — Pilia ang bag-ong channel, itakda ang unang kumpas sa 0 ug i-on ang Ipahaom sa kumpas. Pindota ang ● Rekord aron maghulat sa unang nota. Tugtoga ang Q, E ug T nga tagsa ka kumpas ang gilay-on, dayon pindota ang ■ Hunong. Tulo ka bloke ang mabilin.
5. **Ibalhin ang bloke ug usba ang gitas-on niini** — Sa pinahigda nga talan-awon sa Usba, guyora ang tunga sa bloke nga G4 pakanan og tunga sa usa ka kumpas aron magsugod sa kumpas nga 2.5. Guyora ang tuo nga tumoy aron molungtad og usa ka kumpas ang nota. Pindota ang Ctrl+Z ug dayon ang Ctrl+Y aron i-undo ug i-redo ang pag-usab sa gitas-on.
6. **Tipigi ang imong pagtugtog** — Pilia ang Payl → Tipigi isip…, isulod ang my-first-take.amm ug tipigi. Apil na ang instrumento sa file sa maong pananglitan. Pasagdi nga bukas ang kanta hangtod nga matipigan nimo ang kasaysayan sa pag-edit.
7. **Tipigi ang kasaysayan sa pag-edit** — Samtang abli pa ang mao rang proyekto, pilia ang Payl → Kasaysayan · Tipigi…. Tipigi ang kasaysayan isip my-first-take.amr tupad sa kanta nga bag-o nimong gihimo. Ang AMM maoy nagsulod sa kanta ug ang AMR maoy nagtipig sa kasaysayan aron makabalhinbalhin ka sa mga yugto sa pag-edit.
8. **I-export ang unang upat ka kumpas sa WAV** — Pilia ang Payl → I-eksport ang tingog…. Pilia ang WAV, stereo ug Gipili, dayon isulod ang 0 para sa sinugdanan ug 4 para sa kataposan. Pilia ang Tibuok sagol ug i-click ang Ipagawas… aron matipigan ang my-first-take.wav.

### Sugdi ang pagkomposo ug paghan-ay sa upat ka bar

`Payl → Bag-ong awit` · Studio Kit / Studio Piano

1. Kon nakahunong ang playback, pindota ang F8 ug ablihi ang `Paghimo og musika`. Sa Studio Kit, bahina ang usa ka bar ngadto sa 16 ka kahon. Ibutang ang C2 sa kahon 1, 5, 9 ug 13 ug ang D2 sa 5 ug 13. Kopyaha pa og tulo ka beses ang maong bar.
2. Sa Studio Piano, isulod ang mga chord nga C · G · Am · F, tag-upat ka kumpas matag usa. Sulayi ang pagtugtog sa mga nota niini sa tinagsa ingon nga arpeggio. Makapangayo ka usab og mga sugyot nga chord nga mohaom sa melodiya.
3. Magdungan og kausab ang mga hugpong sa nota nga imong gisumpay sa paghan-ay. Aron ang kataposan lang ang mausab, kupti ang Ctrl ug guyora ang maong hugpong aron makahimog bulag nga kopya.
4. Isumpay gamit ang crossfade ang nagsapaw nga mga audio clip. Mahimo nimong irekord nga tinagsa ang daghang input sa usa ka device ug pilion ang gusto nimong take sa matag input.
5. Paghimo og tingog pinaagi sa analog, FM o wavetable synthesis. Pagpili sa napulo ka kurba aron itakda kon unsaon pag-usab sa timbre o kakusog sa tingog.
6. Sa master channel, analisaha ang kinatibuk-ang kakusog sa tingog ug ang true peak, dayon itandi sa orihinal nga kanta.

[Paghimo og musika](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#studio-1) · [Areglo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#studio-2) · [Sintetisador](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#studio-3)

### Instrumento · Mixer

Ablihi ang AMI, SF2 o SF3 pinaagi sa Isulod ang instrumento…, markahi ang mga preset nga gusto nimo ug i-click ang Gipili · Idugang. Mahimo ka usab nga magkuha dinhi og mga instrumento gikan sa mga tracker file. Pilia sa Ipagawas ang koleksiyon… ang mga tingog nga imong gihimo ug tipigi isip hugpong sa mga instrumento nga AMI.

I-on ang compressor sa bass ug ilisi ang tinubdan sa sidechain gikan sa kaugalingong signal sa bass ngadto sa channel sa kick drum. Ipaubos ang threshold hangtod nga mohinay og gamay ang bass sa matag tingog lang sa kick. Kon hinay gihapon ang bass sa sunod nga kumpas, pamub-i ang release time.

### [Sukod ug sinugdanan](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-1)

Ang unang marka sa metronomo mao ang kusog nga kumpas. Padayon ang mga klik bisan kon gihunong ang pagtukar. Kon andam na ang pagrekord, magsugod pag-usab ang ihap sa pagtukar nimo sa unang nota.

Sa «Tukar», pilia ang 4/4 ug paandara ang metronomo. Pag-ihap og upat ka klik ug ibalhin sa 6/8. Sa 6/8, duha ka kuwarta nga nota nga may tuldok ang usa ka bar. Susiha kon dungan bang mobalik ang unang marka ug ang klik nga taas og tono.

### [Mga eksena ug clip](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-2)

Sa lamesa sa Live, eksena ang matag laray ug kanal ang matag kolum. Ang sel nagtumong sa bahin sa orihinal nga kanta. Kon mobalhin og eksena, mohunong ang kanal nga walay sulod ang sel.

Hunonga ang kantang adunay daghang bar. Sa Live, susiha ang resulta sa «Isugyot ang mga eksena» ug iaplikar kini. Gamita ang «Awtomatikong pun-an» aron itakda ang unang kumpas ug ang gitas-on sa bakanteng sel. Sugdi ang unang laray ug iskedyul ang ikaduha sa sunod nga bar. Mobalhin ang marka sa pagtukar sa pag-ilis sa bar. Kon usa ka sel ang pisliton, ang kanal ra niini ang mausab.

### [Gikan sa pasundayag ngadto sa areglo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-3)

Ang «Irekord ang pasundayag» magtipig sa mga pagbalhin nga nahitabo gyod. Ang «Idugang sa areglo» magdugang og mga nota ug kontrol sa kakusog ug posisyon sa tingog sa wala ug tuo sa tumoy sa kanta. Posibleng mausab ang lanog ug ang nagdungan nga mga tingog.

Paandara ang «Irekord ang pasundayag» ug isunod pagtukar ang duha ka eksena. Ipaubos ug ipataas pag-usab ang fader. Pislita ang «Hunonga tanan» ug dayon ang «Idugang sa areglo». Paminawa ang mga bar nga gidugang. I-undo ang pagdugang sa usa lang ka lakang ug i-redo kini. Kon sirad-an ang kanta, mawala ang pasundayag nga wala idugang sa areglo.

### [Pagbalhin sa musika sa dula](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-5)

Mosulod ug mogawas ang mga kanal sumala sa kakusog. Itakda ang sunod nga eksena ug ang gidaghanon sa pagsubli. Kon aktibo ang kondisyon, mag-agad sa kakusog ang agian sa kataposan sa eksena.

Paandara ang «Kahimtang sa dula» ug itakda sa 0.7 ang utlanan sa mga tambol. Ipataas ang kakusog gikan sa 0.6 ngadto sa 0.7. Itakda sa 2 ka kumpas ang pagbalhin ug itandi ang Linear ug Ease sa napulo ka kurba. Paminawa ang kakusog sa tingog sa tunga sa pagbalhin nga «Parehas nga gahom» ug susiha ang kinatas-ang lebel. Gamita ang ✦ sa pagtukar og mubo nga hugpong sa mga nota kausa ibabaw sa musika sa luyo. Ang naandang areglo ang madungog sa ordinaryong player.

[Pagkontrol sa engine sa tinuod nga oras](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Pag-usab sa tono sa pagkanta](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-6)

Sa «Tingog», pag-import og solo nga pagkanta ug pilia ang «Awtomatikong pagtuki». Makita ang linya sa aktuwal nga tono ug mga bloke sa gitumong nga mga nota. Laktawan ang mga notang dili tino o mas mubo sa 50 ms.

Awtomatikong pilia ang tonalidad ug pislita ang «Awtomatikong tul-id». Guyora ang mga bloke pataas o paubos ug ipahiangay ang kusog sa pagtul-id ug oras sa pagbalhin. Ang vibrato nga 100% mopabilin sa orihinal nga pagkurog. Itandi ang orihinal ug ang gitul-id nga tingog, unya idugang ang resulta sa bag-ong kanal. Sa «Himoang mga nota», tukaron sa piniling instrumento ang gitumong nga mga nota sugod sa kasamtangang kumpas.

### [Pagbulag sa mga bahin](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-7)

Ibulag sa HPSS ang mga tingog sa paghapak gikan sa mga tingog nga molungtad. Dili kini tiglain sa tingog sa mag-aawit lang. Gamiton sa ACE-Step Base ang lokal nga modelong na-install aron banabanaon ang gipiling bahin.

Pag-import og kanta nga dili molapas sa 10 ka minuto ug paminawa ang matag resulta sa HPSS nga bulag. Kon naa ang modelo, pilia ug ibulag ang mga tambol lang ug itandi ang samang bahin. Kon hinay ang resulta, basaha ang pasidaan. Posibleng masagol ang orihinal nga tingog o may makulang nga mga nota. Idugang sa bag-ong mga kanal ang gikinahanglan lang nga mga bahin. Ang naandang paagi magpabilin sa orihinal nga tayming ug posisyon sa stereo. Kon luya kaayo ang signal sa AI, lahi nga mga sugyot sa HPSS alang sa tambol ug bajo ang ipakita gikan lang sa pagtuki sa signal. Pilia ang ACE-Step lang aron madungog ang resulta sa modelo.

### [Librarya ug pagpaambit](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-8)

Irehistro ang folder sa «Akong mga file» aron makapangita og AMI, AMM ug AML nga direktang anaa sa maong folder. Ang opisyal nga pag-download moapil sa mga nalambigit nga file ug mosusi sa gidak-on ug SHA-256.

Sa lista sa GitHub, susiha ang gigikanan ug mga kondisyon sa paggamit sa Disco Shark ug i-download kini. Apil sa pag-download ang ArcadeBand. Tipigi kini sa laing ngalan una usba. Ibutang sa usa ka folder ang file nga ipaambit ug ang mga file nga nalambigit niini. Susiha ang katungod sa pag-apod-apod apil sa mga instrumento ug liriko, ug isulat ang gigikanan ug mga kondisyon. Ang «Paghimo og folder sa pagpaambit…» maghimo lang og lokal nga mga kopya ug walay i-upload.

<a name="ai"></a>

### Paghimo og kanta ug mga hugpong sa nota gamit ang AI

Sa kompyuter, ablihi ang `AI → Pag-instalar ug pagkonektar…`. Ang gamit sa pagkonektar ra ang apil sa pakete. Makarekord, maka-edit ug makapatugtog ka bisan walay mga modelo o panggawas nga himan.

[ACE Music](https://acemusic.ai) V1 Flash — Aron makahimo og bag-ong instrumental o maka-edit og bahin, i-install ang [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Basaha ang Artikulo 5 ug Apendise A sa [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Human nimo mouyon sa mga kondisyon ug sa pag-download, pindota ang `I-install ang Flash niini nga himan` ug dayon ang `Sugdi o ikonektar`.

**Lego** — Aron makadugang og melodiya o makailis og seksiyon, susiha ang mga kondisyon sa [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) ug sa [batakang modelo](https://huggingface.co/ACE-Music/acestep-v15-base). Pilia ang device nga moproseso ug ang lokasyon sa pag-instalar, dawata ang mga kondisyon ug i-install. Makakonektar ka usab sa daan nang palibot pinaagi sa pagpili sa folder niini.

Direktang i-download sa imong device ang mga modelo gikan sa opisyal nga mga tinubdan niini. Dili sakop sa lisensiyang MIT sa Amigo ang mga panggawas nga himan ug modelo. [AI · MCP](../../docs/ai-integration.md)

### Pagtipig ug pagpaambit

Pahunonga ang playback ug pilia ang `Tanan · Awit` ug `Tibuok sagol` sa `Payl → I-eksport ang tingog…`. Tipigi isip MP3, WAV, FLAC o Ogg aron mapaminawan bisan walay Amigo.

Sa Partitura, pilia ang channel sa instrumento aron makita ang mga pahina nga gidak-ong A4. Pilia ang Ihaom sa gilapdon ug i-click ang Tipigi PDF… aron matipigan ang tanang pahina sa gipiling bahin isip vector nga PDF. Ang partitura naggamit sa sukod nga 4/4 ug grid sa mga nota nga 1/16.

[Mga yawe](../../docs/playing.md#pc-키보드-연주) · [Usba ang mga nota](../../docs/playing.md#타임라인-탐색) · [Liriko](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Kon hikapon nimo ang piyano, drums, bass guitar o plawta, mosiga ang imong gihikap ug makita sa ibabaw ang ngalan sa nota. Kon maghimo kag bag-ong instrumento, idrowing ang mga dapit nga hikapon sa imong kaugalingong litrato. Aron maka-edit samtang nagtugtog, pindota ug kupti ang lapis sa suok.

![Makita ang C2 inigbunal sa drum](../../docs/screenshots/instrument-drums.png)

### Pagrekord sa drums gamit ang telepono

1. Ikonektar ang kompyuter ug telepono sa samang network. I-on ang `Input → Dawata ang koneksiyon` sa Musician, dayon i-tap ang `Sumpay sa Musician` sa telepono ug pilia ang kompyuter. Inigkonektar, sa kompyuter mogawas ang tingog.
2. Pindota lang ang `Sumpaya · Sige` sa kompyuter kon managsama ang mga numero sa pagkumpirma sa duha ka device.
3. Pilia ang telepono sa `Input → Usba ang sona…`. Itakda ang `Tumong` sa channel nga Studio Kit ug pindota ang `Ipatuman`.
4. Ablihi ang drum set sa telepono ug pindota ang buton sa pagrekord sa mode nga `Tukar` sa Musician. Magsugod ang pagrekord sa unang pagbunal.

Sa kompyuter, moabli kini sa default nga browser. Didto sa maong browser tipigan ang mga instrumento nga imong gihimo.

### [Pagdungan og tukar gamit ang telepono](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#learn-4)

Bisan og giaprobahan na ang koneksyon sa PC, patay gihapon sa sinugdan ang permiso sa mga pad. Ang awtomatikong pagpili mogamit sa unang gitugyan nga kanal. Ang bug-os nga permiso motugot usab sa pagbalhin og eksena ug pagpahunong sa tanan.

Ikonektar ang Amigo Instrument ug tugoti ang usa ra ka kanal. Sa telepono, ablihi ang «Live nga mga pad», pislita ang usa ka sel ug ibalhin ang fader. Susiha sa PC kon kana ra bang kanal ang nausab. Susiha usab ang pagkahan-ay human makonektar pag-usab ug itakda pag-usab ang mga permiso sa bag-ong aparato.

[Instrumento](../../docs/playing.md#터치-악기) · [Input](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

I-download ang [Parallax Postcard](../../samples/modules/parallax-postcard.amm) ug ablihi gamit ang buton sa folder. Mosiga ang mga nota iniglabay sa linya sa tunga. Gawas sa AMM, makapaminaw ka usab sa MIDI, MOD, XM, S3M ug IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Tan-awa ang video sa pagtugtog · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Tan-awa ang video sa pagtugtog · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Ablihi ang playlist sa Amigo Player ug idugang ang mga kanta. Guyora ang mga laray aron ihan-ay kini, dayon tipigi isip AML. Kon relatibo ang mga path sa playlist, ipabilin ang pagkahan-ay sa mga folder ug iapil ang mga file nga AMM ug ang mga nakonektang hugpong sa mga instrumento nga AMI. Kon adunay kantang gilaktawan sa awtomatikong playback, ipatong ang pointer sa simbolo sa pasidaan aron makita ang hinungdan.

Idugang ang mga kanta sa playlist gamit ang + ug i-on ang pagbalikbalik o pagsagol sa han-ay. Matipigan nimo ang playlist gikan sa menu. Inig-abli sa AML, ilisan ang kasamtangang playlist ug motugtog ang unang kanta.

Sa kompyuter, pag-right-click. Sa Android, pindota ug kupti ang buton sa pag-abli. → `Tipigi ang lista…`

Sa Android, magpadayon ang musika bisan i-lock ang screen. Kontrolaha ang playback sa lock screen. Aron mogawas, isira ang Player gikan sa listahan sa bag-ohay lang gigamit nga mga app.

## Paminawa ang mga sampol nga kanta

Apil na ang mga instrumento sa matag AMM. Usa ra ka file ang kinahanglan aron maminaw sa Player o mag-edit sa Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Magbalosbalos ang banjo ug mga tambol nga puthaw niining awit sa Pasko. Sunda ang mga pulong sa Iningles ug Koreano.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Pagdrayb sa daplin sa dagat inig gabii duyog sa baho ug mga synthesizer niining kantang city pop.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Mokanta ang klarinete duyog sa waltz sa piyano. Mosiga ang mga pulong sa kanta matag silaba.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Paminawa ang celesta ug ang kinutlo nga mga kuwerdas sa sayaw gikan sa The Nutcracker. Adunay pasabot sa matag hugpong sa musika.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Ang oboe motukar sa tema duyog sa harpa. Susihon ang 25 ka channel sa talan-awon sa ikaduhang yugto.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Motubag ang synthesizer sa sininkopang linya sa baho.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Magdungan ang organ sa huyang nga mga kumpas ug ang stereo pad.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Paminawa ang 70 ka instrumento sa tinagsa. Makita ang mga ngalan sa liriko.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Sa 0:58, hapsay nga mosaka ang tono sa nag-unang melodiya.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Sa 1:31, mohunong ang kick ug mabilin ang baho ug koro.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Magpuli-puli ang gitara ug mga kampana sa unang walo ka kumpas.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — I-save kining playlist ug ang tulo ka kanta sa ibabaw niini sa samang folder.

[Mga tinubdan ug kondisyon sa paggamit sa matag kanta](../../MUSIC.md)

## Unsang mga file ang angay nakong tipigan?

| File | Gamit                      | Unsa ang itipig uban niini                                                                   |
|------|----------------------------|----------------------------------------------------------------------------------------------|
| AMM  | Kantang i-edit             | Kon nagkonektar kag panggawas nga instrumento, kinahanglan ang AMI niini.                    |
| AMI  | Hugpong sa mga instrumento | Ayaw usba ang relatibong mga path sa kanta ug sa hugpong sa mga instrumento.                 |
| AML  | Playlist                   | Mga path ra sa kanta ang sulod, busa gikinahanglan usab ang mga file sa musika.              |
| AMR  | Kasaysayan sa pag-edit     | Ibutang kini sa samang folder sa AMM nga kapareho og ngalan aron mapasig-uli ang kasaysayan. |

> Kon dili na nimo kinahanglan ang kasaysayan sa pag-edit, pwede nimong papason ang AMR lang. Mapatugtog ug ma-edit gihapon nimo ang kantang gitipigan sa AMM.

Aron ipadala sa usa ra ka file ang kanta apil ang mga panggawas nga instrumento, pilia ang `Payl → Itipig ang kopya uban sa sampol…`.

## Kon nagkinahanglan kag tabang

- Kon walay tingog, i-click sa gawas sa kahon sa teksto ug sulayi pag-usab ang pagtugtog. Sulayi pag-aplikar ang Gitakda sa aparato sa Tingog → Gawas. Susiha sa mosunod nga han-ay ang Master volume sa ibabaw, ang Pahiloma tanan sa 00 Kontrol, ang mga buton nga Hilom·Solo sa channel ug ang audio output device sa operating system.
- Sa file manager, ablihi ang file nga AMM o pilia ang Amigo Player isip padulngan sa pagpaambit. Kon wala ang app sa listahan, gamita ang buton sa folder sa player. Kon adunay pasidaan sa playlist nga AML, pindota ug kupti kini, dayon tugoti ang pag-abli sa folder sa mga kanta pinaagi sa Ikonektar ang folder sa musika…. Magpadayon ang playback bisan palongon nimo ang screen. Mahimo nimong ihunong kadiyot ang playback o mogawas gamit ang media card sa mga pahibalo. Mahimong magkalahi ang mga buton depende sa device.
- Kon nasayop kag edit, ibalik ang nauna gamit ang Ctrl+Z o pilia sa `Usba → Kasaysayan` ang punto nga gusto nimong balikan.
- Kon impormasyon ra bahin sa kanta o video ang makita sa GitHub, pindota ang buton sa pag-download.

## Pagkat-on sa browser

- [Giya sa paggamit](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ceb) — Susiha ang screen sa pag-edit samtang nagtan-aw sa video sa pagtugtog.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ceb) — Sunda ang 8 ka lakang sa animasyon, gikan sa pagpindot sa mga tekla hangtod sa pagtipig sa kanta.
- [Pangita og instrumento](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Pangitaa ang timbre nga imong gusto ug i-download ang hugpong sa mga instrumento nga AMI.

Aron makatan-aw bisan walay internet, kuhaa ang mga file sa [ZIP sa tibuok repository](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) ug ablihi sa browser ang `index.html`, `tutorial.html` ug `instruments.html` gikan sa `docs/guide`. Ipadayon ang pagkahan-ay sa mga folder aron modagan ang mga video ug mga kantang pangpraktis.

[Patakaran sa pagkapribado](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Pag-develop ug pag-build](../../README.dev.md)
