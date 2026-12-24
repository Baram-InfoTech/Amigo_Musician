# Cyfres Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Pob iaith](../../docs/readme/README.md) · **Cymraeg**

Chwaraewch y drymiau ar eich ffôn ac ychwanegwch alaw gyda bysellfwrdd eich cyfrifiadur. Gallwch greu eich cân gyntaf hyd yn oed heb offeryn.

Defnyddiwch fersiwn 0.2.0 neu ddiweddarach i agor ffeiliau AMI ac AMM lle mae sawl offeryn yn rhannu’r un samplau sain. Daw rhai sgrinluniau o fersiwn 0.1.4.

[Lawrlwytho’r ffeiliau gosod](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Recordio eich perfformiad cyntaf](#first-take) · [Chwarae a golygu](../../docs/playing.md) · [Sgrinluniau fesul platfform](../../docs/screenshots/README.md)

[Canllaw i ddefnyddwyr](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy) · [Tiwtorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=cy) · [Chwilio am offerynnau](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Polisi preifatrwydd](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Trwydded y cod](../../LICENSE) · [Telerau defnyddio’r gerddoriaeth a’r offerynnau](../../MUSIC.md) · [Hysbysiadau am ffontiau](../../assets/Korean-font-LICENSE.txt)

## Pa ap ddylwn i ei agor?

- [Amigo Musician](#musician) — Crëwch offerynnau ac ychwanegwch gyfeiliant at eich alaw.
- [Amigo Instrument](#instrument) — Chwaraewch y piano neu’r drymiau ar eich ffôn.
- [Amigo Player](#player) — Gwrandewch ar ganeuon a chrëwch restrau chwarae.

## Gosod

Mae’r pecyn bwrdd gwaith yn cynnwys y tri ap. Ar Android, mae Instrument a Player yn ymddangos ar wahân.

- **Windows 10/11** — Gosodwch y pecyn MSI 64 did ac agorwch yr apiau o’r ddewislen Cychwyn. Ar gyfer y fersiwn gludadwy, echdynnwch holl gynnwys y ffeil ZIP cyn ei rhedeg.
- **Linux** — Ar Ubuntu, defnyddiwch y PPA neu’r pecyn DEB. Agorwch y pecyn Flatpak gyda’r rheolwr meddalwedd.
- **Android 8+** — Agorwch y ffeil APK yn y ffolder lawrlwythiadau i’w gosod.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Gallwch osod y tri ap gyda’i gilydd o’r PPA swyddogol. Mae fersiynau alffa ar gael yno hefyd.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Os nad yw’r gorchymyn `add-apt-repository` ar gael, rhedwch `sudo apt update` ac yna `sudo apt install software-properties-common` yn gyntaf.

Agorwch yr apiau o ddewislen y rhaglenni. Wedyn, defnyddiwch ddiweddarydd meddalwedd Ubuntu a gwiriwch y fersiwn sydd wedi’i gosod a’r fersiwn arfaethedig gyda `apt policy amigo-suite`.

### Defnyddio un ap yn unig ar Linux · AppImage x86_64

Cadwch ffeil AppImage yr ap sydd ei angen arnoch, rhowch ganiatâd i’w rhedeg a chliciwch ddwywaith arni. I ychwanegu’r ap at ddewislen y rhaglenni a rhestr «Agor gyda» y rheolwr ffeiliau, addaswch enw’r ffeil a rhedwch y gorchmynion hyn yn y ffolder lawrlwythiadau.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Gallwch dynnu’r cofnodion gyda’r un gorchymyn. Os nad oes blwch deialog yn ymddangos, defnyddiwch `--integrate` i’w hychwanegu a `--unintegrate` i’w tynnu. Os symudwch y ffeil neu roi un arall yn ei lle, cofrestrwch hi eto. [Rhedeg heb FUSE](../../README.dev.md#linux-appimage)

## Newid iaith y rhyngwyneb

Ar y dechrau, defnyddir iaith y system. Mae newid iaith ap yn dod i rym ar unwaith ac yn parhau pan fyddwch yn ei agor eto. Dewiswch yr eitem gyntaf i ddychwelyd at y dewis awtomatig.

- **Amigo Musician** — `Gosodiadau → Iaith / Language`
- **Amigo Player** — Ar gyfrifiadur, de-gliciwch. Ar Android, pwyswch y botwm agor a’i ddal i lawr. → `Iaith / Language`
- **Amigo Instrument** — Dewiswch yr iaith ar frig llyfrgell yr offerynnau.

Ni fydd teitlau caneuon, geiriau caneuon nac enwau a roesoch i offerynnau yn newid. Mae rhai negeseuon yn ymddangos yn Saesneg neu yn iaith Corea. Mae’r cyfieithiad Quenya yn arbrofol.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Recordiwch sain clap dwylo a’i chwarae ar y bysellau. Os recordiwch y piano a’r drymiau ar sianeli ar wahân, gallwch chwarae rhan y drymiau eto neu newid lefel eu sain heb newid y piano.

[ACE Music](https://acemusic.ai) · [Creu caneuon a brawddegau cerddorol gyda deallusrwydd artiffisial](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Gwylio fideo o’r perfformiad · Jingle Bells (1:03)">
  </picture>
</a>

[Gwylio fideo o’r perfformiad · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Recordio eich perfformiad cyntaf

[First Light · AMM](../../examples/first-light.amm) · [Tiwtorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=cy)

1. **Agorwch y gân ymarfer** — Lawrlwythwch y fersiwn o First Light uchod sy’n cynnwys yr offeryn. Dewiswch first-light.amm o dan Ffeil → Agor cân… i lwytho’r sianel Melody a’r offeryn Bell keys.
2. **Gwrandewch ar dri nodyn** — Yn y modd Offeryn, dewiswch Bell keys a gwiriwch Q=C4. Pwyswch a rhyddhewch y bysellau Q, E a T yn eu trefn. Edrychwch ar y cyrchwr chwarae ar y donffurf a gwiriwch C4, E4 a G4 ar y bysellau.
3. **Ychwanegwch sianel i chwarae arni** — Yn y modd Perfformio, cliciwch ar + Sianel yn y rhestr sianeli. Dewiswch y sianel newydd a gwiriwch fod Bell keys yn ymddangos ym maes yr offeryn. Mae’r ddwy sianel yn defnyddio’r un sain ac nid oes nodau yn y sianel newydd eto.
4. **Recordiwch o’r nodyn cyntaf** — Dewiswch y sianel newydd, gosodwch y curiad cychwynnol i 0 a throwch Quantize wrth recordio ymlaen. Pwyswch ● Recordio i aros am y nodyn cyntaf. Chwaraewch Q, E a T gyda churiad rhwng pob nodyn, yna pwyswch ■ Atal. Mae tri bloc ar ôl.
5. **Symudwch floc a newidiwch ei hyd** — Yn yr olwg lorweddol yn y modd Golygu, llusgwch gorff y bloc G4 hanner curiad i’r dde fel ei fod yn dechrau ar guriad 2.5. Llusgwch ei ymyl dde i ymestyn y nodyn i un curiad. Pwyswch Ctrl+Z ac yna Ctrl+Y i ddadwneud ac ail-wneud y newid i’r hyd.
6. **Cadwch eich perfformiad** — Dewiswch Ffeil → Cadw fel…, teipiwch my-first-take.amm a chadwch y ffeil. Mae’r offeryn wedi’i gynnwys yn ffeil y gân hon. Cadwch y gân ar agor nes i chi gadw’r hanes golygu.
7. **Cadwch gangen o’r hanes golygu** — Gyda’r un prosiect ar agor o hyd, dewiswch Ffeil → Hanes · Cadw…. Cadwch yr hanes fel my-first-take.amr wrth ymyl y gân rydych newydd ei chreu. Mae’r ffeil AMM yn cynnwys y gân ac mae’r ffeil AMR yn cadw’r hanes fel y gallwch symud rhwng fersiynau.
8. **Allforiwch y pedwar curiad cyntaf fel WAV** — Dewiswch Ffeil → Allforio sain…. Dewiswch WAV, stereo a Dewisiad, yna rhowch 0 ar gyfer y dechrau a 4 ar gyfer y diwedd. Dewiswch Cymysgedd llawn a chliciwch ar Allforio… i gadw my-first-take.wav.

### Cyfansoddi a threfnu gan ddechrau gyda phedwar bar

`Ffeil → Cân newydd` · Studio Kit / Studio Piano

1. Wedi atal y chwarae, pwyswch F8 ac agorwch `Cyfansoddi`. Yn Studio Kit, rhannwch far yn 16 cam. Rhowch C2 ar gamau 1, 5, 9 a 13 a D2 ar gamau 5 a 13. Copïwch y bar deirgwaith eto.
2. Yn Studio Piano, rhowch C · G · Am · F i mewn, pedwar curiad i bob cord, a cheisiwch eu chwarae fel arpeggios. Gallwch hefyd gael awgrymiadau am gordiau sy’n gweddu i’r alaw.
3. Mae brawddegau cerddorol cysylltiedig yn newid gyda’i gilydd yn y trefniant. I newid yr un olaf yn unig, daliwch Ctrl wrth ei llusgo i greu copi annibynnol.
4. Cydblethwch glipiau sain sy’n gorgyffwrdd drwy bylu un wrth i’r llall gryfhau. Gallwch recordio sawl mewnbwn o’r un ddyfais ar wahân a dewis y recordiad sydd orau gennych ar gyfer pob mewnbwn.
5. Crëwch seiniau gan ddefnyddio synthesis analog, FM neu dabl tonnau. Dewiswch un o ddeg cromlin i reoli sut mae ansawdd neu lefel y sain yn newid.
6. Ar y brif sianel, dadansoddwch y cryfder sain integredig a’r gwir frig ar draws y gân gyfan a chymharwch y canlyniadau â’r gân wreiddiol.

[Cyfansoddi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#studio-1) · [Trefniant](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#studio-2) · [Syntheseisydd](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#studio-3)

### Offeryn · Cymysgydd

Agorwch AMI, SF2 neu SF3 drwy Mewnforio offerynnau…, ticiwch y rhagosodiadau a ddymunwch a chliciwch ar Dewis · Ychwanegu. Gallwch hefyd echdynnu offerynnau o ffeiliau tracio cerddoriaeth yma. Dewiswch y seiniau rydych wedi’u creu yn Allforio banc… a’u cadw fel casgliad AMI.

Trowch y cywasgydd ymlaen ar y bas a newidiwch ffynhonnell y gadwyn ochr o signal y bas ei hun i sianel y drwm bas. Gostyngwch y trothwy nes bod lefel y bas yn gostwng ychydig dim ond pan fydd y drwm bas yn swnio. Os yw’r bas yn dal yn rhy dawel ar y curiad nesaf, byrhewch yr amser rhyddhau.

### [Arwydd amser a man cychwyn](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-1)

Mae’r marc cyntaf ar y metronom yn dangos y curiad cryf. Mae’r clic yn parhau hyd yn oed pan fydd y chwarae wedi stopio. Pan fydd y recordydd yn aros i ddechrau, mae’r cyfrif yn ailddechrau wrth ichi chwarae’r nodyn cyntaf.

Yn «Perfformio», dewiswch 4/4 a throwch y metronom ymlaen. Cyfrwch bedwar clic ac yna newidiwch i 6/8. Yn 6/8, mae dau grosiet dotiog yn gwneud un bar. Gwiriwch fod y marc cyntaf a’r clic traw uchel yn dychwelyd gyda’i gilydd.

### [Golygfeydd a chlipiau](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-2)

Yn y grid «Byw», mae pob rhes yn olygfa a phob colofn yn sianel. Mae’r celloedd yn cyfeirio at rannau o’r gân wreiddiol. Mae cell wag yn stopio’r sianel honno wrth newid golygfa.

Stopiwch gân sy’n para sawl bar. Yn «Byw», pwyswch «Awgrymu golygfeydd», gwiriwch y canlyniad a phwyswch «Defnyddio’r awgrym». I lenwi cell wag, defnyddiwch «Llenwi’n awtomatig» a gosodwch y curiad cyntaf a’r hyd. Dechreuwch y rhes gyntaf a threfnwch i’r ail ddechrau ar y bar nesaf. Mae’r dangosydd chwarae’n symud wrth i’r bar ddechrau. Os pwyswch un gell, dim ond y sianel honno sy’n newid.

### [O berfformiad i drefniant](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-3)

Mae «Recordio perfformiad» yn cofnodi’r newidiadau sy’n digwydd mewn gwirionedd. Mae «Ychwanegu at y trefniant» yn rhoi nodau a rheolyddion lefel sain a phanio ar ddiwedd y gân. Gall yr atseinio a’r synau sy’n gorgyffwrdd amrywio.

Trowch «Recordio perfformiad» ymlaen a chwaraewch ddwy olygfa yn eu tro. Symudwch y llithrydd i lawr ac yn ôl i fyny. Pwyswch «Stopio popeth» ac yna «Ychwanegu at y trefniant». Gwrandewch ar y bariau newydd, dadwnewch yr ychwanegiad mewn un cam ac yna pwyswch «Ailwneud». Pan fyddwch yn cau’r gân, bydd unrhyw berfformiadau heb eu hychwanegu yn diflannu.

### [Newidiadau yng ngherddoriaeth y gêm](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-5)

Mae sianeli’n dechrau ac yn peidio â chwarae yn ôl y dwysedd. Ar ôl ichi ddewis yr olygfa nesaf, pennu sawl gwaith i ailadrodd a throi’r amod ymlaen, y dwysedd sy’n penderfynu pa lwybr i’w ddilyn ar ddiwedd yr olygfa.

Trowch «Cyflwr gêm» ymlaen a gosodwch drothwy’r drymiau i 0.7. Codwch y dwysedd o 0.6 i 0.7. Gosodwch hyd y trawsnewid i 2 guriad a chymharwch Linear ac Ease o blith y deg cromlin. Gyda «Pŵer cyson», gwrandewch ar lefel y sain hanner ffordd drwy’r trawsnewid a gwiriwch y brigau. Pwyswch ✦ i chwarae cymal byr unwaith dros y gerddoriaeth gefndir. Mae’r chwaraewr arferol yn chwarae’r trefniant diofyn.

[Rheoli mewn amser real o’r peiriant gêm](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Golygu traw’r llais](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-6)

Yn «Lleisiau», mewnforiwch unawd lleisiol a dewiswch «Dadansoddi’n awtomatig» i weld llinell y traw gwirioneddol a blociau’r nodau targed. Hepgorir nodau sy’n fyrrach na 50 ms a’r rhai nad yw eu traw yn sicr.

Dewiswch y cywair yn awtomatig ac yna pwyswch «Cywiro’n awtomatig». Llusgwch y blociau i fyny neu i lawr ac addaswch gryfder y cywiro a’r amser newid. Mae vibrato ar 100% yn cadw’r cryndod gwreiddiol. Cymharwch y llais gwreiddiol â’r llais wedi’i gywiro ac ychwanegwch y fersiwn wedi’i chywiro at sianel newydd. Gyda «Trosi i nodau», mae’r offeryn a ddewiswyd yn chwarae’r nodau targed o’r curiad presennol ymlaen.

### [Gwahanu rhannau](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-7)

Mae HPSS yn gwahanu synau taro oddi wrth synau hir a gynhelir. Nid yw’n ynysu’r llais ar ei ben ei hun. Mae ACE-Step Base yn defnyddio’r model sydd wedi’i osod yn lleol i amcangyfrif y rhan a ddewiswyd.

Mewnforiwch gân sy’n para hyd at 10 munud a gwrandewch ar ganlyniadau HPSS ar wahân. Os oes gennych y model, gwahanwch y drymiau yn unig a chymharwch yr un darn. Os yw’r canlyniad yn wan, darllenwch y rhybudd. Gall rhywfaint o’r sain wreiddiol fod yn gymysg â’r rhan neu gall nodau fod ar goll. Ychwanegwch y rhannau sydd eu hangen yn unig at sianeli newydd. Mae'r modd diofyn yn cadw amseriad a delwedd stereo y gwreiddiol. Os yw'r signal AI yn rhy wan, dangosir awgrymiadau HPSS ar wahân ar gyfer y drymiau a'r bas o ddadansoddi'r signal yn unig. Dewiswch ACE-Step yn unig i glywed y model.

### [Y llyfrgell a rhannu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-8)

Cofrestrwch ffolder yn «Fy ffeiliau» i chwilio am ffeiliau AMI, AMM ac AML yn uniongyrchol ynddi. Mae lawrlwythiadau swyddogol yn cynnwys y ffeiliau cysylltiedig ac yn gwirio’r maint a’r swm gwirio SHA-256.

Yn rhestr GitHub, gwiriwch ffynhonnell ac amodau defnyddio Disco Shark ac yna lawrlwythwch y gân. Caiff ArcadeBand ei lawrlwytho hefyd. Defnyddiwch «Cadw fel» i olygu copi ag enw gwahanol. Rhowch y ffeiliau i’w rhannu a’r ffeiliau cysylltiedig yn yr un ffolder. Gwiriwch fod gennych hawl i ddosbarthu’r offerynnau a’r geiriau hefyd, a nodwch y ffynhonnell a’r amodau. Dim ond copïau lleol y mae «Creu ffolder rhannu…» yn eu creu. Nid yw’n uwchlwytho dim.

<a name="ai"></a>

### Creu caneuon a brawddegau cerddorol gyda deallusrwydd artiffisial

Ar y cyfrifiadur, agorwch `AI → Gosod a chysylltu…`. Dim ond y swyddogaethau integreiddio sydd wedi’u cynnwys. Gallwch recordio, golygu a chwarae heb fodelau nac offer allanol.

[ACE Music](https://acemusic.ai) V1 Flash — Gosodwch y rhyngwyneb llinell orchymyn [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) i greu darn offerynnol newydd neu olygu rhannau. Darllenwch adran 5 ac atodiad A o’r [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Cytunwch i’r telerau ac i’r lawrlwythiad, yna pwyswch `Gosod Flash yn lleol` ac wedyn `Dechrau neu gysylltu`.

**Lego** — I ychwanegu alaw neu newid adran, darllenwch delerau [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) a’r [model sylfaenol](https://huggingface.co/ACE-Music/acestep-v15-base). Dewiswch y ddyfais gyfrifo a’r lleoliad gosod, cytunwch i’r telerau a dechreuwch y gosodiad. Gallwch gysylltu ag amgylchedd sy’n bodoli eisoes drwy ddewis ei ffolder.

Caiff y modelau eu lawrlwytho’n uniongyrchol i’ch dyfais o’r ffynonellau swyddogol. Nid yw trwydded MIT Amigo yn berthnasol i offer na modelau allanol. [AI · MCP](../../docs/ai-integration.md)

### Cadw a rhannu

Ataliwch y chwarae a dewiswch `Popeth · Cân` a `Cymysgedd llawn` yn `Ffeil → Allforio sain…`. Cadwch y gân fel MP3, WAV, FLAC neu Ogg i wrando arni heb Amigo.

Yn y modd Sgôr, dewiswch sianel offeryn i weld rhagolwg o’r tudalennau A4. Dewiswch Ffitio i’r lled a chliciwch ar Cadw PDF… i gadw holl dudalennau’r rhan a ddewiswyd fel ffeil PDF fector. Dangosir y sgôr mewn amser 4/4 ar grid o hanner cwaferau (1/16).

[Bysellau](../../docs/playing.md#pc-키보드-연주) · [Golygydd nodau](../../docs/playing.md#타임라인-탐색) · [Geiriau](../../docs/playing.md#곡-정보와-가사) · [Cymysgydd](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Pan gyffyrddwch â’r piano, y drymiau, y gitâr fas neu’r ffliwt, bydd y man a gyffyrddwyd yn goleuo a bydd enw’r nodyn yn ymddangos ar y brig. Wrth greu offeryn, lluniwch barthau cyffwrdd ar lun o’ch dewis. Wrth chwarae, pwyswch a daliwch y pensil yn y gornel i olygu.

![C2 yn ymddangos wrth daro’r drymiau](../../docs/screenshots/instrument-drums.png)

### Recordio’r drymiau gyda’ch ffôn

1. Cysylltwch y cyfrifiadur a’r ffôn â’r un rhwydwaith. Galluogwch `Mewnbynnau → Derbyn cysylltiadau` yn Musician, yna tapiwch `Cysylltu â Musician` ar y ffôn a dewiswch y cyfrifiadur. Ar ôl cysylltu, daw’r sain o’r cyfrifiadur.
2. Pwyswch `Cysylltu · Iawn` ar y cyfrifiadur dim ond os yw’r rhifau cadarnhau ar y ddwy ddyfais yn cyfateb.
3. Dewiswch eich ffôn yn `Mewnbynnau → Golygu parth…`. Gosodwch `Targed` i sianel Studio Kit a phwyswch `Gosod`.
4. Agorwch y set ddrymiau ar eich ffôn a phwyswch y botwm recordio yn y modd `Perfformio` yn Musician. Mae’r recordio’n dechrau gyda’r ergyd gyntaf.

Ar gyfrifiadur, mae Instrument yn agor yn y porwr diofyn. Cedwir yr offerynnau a grëwch yn y porwr hwnnw.

### [Chwarae gyda’ch gilydd dros y ffôn](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#learn-4)

Hyd yn oed ar ôl ichi ganiatáu’r cysylltiad ar y cyfrifiadur, mae rheoli’r padiau wedi’i analluogi yn ddiofyn. Mae’r dewis awtomatig yn defnyddio’r sianel gyntaf a neilltuwyd. Mae mynediad llawn hefyd yn caniatáu newid golygfa a stopio popeth.

Cysylltwch Amigo Instrument a chaniatewch fynediad i un sianel yn unig. Ar y ffôn, agorwch «Padiau byw», tapiwch gell a symudwch y llithrydd. Gwiriwch ar y cyfrifiadur mai dim ond y sianel honno sy’n newid. Gwiriwch y cynllun ar ôl ailgysylltu a gosodwch y caniatâd eto ar gyfer pob dyfais newydd.

[Offeryn](../../docs/playing.md#터치-악기) · [Mewnbynnau](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Lawrlwythwch [Parallax Postcard](../../samples/modules/parallax-postcard.amm) ac agorwch y darn gyda’r botwm ffolder. Mae’r nodau’n goleuo wrth groesi’r llinell ganol. Yn ogystal ag AMM, gallwch wrando ar ffeiliau MIDI, MOD, XM, S3M ac IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Gwylio fideo o’r perfformiad · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Gwylio fideo o’r perfformiad · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Agorwch y rhestr chwarae yn Amigo Player ac ychwanegwch ganeuon. Llusgwch y rhesi i’r drefn a ddymunwch a chadwch y rhestr fel AML. Os yw’r rhestr yn defnyddio llwybrau cymharol, cadwch strwythur y ffolderi ac anfonwch y rhestr gyda’r ffeiliau AMM ac unrhyw gasgliadau AMI cysylltiedig. Os bydd y chwarae awtomatig yn hepgor cân, daliwch bwyntydd y llygoden dros yr eicon rhybudd i weld pam.

Ychwanegwch ganeuon at y rhestr gyda + a dewiswch ailadrodd neu chwarae ar hap. Gallwch gadw’r rhestr o’r ddewislen. Pan agorwch ffeil AML, bydd yn disodli’r rhestr gyfredol a bydd y gân gyntaf yn dechrau chwarae.

Ar gyfrifiadur, de-gliciwch. Ar Android, pwyswch y botwm agor a’i ddal i lawr. → `Cadw rhestr…`

Ar Android, mae’r gerddoriaeth yn parhau wrth i chi gloi’r sgrin. Gallwch reoli’r chwarae o’r sgrin glo. Caewch Player yn y rhestr o apiau diweddar i orffen.

## Gwrandewch ar y caneuon enghreifftiol

Mae’r offerynnau ym mhob ffeil AMM. Un ffeil sydd ei hangen i wrando yn Player neu olygu yn Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Mae’r banjo a’r drymiau dur yn ateb ei gilydd yn y garol hon. Dilynwch y geiriau yn Saesneg ac yn Coreaeg.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Ewch am dro ar hyd yr arfordir liw nos i sain bas a syntheseisyddion y trac city pop hwn.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Mae’r clarinét yn canu dros wals ar y piano. Mae’r geiriau’n goleuo fesul sillaf.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Gwrandewch ar y selesta a’r tannau wedi’u plycio yn y ddawns hon o’r bale The Nutcracker. Mae’r esboniadau’n dilyn yr ymadroddion cerddorol.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Mae’r obo yn canu’r thema i gyfeiliant y delyn. Archwiliwch 25 sianel yr olygfa o’r ail act.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Mae syntheseisydd yn ateb llinell fas drawsacennog.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Mae’r organ yn chwarae ar y curiadau gwan dros bad stereo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Gwrandewch ar 70 offeryn fesul un. Mae’r enwau yn y geiriau.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Yn 0:58 mae’r brif alaw yn llithro i fyny.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Yn 1:31 daw’r drwm bas i ben a’r bas a’r côr yn unig sydd ar ôl.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Mae’r gitâr a’r clychau’n cymryd eu tro yn yr wyth bar cyntaf.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Cadwch y rhestr chwarae hon a’r tair cân yn union uwch ei phen yn yr un ffolder.

[Ffynonellau a thelerau defnyddio pob cân](../../MUSIC.md)

## Pa ffeiliau ddylwn i eu cadw?

| Ffeil | Diben                 | Beth i’w gadw gyda hi                                                                 |
|-------|-----------------------|---------------------------------------------------------------------------------------|
| AMM   | Cân i’w golygu        | Os ydych wedi cysylltu offerynnau allanol, mae angen y ffeil AMI gyfatebol arnoch.    |
| AMI   | Casgliad o offerynnau | Cadwch y llwybrau cymharol rhwng y gân a’r casgliad o offerynnau.                     |
| AML   | Rhestr chwarae        | Dim ond llwybrau’r caneuon sydd yn y rhestr. Mae angen y ffeiliau cerddoriaeth hefyd. |
| AMR   | Hanes golygu          | Rhowch y ffeil wrth ymyl y ffeil AMM o’r un enw i adfer yr hanes.                     |

> Os nad oes angen yr hanes golygu arnoch, gallwch ddileu’r ffeil AMR yn unig. Gallwch barhau i chwarae a golygu’r gân sydd wedi’i chadw yn y ffeil AMM.

I anfon y gân a’r offerynnau allanol mewn un ffeil, dewiswch `Ffeil → Cadw copi gyda samplau…`.

## Cymorth

- Os na chlywch unrhyw sain, cliciwch y tu allan i’r maes testun a chwaraewch eto. Rhowch gynnig ar ddefnyddio Diofyn y ddyfais yn Sain → Allbwn. Gwiriwch y rhain yn eu trefn, sef Prif lefel ar y brig, Tewi popeth yn 00 Rheolyddion, botymau Distewi·Unawd y sianel a dyfais allbwn sain y system weithredu.
- Yn y rheolwr ffeiliau, agorwch y ffeil AMM neu dewiswch ei rhannu â Amigo Player. Os nad yw’r ap ar y rhestr, defnyddiwch y botwm ffolder yn Player. Os bydd rhybudd yn ymddangos ar restr chwarae AML, pwyswch y rhestr a’i dal i lawr a chaniatáu mynediad i’r ffolder ganeuon drwy Cysylltu ffolder cerddoriaeth…. Mae’r chwarae’n parhau pan fyddwch yn cau’r sgrin. Gallwch oedi neu adael drwy ddefnyddio’r cerdyn cyfryngau yn yr hysbysiadau. Gall y botymau sydd ar gael amrywio yn ôl y ddyfais.
- Os gwnewch gamgymeriad wrth olygu, dadwnewch y newid gyda Ctrl+Z neu dewiswch yn `Golygu → Hanes` y pwynt i ddychwelyd ato.
- Os mai dim ond gwybodaeth am y gân neu’r fideo sydd i’w gweld ar GitHub, pwyswch y botwm lawrlwytho.

## Dysgu yn y porwr

- [Canllaw i ddefnyddwyr](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=cy) — Archwiliwch y golygydd wrth wylio fideos o’r perfformiadau.
- [Tiwtorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=cy) — Dilynwch 8 cam yr animeiddiad o wasgu’r fysell gyntaf hyd at gadw’r gân.
- [Chwilio am offerynnau](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Chwiliwch am yr ansawdd sain a ddymunwch a lawrlwythwch y casgliad o offerynnau AMI.

I weld y deunydd heb gysylltiad â’r rhyngrwyd, echdynnwch [Yr ystorfa gyfan fel ffeil ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) ac agorwch `index.html`, `tutorial.html` a `instruments.html` o’r ffolder `docs/guide` yn eich porwr. Cadwch strwythur y ffolderi fel bod y fideos a’r darnau ymarfer yn gweithio.

[Polisi preifatrwydd](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Datblygu ac adeiladu](../../README.dev.md)
