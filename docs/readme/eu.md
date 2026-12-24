# Amigo Suite · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Hizkuntza guztiak](../../docs/readme/README.md) · **Euskara**

Jo bateria telefonoan eta gehitu melodia bat ordenagailuko teklatuarekin. Zure lehen abestia sor dezakezu, baita musika-tresnarik gabe ere.

Hainbat musika-tresnak soinu-lagin berak partekatzen dituzten AMI eta AMM fitxategiak irekitzeko, erabili 0.2.0 bertsioa edo berriagoa. Pantaila-argazki batzuk 0.1.4 bertsioan egin ziren.

[Deskargatu instalazio-fitxategiak](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Zure lehen emanaldia grabatzea](#first-take) · [Jotzea eta editatzea](../../docs/playing.md) · [Pantaila-argazkiak plataformaren arabera](../../docs/screenshots/README.md)

[Erabiltzailearen gida](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu) · [Tutoriala](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=eu) · [Bilatu musika-tresnak](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Pribatutasun-politika](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Kodearen lizentzia](../../LICENSE) · [Musika eta musika-tresnak erabiltzeko baldintzak](../../MUSIC.md) · [Letra-tipoei buruzko oharrak](../../assets/Korean-font-LICENSE.txt)

## Zein aplikazio ireki behar dut?

- [Amigo Musician](#musician) — Sortu musika-tresnak eta gehitu akonpainamendua melodiari.
- [Amigo Instrument](#instrument) — Jo pianoa edo bateria telefonoan.
- [Amigo Player](#player) — Entzun abestiak eta sortu erreprodukzio-zerrendak.

## Instalazioa

Ordenagailurako paketeak hiru aplikazioak dakartza. Androiden, Instrument eta Player bereiz agertzen dira.

- **Windows 10/11** — Instalatu 64 biteko MSI paketea eta abiarazi aplikazioak Hasi menutik. Bertsio eramangarria abiarazi aurretik, erauzi ZIP fitxategiaren eduki osoa.
- **Linux** — Ubuntun, erabili PPA edo DEB paketea. Ireki Flatpak paketea software-kudeatzailearekin.
- **Android 8+** — Ireki APK fitxategia deskargen karpetan instalatzeko.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — PPA ofizialaren bidez hiru aplikazioak batera instala ditzakezu. Alfa bertsioak ere eskaintzen ditu.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

`add-apt-repository` komandoa ez badago erabilgarri, exekutatu lehenik `sudo apt update` eta ondoren `sudo apt install software-properties-common`.

Abiarazi aplikazioak aplikazioen menutik. Aurrerantzean, erabili Ubunturen software-eguneratzailea eta egiaztatu instalatutako bertsioa eta bertsio hautagaia `apt policy amigo-suite` komandoarekin.

### Linuxen aplikazio bakarra erabiltzea · AppImage x86_64

Gorde nahi duzun aplikazioaren AppImage fitxategia, eman exekutatzeko baimena eta egin klik bikoitza gainean. Aplikazioen menuan eta fitxategi-kudeatzaileko «Ireki honekin» zerrendan gehitzeko, egokitu fitxategiaren izena eta exekutatu komando hauek deskargen karpetan.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Komando berarekin ken ditzakezu sarrerak. Elkarrizketa-koadrorik agertzen ez bada, erabili `--integrate` gehitzeko eta `--unintegrate` kentzeko. Fitxategia lekuz aldatzen edo ordezkatzen baduzu, erregistratu berriro. [FUSE gabe abiaraztea](../../README.dev.md#linux-appimage)

## Interfazearen hizkuntza aldatzea

Hasieran sistemaren hizkuntza erabiltzen da. Aplikazio bakoitzean egindako aldaketa berehala aplikatzen da eta berriro irekitzean ere mantentzen da. Hautatu lehen aukera hautapen automatikora itzultzeko.

- **Amigo Musician** — `Ezarpenak → Hizkuntza / Language`
- **Amigo Player** — Ordenagailuan, egin eskuineko klik. Androiden, eduki irekitzeko botoia sakatuta. → `Hizkuntza / Language`
- **Amigo Instrument** — Aukeratu hizkuntza tresnategiaren goialdean.

Abestien izenburuak, letrak eta tresnei zuk emandako izenak ez dira aldatzen. Mezu batzuk ingelesez edo koreeraz agertzen dira. Quenyarako itzulpena esperimentala da.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Grabatu txalo bat eta jo haren soinua teklatuan. Pianoa eta bateria kanal desberdinetan grabatuz gero, bateria berriro jo edo haren bolumena alda dezakezu pianoa aldatu gabe.

[ACE Music](https://acemusic.ai) · [Abestiak eta esaldi musikalak adimen artifizialarekin sortzea](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Ikusi emanaldiaren bideoa · Jingle Bells (1:03)">
  </picture>
</a>

[Ikusi emanaldiaren bideoa · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Zure lehen emanaldia grabatzea

[First Light · AMM](../../examples/first-light.amm) · [Tutoriala](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=eu)

1. **Ireki praktikatzeko abestia** — Deskargatu goiko First Light abestia, musika-tresna barne duena. Aukeratu first-light.amm fitxategia Fitxategia → Ireki abestia… atalean Melody kanala eta Bell keys tresna kargatzeko.
2. **Entzun hiru nota aurrez** — Tresna moduan, hautatu Bell keys eta egiaztatu Q=C4. Sakatu eta askatu Q, E eta T teklak hurrenez hurren. Begiratu uhin-formako erreprodukzio-kurtsoreari eta egiaztatu C4, E4 eta G4 teklatuan.
3. **Gehitu jotzeko kanal bat** — Jo moduan, sakatu + Kanala kanalen zerrendan. Hautatu kanal berria eta egiaztatu tresnaren eremuan Bell keys agertzen dela. Bi kanalek tinbre bera erabiltzen dute eta kanal berriak ez du oraindik notarik.
4. **Grabatu lehen notatik hasita** — Hautatu kanal berria, ezarri 0 hasierako pultsu gisa eta aktibatu Kuantizatu grabatzean. ● Grabatu sakatzean, aplikazioa lehen notaren zain geratzen da. Jo Q, E eta T pultsu bateko tartearekin eta sakatu ■ Gelditu. Hiru bloke geratzen dira.
5. **Mugitu blokea eta aldatu iraupena** — Editatu moduko ikuspegi horizontalean, arrastatu G4 blokearen erdialdea pultsu erdi eskuinera, 2.5 pultsuan hasteko. Arrastatu eskuineko ertza notak pultsu bat iraun arte. Sakatu Ctrl+Z eta gero Ctrl+Y iraupen-aldaketa desegin eta berriro egiteko.
6. **Gorde zure grabaketa** — Aukeratu Fitxategia → Gorde honela…, sartu my-first-take.amm eta gorde. Adibide honetan musika-tresna abestiaren fitxategian txertatuta dago. Mantendu abestia irekita edizio-historia gorde arte.
7. **Gorde edizio-historiaren adarra** — Proiektu bera irekita duzula, hautatu Fitxategia → Historia · Gorde…. Gorde historia my-first-take.amr izenarekin sortu berri duzun abestiaren ondoan. AMM fitxategiak abestia dauka eta AMR fitxategiak edizio-egoera batetik bestera joateko historia gordetzen du.
8. **Esportatu lehen lau pultsuak WAV formatuan** — Aukeratu Fitxategia → Esportatu audioa…. Hautatu WAV, estereoa eta Hautapena, eta idatzi 0 hasieran eta 4 amaieran. Aukeratu Nahasketa osoa eta sakatu Esportatu… fitxategia my-first-take.wav izenarekin gordetzeko.

### Lau konpasetik abiatuta konposatzea eta moldatzea

`Fitxategia → Abesti berria` · Studio Kit / Studio Piano

1. Erreprodukzioa geldituta dagoela, sakatu F8 eta ireki `Konposatu`. Studio Kit tresnan, zatitu konpas bat 16 urratsetan. Jarri C2 1., 5., 9. eta 13. urratsetan eta D2 5. eta 13. urratsetan. Kopiatu konpasa beste hiru aldiz.
2. Studio Piano tresnan, sartu C · G · Am · F, akorde bakoitzari lau pultsu emanez, eta probatu arpegio gisa jotzen. Melodiarekin bat datozen akordeak ere iradoki diezazkizuke aplikazioak.
3. Moldaketan, lotutako esaldi musikalak batera aldatzen dira. Azkena bakarrik aldatzeko, arrastatu Ctrl sakatuta daukazula kopia independentea sortzeko.
4. Lotu gainjartzen diren audio-klipak bat pixkanaka isilduz eta bestea indartuz. Gailu bereko hainbat sarrera bereiz graba ditzakezu, eta bakoitzerako nahi duzun hartualdia aukeratu.
5. Sortu soinuak sintesi analogikoarekin, FM sintesiarekin edo uhin-taulen bidez. Aukeratu hamar kurbetako bat tinbrea edo bolumena nola aldatzen den zehazteko.
6. Kanal nagusian, aztertu abesti osoaren ozentasun integratua eta benetako gailurra, eta alderatu emaitzak jatorrizko abestiarenekin.

[Konposatu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#studio-1) · [Moldaketa](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#studio-2) · [Sintetizadorea](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#studio-3)

### Tresna · Nahasgailua

Ireki AMI, SF2 edo SF3 fitxategi bat Inportatu tresnak… aukeraren bidez, markatu nahi dituzun aurrezarpenak eta sakatu Hautatua · Gehitu. Hemen ere erauz ditzakezu tracker fitxategietako musika-tresnak. Hautatu sortu dituzun soinuak Esportatu bankua… atalean eta gorde AMI formatuan.

Aktibatu konpresorea baxuan eta hautatu bonboaren kanala albo-katearen iturri gisa, baxuaren berezko seinalearen ordez. Jaitsi atalasea baxuaren bolumena bonboa jotzean bakarrik apur bat jaitsi arte. Hurrengo pultsuan baxua oraindik baxuegi entzuten bada, laburtu askatze-denbora.

### [Konpasa eta abiapuntua](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-1)

Metronomoaren lehen markak pultsu indartsua adierazten du. Erreprodukzioa geldituta ere, klikak entzuten dira. Grabazioa zain dagoenean, lehen nota jo bezain laster hasten da berriro kontaketa.

«Jo» atalean, aukeratu 4/4 eta aktibatu metronomoa. Zenbatu lau klik eta aldatu 6/8 konpasera. 6/8 konpasean, bi beltz puntudunek konpas bat osatzen dute. Egiaztatu lehen marka eta klik zorrotza berriro batera agertzen direla.

### [Eszenak eta klipak](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-2)

«Zuzenean» ataleko taulan, errenkada bakoitza eszena bat da eta zutabe bakoitza kanal bat. Gelaxkek jatorrizko abestiaren zatiei egiten diete erreferentzia. Eszenaz aldatzean, gelaxka hutsak dagokion kanala geldiarazten du.

Gelditu hainbat konpas dituen abesti bat. «Zuzenean» atalean, sakatu «Proposatu eszenak», begiratu emaitza eta sakatu «Aplikatu proposamena». Gelaxka huts bat betetzeko, erabili «Bete automatikoki» eta ezarri hasierako pultsua eta iraupena. Abiarazi lehen errenkada eta programatu bigarrena hurrengo konpaserako. Konpasa hastean, erreprodukzioaren adierazlea beste errenkadara igaroko da. Gelaxka bakarra sakatuz gero, dagokion kanala baino ez da aldatzen.

### [Emanalditik moldaketara](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-3)

«Grabatu emanaldia» aukerak benetan gauzatu diren trantsizioak erregistratzen ditu. «Gehitu moldaketari» aukerak notak eta bolumenaren eta panoramaren kontrolak eransten ditu abestiaren amaieran. Erreberberazioa eta gainjarritako soinuak desberdinak izan daitezke.

Aktibatu «Grabatu emanaldia» eta jo bi eszena jarraian. Jaitsi graduatzailea eta igo berriro. Sakatu «Gelditu dena» eta, ondoren, «Gehitu moldaketari». Entzun gehitutako konpasak, desegin eragiketa urrats bakarrean eta sakatu «Berregin». Abestia ixtean, moldaketari gehitu ez dizkiozun emanaldiak galduko dira.

### [Jokoaren musikako trantsizioak](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-5)

Intentsitatearen arabera, kanalak entzuten hasten dira edo isildu egiten dira. Hurrengo eszena eta errepikapen kopurua zehaztu eta baldintza aktibatuz gero, intentsitateak erabakitzen du eszenaren amaieran zer bide hartu.

Aktibatu «Jokoaren egoera» eta ezarri bateriaren atalasea 0.7 balioan. Igo intentsitatea 0.6tik 0.7ra. Ezarri trantsizioaren iraupena 2 pultsutan eta konparatu hamar kurbetako bi, Linear eta Ease. «Potentzia konstantea» aktibatuta, entzun bolumena trantsizioaren erdian eta egiaztatu gailurrak. Sakatu ✦ esaldi labur bat behin bakarrik jotzeko atzeko musikaren gainean. Ohiko erreproduzigailuan, moldaketa lehenetsia entzungo duzu.

[Joko-motorretik denbora errealean kontrolatu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Ahotsaren afinazioa editatu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-6)

«Ahotsa» atalean, inportatu bakarlari baten ahotsa eta egin analisi automatikoa. Benetako tonuaren lerroa eta helburuko noten blokeak agertuko dira. 50 ms baino laburragoak diren notak eta ziurtasunez detektatu ez direnak baztertu egiten dira.

Hautatu tonalitatea automatikoki eta sakatu «Zuzenketa automatikoa». Arrastatu blokeak gora edo behera, eta doitu zuzenketaren indarra eta trantsizio-denbora. Vibratoaren balioa 100% denean, jatorrizko bibrazioa mantentzen da. Konparatu jatorrizko ahotsa eta zuzendutakoa, eta gehitu zuzendutakoa kanal berri bati. «Bihurtu nota» erabiliz gero, hautatutako instrumentuak helburuko notak joko ditu uneko pultsutik aurrera.

### [Atalak bereizi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-7)

HPSS metodoak perkusio-soinuak eta soinu iraunkorrak bereizten ditu. Ez du ahotsa bakarrik isolatzen. ACE-Step Base tresnak lokalean instalatutako eredua erabiltzen du hautatutako atala estimatzeko.

Inportatu gehienez 10 minutuko abesti bat eta entzun HPSS bidez lortutako emaitzak banan-banan. Eredua baduzu, bereizi bateria bakarrik eta konparatu pasarte bera. Emaitza ahula bada, irakurri abisua. Jatorrizko soinuaren zatiak nahas daitezke edo notak falta daitezke. Gehitu behar dituzun atalak soilik kanal berriei. Modu lehenetsiak jatorrizko denborak eta irudi estereoa gordetzen ditu. AAren seinalea ahulegia bada, seinalea soilik aztertuta sortutako HPSS aukerak bereiz agertzen dira bateriarako eta baxurako. Hautatu ACE-Step bakarrik modeloaren emaitza entzuteko.

### [Liburutegia eta partekatzea](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-8)

Erregistratu karpeta bat «Nire fitxategiak» atalean, zuzenean karpeta horretan dauden AMI, AMM eta AML fitxategiak bilatzeko. Deskarga ofizialetan, estekatutako fitxategiak ere deskargatzen dira eta tamaina eta SHA-256 laburpena egiaztatzen dira.

GitHub zerrendan, egiaztatu Disco Shark abestiaren jatorria eta erabilera-baldintzak, eta deskargatu abestia. ArcadeBand ere deskargatuko da. Erabili «Gorde honela» beste izen batekin gordetako kopia editatzeko. Jarri partekatu nahi dituzun fitxategiak eta estekatutakoak karpeta berean. Egiaztatu instrumentuak eta letrak banatzeko baimena ere baduzula, eta adierazi jatorria eta baldintzak. «Sortu karpeta partekatua…» aukerak tokiko kopiak baino ez ditu egiten. Ez du ezer igotzen.

<a name="ai"></a>

### Abestiak eta esaldi musikalak adimen artifizialarekin sortzea

Ordenagailuan, ireki `AI → Instalazioa eta konexioa…`. Integrazio-funtzioak bakarrik datoz aplikazioarekin. Eredurik eta kanpoko tresnarik gabe ere graba, edita eta erreproduzi dezakezu.

[ACE Music](https://acemusic.ai) V1 Flash — Instalatu [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) komando-lerroko interfazea pieza instrumental bat sortzeko edo atalak editatzeko. Irakurri [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE) lizentziaren 5. artikulua eta A eranskina. Onartu baldintzak eta deskarga, eta sakatu lehenik `Instalatu Flash gailu honetan` eta ondoren `Hasi edo konektatu`.

**Lego** — Melodia bat gehitzeko edo pasarte bat aldatzeko, begiratu [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) proiektuaren eta [oinarrizko eredua](https://huggingface.co/ACE-Music/acestep-v15-base) izeneko ereduaren erabilera-baldintzak. Aukeratu kalkulu-gailua eta instalazio-kokalekua, onartu baldintzak eta hasi instalazioa. Lehendik duzun ingurune bat lotzeko, hautatu haren karpeta.

Ereduak iturri ofizialetatik zuzenean deskargatzen dira zure gailura. Amigoren MIT lizentzia ez zaie aplikatzen kanpoko tresnei eta ereduei. [AI · MCP](../../docs/ai-integration.md)

### Gordetzea eta partekatzea

Gelditu erreprodukzioa eta aukeratu `Dena · Abestia` eta `Nahasketa osoa` `Fitxategia → Esportatu audioa…` menuan. Gorde abestia MP3, WAV, FLAC edo Ogg formatuan Amigo gabe entzuteko.

Partitura moduan, hautatu musika-tresnaren kanala A4 orrien aurrebista ikusteko. Aukeratu Doitu zabalerara eta sakatu Gorde PDF… hautatutako atalaren orri guztiak PDF bektorial gisa gordetzeko. Partiturak 4/4 konpasa eta kortxeaerdien sareta (1/16) erabiltzen ditu.

[Teklak](../../docs/playing.md#pc-키보드-연주) · [Nota-editorea](../../docs/playing.md#타임라인-탐색) · [Hitzak](../../docs/playing.md#곡-정보와-가사) · [Nahasgailua](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Pianoa, bateria, baxu elektrikoa edo flauta ukitzean, ukitutako eremua argitu eta notaren izena agertzen da goian. Tresna berri bat sortzean, marraztu ukipen-eremuak zure argazki batean. Jotzen ari zarela editatzeko, eduki izkinako arkatza sakatuta.

![C2 agertzen da bateria ukitzean](../../docs/screenshots/instrument-drums.png)

### Bateria telefonoarekin grabatzea

1. Konektatu ordenagailua eta telefonoa sare berera. Aktibatu `Sarrerak → Onartu konexioak` Musician aplikazioan, sakatu `Lotu Musician-ekin` telefonoan eta hautatu ordenagailua. Konektatutakoan, soinua ordenagailutik entzungo da.
2. Sakatu `Konektatu · Ados` ordenagailuan bi gailuetako berrespen-zenbakiak bat badatoz soilik.
3. Aukeratu telefonoa `Sarrerak → Editatu eremua…` atalean. Hautatu Studio Kit kanala `Helburua` eremuan eta sakatu `Aplikatu`.
4. Ireki bateria telefonoan eta sakatu grabatzeko botoia Musician-en `Jo` moduan. Grabazioa lehen kolpearekin hasten da.

Ordenagailuan, Instrument arakatzaile lehenetsian irekitzen da. Zuk sortutako tresnak arakatzaile horretan gordetzen dira.

### [Mugikorrarekin taldean jo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#learn-4)

Ordenagailuan konexioa onartu arren, padak kontrolatzeko baimena desgaituta dago lehenespenez. Hautaketa automatikoak esleitutako lehen kanala hartzen du. Baimen osoak eszenaz aldatzeko eta dena gelditzeko aukera ere ematen du.

Konektatu Amigo Instrument eta eman kanal bakarra kontrolatzeko baimena. Mugikorrean, ireki «Zuzeneko padak», sakatu gelaxka bat eta mugitu graduatzailea. Egiaztatu ordenagailuan kanal hori bakarrik aldatzen dela. Berriro konektatutakoan, egiaztatu antolamendua eta esleitu berriro baimenak gailu berri bakoitzari.

[Tresna](../../docs/playing.md#터치-악기) · [Sarrerak](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Deskargatu [Parallax Postcard](../../samples/modules/parallax-postcard.amm) eta ireki pieza karpetaren botoiarekin. Notak erdiko marra zeharkatzean argitzen dira. AMM fitxategiez gain, MIDI, MOD, XM, S3M eta IT fitxategiak ere entzun ditzakezu.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Ikusi emanaldiaren bideoa · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Ikusi emanaldiaren bideoa · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Ireki erreprodukzio-zerrenda Amigo Player aplikazioan eta gehitu abestiak. Arrastatu errenkadak nahi duzun ordenan jartzeko eta gorde zerrenda AML gisa. Zerrendak bide erlatiboak baditu, mantendu karpeta-egitura eta bidali zerrenda AMM fitxategiekin eta lotutako AMI bildumekin batera. Erreprodukzio automatikoak abesti bat saltatzen badu, jarri saguaren erakuslea abisuaren ikonoaren gainean arrazoia ikusteko.

Gehitu abestiak zerrendara + botoiarekin eta aktibatu errepikapena edo ausazko erreprodukzioa. Menutik gorde dezakezu zerrenda. AML fitxategi bat irekitzean, uneko zerrenda ordezten da eta lehen abestia erreproduzitzen hasten da.

Ordenagailuan, egin eskuineko klik. Androiden, eduki irekitzeko botoia sakatuta. → `Gorde zerrenda…`

Androiden, musikak jotzen jarraitzen du pantaila blokeatuta ere. Kontrolatu erreprodukzioa blokeo-pantailatik eta itxi Player azken aplikazioen zerrendan irteteko.

## Entzun adibideko abestiak

AMM fitxategi bakoitzak bere tresnak dakartza. Fitxategi bakarra behar duzu Player-en entzuteko edo Musician-en editatzeko.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Banjoak eta altzairuzko danborrek elkarri erantzuten diote gabon-kanta honetan. Jarraitu letra ingelesez eta koreeraz.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Egin gaueko ibilaldia itsasertzetik, city pop doinu honen baxua eta sintetizadoreak lagun.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Klarineteak pianoaren balsaren gainean abesten du. Letra silabaz silaba argitzen da.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Entzun Intxaur-hauskailua balleteko dantza honen zelesta eta harien pizzicatoa. Azalpenak musika-esaldi bakoitzarekin agertuko dira.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Oboeak gaia jotzen du harparen laguntzaz. Arakatu bigarren ekitaldiko eszenaren 25 kanalak.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Sintetizadore batek baxuaren lerro sinkopatuari erantzuten dio.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Organoak kontradenboran jotzen du pad estereo baten gainean.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Entzun 70 musika-tresna banan-banan. Izenak letran agertzen dira.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — 0:58an melodia nagusiaren tonua leunki igotzen da.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — 1:31n bonboa isildu eta baxua eta abesbatza geratzen dira.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Gitarra eta kanpaiak txandaka entzuten dira lehen zortzi konpasetan.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Gorde erreprodukzio-zerrenda hau eta gaineko hiru abestiak karpeta berean.

[Abesti bakoitzaren iturriak eta erabilera-baldintzak](../../MUSIC.md)

## Zein fitxategi gorde behar ditut?

| Fitxategia | Zertarako              | Zer gorde harekin batera                                                        |
|------------|------------------------|---------------------------------------------------------------------------------|
| AMM        | Editatzeko abestia     | Kanpoko musika-tresnak lotu badituzu, dagokien AMI fitxategia behar duzu.       |
| AMI        | Musika-tresnen bilduma | Mantendu abestiaren eta musika-tresnen bildumaren arteko bide erlatiboak.       |
| AML        | Erreprodukzio-zerrenda | Zerrendak abestien bideak bakarrik ditu. Musika-fitxategiak ere behar dituzu.   |
| AMR        | Edizio-historia        | Jarri fitxategia izen bereko AMM fitxategiaren ondoan historia berreskuratzeko. |

> Edizio-historia behar ez baduzu, AMR fitxategia bakarrik ezaba dezakezu. AMM fitxategian gordetako abestia erreproduzitzen eta editatzen jarraitu ahal izango duzu.

Abestia kanpoko musika-tresnekin batera fitxategi bakarrean bidaltzeko, hautatu `Fitxategia → Gorde kopia laginak barne…`.

## Laguntza

- Ezer entzuten ez baduzu, egin klik testu-eremutik kanpo eta jo berriro. Saiatu Audioa → Irteera atalean Gailuaren lehenetsia aplikatzen. Egiaztatu hurrenez hurren goiko Bolumen nagusia, 00 Kontrolak ataleko Isildu dena, kanaleko Mututu·Bakarka botoiak eta sistema eragilearen audio-irteerako gailua.
- Fitxategi-kudeatzailean, ireki AMM fitxategia edo aukeratu Amigo Player fitxategia partekatzeko. Aplikazioa zerrendan agertzen ez bada, erabili Player-en karpeta-botoia. AML erreprodukzio-zerrendan abisu bat agertzen bada, eduki zerrenda sakatuta eta eman abestien karpetara sartzeko baimena Lotu musika karpeta… aukeraren bidez. Erreprodukzioak aurrera jarraitzen du pantaila itxita ere. Jakinarazpenetako multimedia-txartelean erreprodukzioa eten edo aplikaziotik irten zaitezke. Botoiak gailuaren arabera alda daitezke.
- Editatzean akatsen bat egin baduzu, desegin aldaketa Ctrl+Z sakatuta edo aukeratu `Editatu → Historia` atalean zein unetara itzuli nahi duzun.
- GitHuben abestiaren edo bideoaren informazioa soilik agertzen bada, sakatu deskargatzeko botoia.

## Arakatzailean ikastea

- [Erabiltzailearen gida](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=eu) — Arakatu editorea emanaldien bideoak ikusten dituzun bitartean.
- [Tutoriala](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=eu) — Jarraitu animazioaren 8 urratsei, lehen tekla sakatzetik abestia gordetzeraino.
- [Bilatu musika-tresnak](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Bilatu nahi duzun tinbrea eta deskargatu AMI musika-tresnen bilduma.

Materiala Internetik gabe ikusteko, deskonprimitu [Biltegi osoa ZIP formatuan](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) eta ireki `docs/guide` karpetako `index.html`, `tutorial.html` eta `instruments.html` arakatzailean. Mantendu karpeten egitura bideoek eta ariketarako piezek funtziona dezaten.

[Pribatutasun-politika](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Garapena eta konpilazioa](../../README.dev.md)
