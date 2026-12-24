# Amigo Suite · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Ilyë lambir](../../docs/readme/README.md) · **Quenya**

Á palpa tompor mi i palantír ar á tyalë lírë as i tasar i nótamo. Polilyë carë i minya lindelya lá samin tyalma.

Á panta AMI ar AMM i samir i imyar lámar as 0.2.0 hya nessa. Emmali nar et 0.1.4.

[Á mapa](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Á tecë i minya tyalelya](#first-take) · [Tyalë ar vistalë](../../docs/playing.md) · [Emmar i nostaléron](../../docs/screenshots/README.md)

[Parma](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya) · [Lindalë](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=qya) · [Á saca tyalmar](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Hanyar nurtalëo](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Hanyar yúmava i tengwaron](../../LICENSE) · [Hanyar lindelion ar tyalmaron](../../MUSIC.md) · [Tengwaron nyarië](../../assets/Korean-font-LICENSE.txt)

## Mana i carma yan pantuva?

- [Amigo Musician](#musician) — Á cara tyalmar ar á yanta ómar nu i lírë.
- [Amigo Instrument](#instrument) — Á tyalë piano hya tompor mi i palantír.
- [Amigo Player](#player) — Á lasta lindeli ar á yanta té mi tetemir.

## Panyalë

I er lanya nótamova samë i neldë carmar. Mi Android cenilyë Instrument ar Player erinqua.

- **Windows 10/11** — Á panya i 64-bit MSI ar á yesta i carma et Start. Qui mapilyë i portable ZIP, á et-tuca ilyë files nó yestalyë.
- **Linux** — Mi Ubuntu á yúya PPA hya DEB. Á panta i Flatpak lanya as i cunyar carmaron.
- **Android 8+** — Á panta i APK mi Downloads panyien sa.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Á panya i neldë carmar et i PPA Amigo. Samë yando alpha lanyar.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Qui `add-apt-repository` úva hirna, á cara `sudo apt update` ar `sudo apt install software-properties-common` minyavë.

Á yesta i carma et i tetemë carmaron. Ubuntu Software Updater tuluva lanyar nessëa. Á cesta i lanya panyaina ar i tulila as `apt policy amigo-suite`.

### Á yesta er carma mi Linux · AppImage x86_64

Á varya i AppImage i carmava, á lavë yestalë ar á palpa sa yú. Carien essë mi i tetemë carmaron ar mi Open With, á cara sinë quettar mi i folder yassen mapielyes. Á vista i essë ve mauya.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Á cara i imya quetta enqua hehtien i essë. Lá senna, á yúya `--integrate` panyien hya `--unintegrate` hehtien. Qui tulcalyë i file hyana nómenn' hya vistalyës, á panya enqua. [Á yesta pen FUSE](../../README.dev.md#linux-appimage)

## Á vista i lambë

Ilya carma yesta as i lambë i nótamo. I vista tulë sí ar lemyë apa entulië. Á cila i minya essë hirien i lambë insë enqua.

- **Amigo Musician** — `Sanyë → Lambë / Language`
- **Amigo Player** — Mi nótamo á palpa i forya tasar. Mi Android á harya i tasar «Á panta lindë». → `Lambë / Language`
- **Amigo Instrument** — Á cila i lambë or i mar tyalmaron.

I essi lindelion, quettar ar essi tyalmaron i tencelyë lemya. Nyariéli nar mi English hya Korean. I Quenya ná tyasta.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Á tecë i hlón i ranqualyato ar á tyalë sa as i tasar. Á tecë piano ar tompor mi atta tiër. Sí polilyë tyalë i tompor enqua hya vista túltala óma téva lá vistala i piano.

[ACE Music](https://acemusic.ai) · [Á cara lindë hya ranta as AI](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Á cena i tyalë · Jingle Bells (1:03)">
  </picture>
</a>

[Á cena i tyalë · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Á tecë i minya tyalelya

[First Light · AMM](../../examples/first-light.amm) · [Lindalë](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=qya)

1. **Á panta i tyalië lindë** — Á mapa First Light or, as i tyalma mi sa. Á cila first-light.amm mi Parma → Á panta lindë… tulien i tië Melody ar i tyalma Bell keys.
2. **Á lasta nelde noti** — Mi Tamma á cila Bell keys ar cena Q=C4. Á palpa ar lerya Q, E ar T mi randa. Á cena i tyalië tehta or i emma i hlóno ar C4, E4, G4 mi i tasar piano.
3. **Á yanta tië tecien** — Mi Lindë á appa + Tië mi i tetemë tierion. Á cila i vinya tië ar á cena Bell keys mi i nómë tyalmava. I atta tier samir i imya hlón ar i vinya tië lá samë tengwi en.
4. **Á tecë i minya ómallo** — Á cila i vinya tië, á panya i yesta mi palpa 0 ar á carë Record quantize. Á palpa ● Á mapa lartan i minya nota. Á tyalë Q, E ar T as er palpa imbi ar á palpa ■ Á pusta. Neldë ondor lemir.
5. **Vista nota nómë ar andalë** — Mi horizontal view Vista-o á tucë i G4 block hroa per-beat foryanna yestan mi beat 2.5. Á tucë i forya réna andien i nota er beat. Á palpa Ctrl+Z ar tá Ctrl+Y nan-carien ar ata-carien i andalë vistalë.
6. **Á varya i tyalië** — Á cila Parma → Varya ve…, tecë my-first-take.amm ar varya. Sina apacenta samë tyalma mi sa. Á hepa i lindë pantaina tenna varyalyë i quentalë vistaron.
7. **Á hepa i quentalë vistaron** — Mi i imya lindë en pantaina, á cila Parma → Edit history · Á varya…. Á varya i quentalë ve my-first-take.amr ara i lindë i sí carnelyë. I AMM parma hepa i lindë, i AMR parma hepa i quentalë lelyan imbi vistalë lúmi.
8. **Menta i minyë canta beats ve WAV** — Á cila Parma → Á mentë láma…. Á cila WAV, stereo ar Imbi cilina, tá tecë 0 yestan ar 4 mettan. Á cila Ilya · Mix ar appa Á mentë… varyan my-first-take.wav.

### Á cara ar latya lindë mi canta lestar

`Parma → Vinya lindë` · Studio Kit / Studio Piano

1. Á pusta i lindë, á palpa F8 ar á panta `Lindalë`. Mi Studio Kit á hyarë lesta mir 16 nossi. Á panya C2 mi 1, 5, 9, 13 ar D2 mi 5 ar 13. Á cara neldë imyar i lesto.
2. Mi Studio Piano á tecë C · G · Am · F, canta palpi ilyan. Á hyarë i ómar ve arpeggio. Polilyë maquë ómar i fitir i líren.
3. Mi latyalë i rantali yantainë vistar as. Vistien er i métima ranta, á harya Ctrl ar á tuca carien imya erinqua.
4. Á yanta i hlónrantar i untar imbë, er linta firila ar i exa ortala. Et er carma polilyë tecë ilya tulma erinqua ar cila i tyalë ilyan.
5. Á cara lammar as analog, FM ar wavetable. Á cila minë i 10 locion vistien i nostalë hya taura i hlóno.
6. Mi master á cesta i taura ilya i lindëo ar i anorta hlón (true peak). Á hlarë sa ar i yára lindë er apa er.

[Lindalë](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#studio-1) · [Pantië](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#studio-2) · [Synthesizer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#studio-3)

### Tamma · Mixer

Á panta AMI, SF2 hya SF3 ter Tulya tammar…, cila i merinë preset ar appa Cilmë · Á yanta. Sinomë polilyë yando mapa tyalmari tracker filellon. Á cila ómalyar mi Mentë hosta… ar varya te ve AMI hosta.

Á carë compressor mi bass ar vista i sidechain i véra signallo kick channelna. Á núta threshold tenna i bass núta pityavë er írë i kick hlónë. Qui i bass en ná quilda mi i enta beat, á sinta i release lúmë.

### [Lúmë ar yesta](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-1)

I minya tehta i metronomeo tana i tulca beat. I metronome lá pusta írë i lindë pustëa. Írë lartalyë i minya tengwë tecien, i nótië en yesta írë tyalyës.

Mi «Lindë» á cila 4/4 ar á orta i metronome. Á notë canta lámar ar tá á vista mir 6/8. Mi 6/8 atta canta-rantar ó er tixë ilyassë carir er bar. Á cena qui i minya tehta ar i tára láma ata tulir asë.

### [Cendi ar lassi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-2)

Mi «Cuina» ilya téma ná cenda ar ilya tyellë tarwa ná tië. Ilya cell tana ranta i yára lindëo. Írë cenda vista, cell lusta pusta tierya.

Á pusta lindë arwa limbë bar. Mi «Cuina» á cena i cendi «Á tana cendi» antëa, ar tá á yanta tai. «Á quanta insë» quanta cell lusta. Á cila i minya beat ar i andassë. Á yesta i minya téma ar á tulya i attëa i enta barenna. I tehta lindaléva lelya enta témanna i rénassë. Á nirë er cell vistien eressë tierya.

### [Lindalello pantienna](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-3)

«Á tecë lindalë» tecë er i visti i martaner. «Á yanta i lirienna» yanta tengwi ar tehtar Volume ar Pan i lindëo mettanna. I lámar ata hlárinë ar i lámar hostainë polir ahya.

Á orta «Á tecë lindalë» ar á linda atta cendi, minya ar tá attëa. Á núta i fader ar á ata orta sa. Á cila «Á pusta ilyë» ar tá «Á yanta i lirienna». Á hlarë i vinye bar. Á nanwenya ilya i yantië er lúmessë ar á ata carë. Lindalë lá yantaina vanya írë holyal i lindë.

### [Visti lindëo mi tyalië](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-5)

I tier tulir ar autar ve i túrë. Á cila i enta cenda ar i nótë atyalëo, ar á orta i sanya. I rénassë i tië hyarë ve i túrë.

Á orta «Tyalië» ar á carë i réna Tamborwa 0.7. Á orta i túrë 0.6-llo 0.7-nna. Á cila 2 beat i vistien ar á tyasta Linear ar Ease imbë i cainen cúvar. Á hlarë i Volume i endessë i vistiëo yo «Túre véla» ar á cena i analta nótë. Yo ✦ á linda er lúmessë sinta liritë or i lindë. I senwa player linda i pantië yára.

[Turië i engine sí](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Vistië i tárië ómava](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-6)

Mi «Óma» á tulya lindë er ómava ar á cila «Á cesta insë». Cenuval i tië i nanwa táriëo ar i ondor i tengwion cilinë. I tengwi úsinë hya sintë lá 50 ms lantar hequa.

Á cila i key immo ar tá á nirë «Á envinyata insë». Á tucë i ondor or ar undu. Á vista i túrë envinyatava ar i lúmë vistava. Vibrato 100% varya i yára palavë. Á hlarë i sundo ar i óma envinyanta, ar á yanta i yávë vinya tienna. «Á vista mir tengwi» tyarë i tamma cilina linda i tengwi cilinë i síra beat-llo.

### [Hyarië rantaron](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-7)

HPSS hyarë i lámar petiéva ar i andë lámar. Úa hyarë er i óma lindaléva. ACE-Step Base cesta i ranta cilina yo i model tulcaina mi carma sina.

Á tulya lindë tenna 10 min ar á hlarë ilya ranta HPSS-va eressë. Qui haryal i model, á cila er Tambor, á hyarë sa ar á hlarë i imya ranta entë atta yávin. Qui i yávë ná milya, á cenda i ormë. Lámali i sundo polir lemya ar tengweli polir vanya. Á yanta er i maucë rantar vinyë tiennar. I vanya lé varya lúmessë ar i stereo nómë i yáresse ómawa. Qui i AI tengwë ná urulóra, HPSS anta exë tanwali rá i tambor ar bass, óma-cestala eressë. Á cilë er ACE-Step lára i model óma hlarien.

### [Parmassë ar antalië](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-8)

Mi «Ninyë parmar» á tecë hampa cestien parmar AMI, AMM ar AML mi hampa tana eressë, lá mi hampi undu sa. I tultië i heruon tulya yando i parmar limyainë ar tyasta i haura ar SHA-256.

Mi i lista GitHub á cenda i sundo ar i sanyer Disco Shark-va ar tá á tulya sa. ArcadeBand tulë ó sa. Á varya sa ó exa essë ar tá á vista sa. Á panya i parma antaina ar i parmar limyainë mi er hampa. Á tyasta qui haryal lavalë antien yando i tammar ar i quettar i lindëo. Á tecë i sundo ar i sanyer. «Á cara vinya hampa…» carë er entulmar mi carma sina. Úa menta parmar i remmenna.

<a name="ai"></a>

### Á cara lindë hya ranta as AI

Mi nótamo á panta `AI → Installation · Á limya…`. Er i yanwë ná panyaina. Polilyë tecë, vista ar tyalë lindë pen emmar AI ar etya carmar.

[ACE Music](https://acemusic.ai) V1 Flash — Carien lindë tyalmaron hya vistien ranta á panya [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Á henta i 5a ranta ar i A amba [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)o. Apa nátyë véra i hanyain ar i mapien, á cila `Á panya Flash mi carma sina` ar apa `Á yesta hya limya`.

**Lego** — Yantien lírë hya vistien ranta á henta i hanyar [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) ar [Sundóma AI](https://huggingface.co/ACE-Music/acestep-v15-base). Á cila i carma nótien ar i folder, á lavë i hanyar ar á panya. Qui samilyë sa nó, á cila i folder yantien sa.

Á mapa i emmar AI et i nossëo nómelion mir i nótamolya. MIT Amigo úva anta lavë etya carmain ar emmain AI. [AI · MCP](../../docs/ai-integration.md)

### Á varya ar á anta

Á pusta i lindë ar á cila `Ilya · Lindë` ar `Ilya · Mix` mi `Parma → Á mentë láma…`. Á varya ve MP3, WAV, FLAC hya Ogg i exi polir lasta pen Amigo.

Mi Score á cila tyalma channel cenien i A4 lassi. Á cila Á panya ve landë ar appa Á varya PDF… varyan ilyë lassi i cilina parto ve vector PDF. I cenië yuhta 4/4 time signature ar 1/16 nota grid.

[Tehtar](../../docs/playing.md#pc-키보드-연주) · [Note editor](../../docs/playing.md#타임라인-탐색) · [Quettar](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Á palpa piano, tompor, bass guitar hya flute. I nóme cala ar i essë i ómava tulë or sa. Cárala vinya tyalma á tecë nómeli palpien amba i emmelya. Tyalala á harya i tecil mi i nasta vistien.

![C2 cala írë palpalyë i tompo](../../docs/screenshots/instrument-drums.png)

### Á tecë tompor et i palantír

1. Á yanta i nótamo ar i palantír mi i imya net. Á carë `Mitta → Á láva limië` mi Musician, á palpa `Á limya Musician` mi i palantír ar á cila i nótamo. Apa i yanta i hlón tulë et i nótamo.
2. Á cila `Á limya · Má` mi nótamo er qui i nóti mi atta carmar nar imya.
3. Á cila i palantír mi `Mitta → Á vista nómë…`. Á panya `Á linda →` na i tië Studio Kit ar á cila `Á yuhta`.
4. Á panta «Tambor» mi i palantír ar á palpa «● Á mapa» mi `Lindë` Musician. I minya palpa yesta i tecië.

Mi nótamo Instrument panta mi i browser yesta. I tyalmar i cárilyë varyar tassë.

### [Lindalë as málor yo phone](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#learn-4)

Yando írë i PC lavë i limyalë, i palmar úar arwa lavalë i yessessë. I cilmë immo cilë i minya tië antaina. Quanta lavalë lava yando vistië cendion ar pustië ilyë tieron.

Á limya Amigo Instrument ar á lavë er tië. I phone-ssë á panta «Cuinë palmar», á nirë cell ar tá á sahta i fader. I PC-ssë á cena qui er i tië tana ahya. Írë ata limyal, á ata cena i pantië. Á anta lavalë en ilya vinya carman.

[Tamma](../../docs/playing.md#터치-악기) · [Mitta](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Á mapa [Parallax Postcard](../../samples/modules/parallax-postcard.amm) ar á panta sa as i tasar folder. I ómar calar írë vanyar ter i enta tixë. Polilyë lasta AMM ar yando MIDI, MOD, XM, S3M ar IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Á cena i tyalë · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Á cena i tyalë · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Á panta playlist mi Amigo Player ar yanta lindeli. Á tucë tier mi i merina randa ar varya ve AML. Playlist as relative paths ten, á hepa folder randa ar yanta AMM files ar ilyë yantainë AMI hostar. Qui auto-play auta lindë, á panya tehta or warning cenien i talma.

Á palpa + mi i tetemë yantien lindeli. Á cila «Ata linda ilyë» hya «Á vista» ar á varya i tetemë et i menu. Pantala AML vistalyë i tetemë sí ar yestalyë i minya lindë.

Mi nótamo á palpa i forya tasar. Mi Android á harya i tasar «Á panta lindë». → `Varya lindeli…`

Mi Android i lindë lelya yando írë holtalyë i cennas. Polilyë turë sa et i cennas holtaina. Á holta Player mi Recents pustien sa.

## Á lasta i tengwi lindelion

Ilya AMM file samë ilyë tyalmar. Er file farya lastien mi Player hya vistien i lindë mi Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Mi sina Yesta lindë banjo ar anga tompor quetir ar nanquetir. Á henta i quettar mi English ar Korean.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Á lelya lómissë i falas ara, as i núra óma ar synth lammar sina city pop lindëo.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Clarinet linda or piano waltz. I quettar calar, er óma lúmessë.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Á lasta celesta ar i taltainë lingar mi sina lilta et The Nutcracker. Quettar tulir as ilya ranta.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Oboe linda i héra lírë as nandë. I attëa metta samë 25 tiër.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — I synth nanquetë i núra óman imbi i palpi.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Organ ar stereo pad ólamir, organ mi i milyë palpi.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Á lasta 70 tyalmar er er. I essi nar mi i quettar i lindëo.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58 lúmessë i minya óma orta mussë.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31 lúmessë i tambor quilda ná. I núra óma ar i lië lindar.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Mi i minyë 8 lestar i guitar ar i nyelli tyalir er apa er.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Á varya sina AML ar i 3 lindar ara sa or i lambë mi er folder.

[Lindelion etyelar ar hanyar yúmava](../../MUSIC.md)

## Manë files varyuvan?

| Parma | Manna             | Á varya as sa                                                |
|-------|-------------------|--------------------------------------------------------------|
| AMM   | Lindë vistala     | Qui yantielyë etya tyalmar, á varya i AMI téva.              |
| AMI   | Hosta tyalmaron   | Á hepa i imyar tier imbë lindë ar hosta tyalmaron.           |
| AML   | Tetemë lindelion  | I tetemë varya er tier. Á varya yando i files lindelion.     |
| AMR   | Quentalë vistaron | Á panya sa ara i AMM i samë i imya essë entulien i quentalë. |

> Qui i quentalë úmaurë ná, polilyë hehta er i AMR. Polilyë en tyalë ar vista i lindë mi AMM.

Mentien er file as etya tyalmar á cila `Parma → Á varya copy ó lámar…`.

## Mausta

- Qui lá hlarilyë, á palpa et i nóme tecien ar á tyalë enqua. Á tyalë Carma · Immo mi Láma → Ettele. Á cena mi sina randa Master or i henna, Quildë ilyë mi 00 Song commands, i channelwa Mute·Solo ar i audio output i computerwa.
- Mi file manager á panta AMM file hya cila Amigo Player ve sharing metta. Qui i app lá ná mi i list, á yuhta i playerwa folder button. Qui AML playlist tana warning, á himya sa ar lavë i lindë folder ter Á yanta lindeli…. Tyalië lelya yando írë holtalyë i henna. Polilyë pusta lúmen hya auta ter media card mi notifications. I buttons polir vista deviceollo.
- Enquerien vista á palpa Ctrl+Z hya á cila lúmë mi `Vista → Edit history`.
- Qui GitHub tana er i nyarië i lindëo hya i emmo, á palpa Download.

## Á ista mi i browser

- [Parma](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=qya) — Á cena i carma vistien as emmar tyalëo.
- [Lindalë](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=qya) — Á hilya 8 yúrar lépion et tyalë amba varyalë i lindëo.
- [Á saca tyalmar](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Á saca i hlón merilyë ar á mapa hosta tyalmaron AMI.

Lá yanwë, á et-tuca [Ilya ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) ar á panta `index.html`, `tutorial.html` ar `instruments.html` et `docs/guide` mi i browser. Á hepa i nostalë i folderon tyalien i emmar ar i lindeli tyastava.

[Hanyar nurtalëo](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Carië ar carmar](../../README.dev.md)
