# Amigo-forritin · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Öll tungumál](../../docs/readme/README.md) · **Íslenska**

Spilaðu á trommur í símanum og bættu við laglínu með lyklaborði tölvunnar. Þú getur samið fyrsta lagið þitt jafnvel þótt þú eigir ekkert hljóðfæri.

Ef fleiri en eitt hljóðfæri nota sömu hljóðsýnin í AMI- eða AMM-skrá skaltu opna hana í útgáfu 0.2.0 eða nýrri. Sumar skjámyndir voru teknar í útgáfu 0.1.4.

[Sækja uppsetningarskrár](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Taka upp fyrsta flutninginn](#first-take) · [Hljóðfæraleikur og breytingar](../../docs/playing.md) · [Skjámyndir eftir stýrikerfum](../../docs/screenshots/README.md)

[Notendahandbók](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is) · [Kennsluefni](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=is) · [Leita að hljóðfærum](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Persónuverndarstefna](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Leyfi fyrir frumkóða](../../LICENSE) · [Notkunarskilmálar tónlistar og hljóðfæra](../../MUSIC.md) · [Upplýsingar um leturgerðir](../../assets/Korean-font-LICENSE.txt)

## Hvaða forrit á ég að opna?

- [Amigo Musician](#musician) — Búðu til hljóðfæri og bættu undirleik við laglínuna.
- [Amigo Instrument](#instrument) — Spilaðu á píanó eða trommur í símanum.
- [Amigo Player](#player) — Hlustaðu á lög og búðu til spilunarlista.

## Uppsetning

Uppsetningarpakkinn fyrir tölvur inniheldur öll þrjú forritin. Í Android birtast Instrument og Player hvort fyrir sig.

- **Windows 10/11** — Settu upp 64 bita MSI-pakkann og ræstu forritin úr upphafsvalmyndinni. Ef þú notar færanlegu útgáfuna skaltu afþjappa öllu innihaldi ZIP-skrárinnar áður en þú ræsir hana.
- **Linux** — Í Ubuntu geturðu notað PPA-safnið eða DEB-pakkann. Opnaðu Flatpak-pakkann í hugbúnaðarstjóranum.
- **Android 8+** — Opnaðu APK-skrána í möppunni með sóttum skrám til að setja hana upp.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Þú getur sett öll þrjú forritin upp í einu úr opinbera PPA-safninu. Þar eru líka alfaútgáfur.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Ef skipunin `add-apt-repository` finnst ekki skaltu fyrst keyra `sudo apt update` og síðan `sudo apt install software-properties-common`.

Ræstu forritin úr forritavalmyndinni. Notaðu síðan uppfærslustjóra Ubuntu til að uppfæra þau. Með `apt policy amigo-suite` sérðu bæði uppsettu útgáfuna og þá sem er í boði til uppsetningar.

### Nota eitt forrit í Linux · AppImage x86_64

Vistaðu AppImage-skrá forritsins sem þú vilt nota, veittu leyfi til að keyra hana og tvísmelltu á hana. Til að bæta forritinu við forritavalmyndina og listann „Opna með“ í skráastjóranum skaltu laga skráarheitið að þinni skrá og keyra þessar skipanir í möppunni með sóttum skrám.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Þú getur fjarlægt færslurnar með sömu skipun. Ef enginn gluggi birtist skaltu nota `--integrate` til að bæta þeim við og `--unintegrate` til að fjarlægja þær. Skráðu skrána aftur ef þú færir hana eða skiptir henni út. [Keyra án FUSE](../../README.dev.md#linux-appimage)

## Breyta tungumáli viðmótsins

Í fyrstu er tungumál kerfisins notað. Breyting á tungumáli hvers forrits tekur strax gildi og helst næst þegar þú ræsir það. Veldu fyrsta atriðið til að fara aftur í sjálfvirkt val.

- **Amigo Musician** — `Stillingar → Tungumál / Language`
- **Amigo Player** — Hægrismelltu í tölvunni. Í Android skaltu halda opnunarhnappinum inni. → `Tungumál / Language`
- **Amigo Instrument** — Veldu tungumál efst í hljóðfærasafninu.

Lagaheiti, söngtextar og nöfn sem þú gefur hljóðfærum haldast óbreytt. Sum skilaboð birtast á ensku eða kóresku. Þýðingin á Quenya er á tilraunastigi.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Taktu upp handaklapp og spilaðu hljóðið á klavíatúrnum. Ef þú tekur píanó og trommur upp á aðskildum rásum geturðu spilað trommurnar aftur eða breytt hljóðstyrk þeirra án þess að breyta píanóinu.

[ACE Music](https://acemusic.ai) · [Semja lög og tónhendingar með gervigreind](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Horfa á myndband af flutningnum · Jingle Bells (1:03)">
  </picture>
</a>

[Horfa á myndband af flutningnum · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Taka upp fyrsta flutninginn

[First Light · AMM](../../examples/first-light.amm) · [Kennsluefni](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=is)

1. **Opna æfingalagið** — Sæktu First Light með innbyggðu hljóðfæri hér að ofan. Veldu first-light.amm undir Skrá → Opna lag… til að hlaða inn rásinni Melody og hljóðfærinu Bell keys.
2. **Hlusta á þrjár nótur** — Veldu Bell keys í hamnum Hljóðfæri og athugaðu hvort Q=C4 sé rétt. Ýttu á Q, E og T í röð og slepptu hverjum lykli fyrir sig. Fylgstu með spilunarbendlinum á bylgjuforminu og athugaðu C4, E4 og G4 á klavíatúrnum.
3. **Bæta við rás fyrir flutninginn** — Smelltu á + Rás í rásalistanum í hamnum Flutningur. Veldu nýju rásina og athugaðu hvort Bell keys sé í hljóðfærareitnum. Báðar rásirnar nota sama hljómblæ en enn eru engar nótur á nýju rásinni.
4. **Taka upp frá fyrstu nótu** — Veldu nýju rásina, stilltu upphafsslagið á 0 og kveiktu á Quantize við upptöku. Ýttu á ● Taka upp til að bíða eftir fyrstu nótunni. Spilaðu Q, E og T með einu slagi á milli og ýttu á ■ Stöðva. Þrjár blokkir eru eftir.
5. **Færa blokk og breyta lengd hennar** — Í láréttri sýn í Breyta skaltu draga miðju G4 blokkarinnar hálft slag til hægri svo hún byrji á slagi 2.5. Dragðu hægri brúnina þar til nótan varir í eitt slag. Ýttu á Ctrl+Z og síðan Ctrl+Y til að afturkalla og endurtaka lengdarbreytinguna.
6. **Vista flutninginn** — Veldu Skrá → Vista sem…, sláðu inn my-first-take.amm og vistaðu. Hljóðfærið fylgir með í þessari lagaskrá. Haltu laginu opnu þar til þú hefur vistað breytingaferilinn.
7. **Varðveita grein breytingaferilsins** — Hafðu sama verkefni opið og veldu Skrá → Ferill · Vista…. Vistaðu ferilinn sem my-first-take.amr við hlið lagsins sem þú varst að búa til. AMM-skráin geymir lagið en AMR-skráin geymir ferilinn svo þú getir farið á milli útgáfa lagsins.
8. **Flytja fyrstu fjögur slögin út sem WAV** — Veldu Skrá → Flytja út hljóð…. Veldu WAV, víðóma hljóð og Val, sláðu svo inn 0 sem upphaf og 4 sem lok. Veldu Heildarblanda og smelltu á Flytja út… til að vista my-first-take.wav.

### Tónsmíðar og útsetning sem hefjast á fjórum töktum

`Skrá → Nýtt lag` · Studio Kit / Studio Piano

1. Stöðvaðu spilun, ýttu á F8 og opnaðu `Tónsmíðar`. Skiptu einum takti í 16 skref í Studio Kit. Settu C2 á skref 1, 5, 9 og 13 og D2 á skref 5 og 13. Afritaðu taktinn þrisvar í viðbót.
2. Sláðu inn C · G · Am · F í Studio Piano, fjögur slög á hvern hljóm, og prófaðu að spila þá sem brotna hljóma. Þú getur líka fengið tillögur að hljómum sem passa við laglínuna.
3. Tengdar tónhendingar breytast saman í útsetningunni. Til að breyta aðeins síðustu hendingunni skaltu halda Ctrl inni og draga hana til að búa til sjálfstætt afrit.
4. Láttu hljóðbúta sem skarast renna saman með því að deyfa annan og styrkja hinn. Þú getur tekið upp mörg inntök sama tækis hvert í sínu lagi og valið töku fyrir hvert inntak.
5. Búðu til hljóð með hliðrænni hljóðgervingu, FM eða bylgjutöflum. Veldu einn af tíu ferlum til að móta breytingar á hljómblæ eða hljóðstyrk.
6. Greindu samþættan hljóðstyrk og rauntopp alls lagsins á aðalrásinni og berðu niðurstöðurnar saman við upprunalega lagið.

[Tónsmíðar](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#studio-1) · [Útsetning](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#studio-2) · [Hljóðgervill](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#studio-3)

### Hljóðfæri · Hljóðborð

Opnaðu AMI, SF2 eða SF3 með Flytja inn hljóðfæri…, merktu við þær forstillingar sem þú vilt nota og smelltu á Valið · Bæta við. Hér geturðu líka dregið hljóðfæri út úr tracker-skrám. Veldu eigin hljóð undir Flytja út safn… og vistaðu þau sem AMI.

Kveiktu á þjöppunni á bassarásinni og veldu merki frá bassatrommurásinni í stað eigin merkis sem hliðarmerki. Lækkaðu þröskuldinn þar til bassinn lækkar aðeins þegar slegið er á bassatrommuna. Ef bassinn er enn of lágur við næsta slag skaltu stytta slökunartímann.

### [Takttegund og upphaf](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-1)

Fyrsta merkið á taktmælinum sýnir áhersluslagið. Smellirnir halda áfram þótt spilun sé stöðvuð. Þegar upptaka bíður eftir fyrsta tóninum hefst talningin að nýju um leið og þú spilar hann.

Veldu 4/4 undir „Flutningur“ og kveiktu á taktmælinum. Teldu fjóra smelli og skiptu svo yfir í 6/8. Í 6/8 mynda tvær punkteraðar fjórðungsnótur einn takt. Athugaðu hvort fyrsta merkið og hái smellurinn komi aftur á sama tíma.

### [Senur og bútar](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-2)

Í töflunni undir „Í beinni“ táknar hver lína senu og hver dálkur rás. Reitirnir vísa í kafla úr upprunalega laginu. Auður reitur stöðvar viðkomandi rás þegar skipt er um senu.

Stöðvaðu lag sem er nokkrir taktar að lengd. Veldu „Leggja til senur“ undir „Í beinni“, skoðaðu niðurstöðuna og veldu „Nota tillögu“. Til að fylla auðan reit skaltu velja „Fylla sjálfkrafa út“ og stilla upphafsslag og lengd. Ræstu fyrstu línuna og settu þá næstu í bið fyrir næsta takt. Spilunarmerkið færist milli lína á taktskilunum. Ef þú ýtir á einn reit breytist aðeins sú rás.

### [Frá flutningi til útsetningar](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-3)

„Taka upp flutning“ skráir þau skipti sem verða í raun. „Bæta við útsetningu“ bætir nótum og stýringum fyrir hljóðstyrk og staðsetningu í víðómi við enda lagsins. Ómur og hljóð sem skarast geta hljómað öðruvísi.

Kveiktu á „Taka upp flutning“ og spilaðu tvær senur í röð. Færðu sleðann niður og upp aftur. Veldu „Stöðva allt“ og svo „Bæta við útsetningu“. Hlustaðu á nýju taktana, afturkallaðu viðbótina í einu skrefi og veldu svo „Endurgera“. Þegar þú lokar laginu glatast flutningur sem þú hefur ekki bætt við.

### [Skiptingar í leikjatónlist](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-5)

Rásir koma inn og detta út eftir styrk leiksins. Veldu næstu senu, stilltu fjölda endurtekninga og virkjaðu skilyrðið. Þá ræður styrkurinn því hvaða leið er farin við senuskil.

Kveiktu á „Staða leiks“ og stilltu þröskuld trommanna á 0.7. Hækkaðu styrkinn úr 0.6 í 0.7. Láttu skiptin taka 2 slög og berðu saman Linear og Ease af þeim tíu ferlum sem eru í boði. Veldu „Jafnt afl“, hlustaðu á hljóðstyrkinn þegar skiptin eru hálfnuð og athugaðu toppana. Ýttu á ✦ til að spila stutta hendingu einu sinni yfir bakgrunnstónlistina. Í venjulega spilaranum heyrirðu sjálfgefnu útsetninguna.

[Rauntímastýring í leikjavélinni](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Tónhæð söngs leiðrétt](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-6)

Flyttu inn einsöng undir „Söngur“ og veldu „Sjálfvirk greining“. Þú sérð feril raunverulegrar tónhæðar og kubba sem sýna marknóturnar. Nótum sem eru styttri en 50 ms eða greinast með óvissu er sleppt.

Láttu forritið velja tóntegund sjálfkrafa og ýttu á „Sjálfvirk leiðrétting“. Dragðu kubbana upp eða niður og stilltu styrk leiðréttingar og skiptitíma. Við 100% vibrato helst upprunalegur titringur raddarinnar. Berðu leiðrétta sönginn saman við frumupptökuna og bættu honum við á nýrri rás. Ef þú velur „Breyta í nótur“ spilar valið hljóðfæri marknóturnar frá núverandi slagi.

### [Raddir og hljóðfæri aðskilin](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-7)

HPSS aðskilur sláttarhljóð og viðvarandi tóna. Það einangrar ekki sönginn einan. ACE-Step Base áætlar valinn hluta með líkani sem er uppsett á tölvunni.

Flyttu inn lag sem er í mesta lagi 10 mínútur og hlustaðu á hvorn hluta fyrir sig eftir HPSS. Ef þú ert með líkanið skaltu einangra aðeins trommurnar og bera saman sama kafla. Lestu viðvörunina ef merkið er veikt. Hlutar af upprunalega hljóðinu geta blandast inn í niðurstöðuna eða nótur vantað. Bættu aðeins þeim hlutum sem þú þarft við á nýjum rásum. Sjálfgefin stilling varðveitir tímasetningu og víðómsmynd frumhljóðsins. Ef gervigreindarsmerkið er of veikt birtast sérstakar HPSS-tillögur fyrir trommur og bassa sem byggjast aðeins á merkjagreiningu. Veldu aðeins ACE-Step til að heyra úttak líkansins.

### [Safn og deiling](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-8)

Skráðu möppu undir „Skrárnar mínar“ til að leita að AMI-, AMM- og AML-skrám sem liggja beint í henni. Við opinbert niðurhal eru tengdar skrár einnig sóttar og stærð og SHA-256-gátsumma yfirfarin.

Athugaðu uppruna og notkunarskilmála Disco Shark á GitHub-listanum og sæktu lagið. ArcadeBand fylgir með. Veldu „Vista sem“ og vistaðu lagið undir öðru nafni áður en þú breytir því. Hafðu skrárnar sem þú ætlar að deila og tengdar skrár í sömu möppu. Gakktu úr skugga um að þú megir einnig dreifa hljóðfærum og söngtextum og tilgreindu uppruna og skilmála. „Búa til deilimöppu…“ býr aðeins til afrit á tölvunni og hleður engu upp.

<a name="ai"></a>

### Semja lög og tónhendingar með gervigreind

Opnaðu `AI → Uppsetning og tenging…` í tölvunni. Aðeins tengibúnaðurinn fylgir. Þú getur tekið upp, breytt og spilað án líkana eða utanaðkomandi verkfæra.

[ACE Music](https://acemusic.ai) V1 Flash — Settu upp skipanalínuviðmótið [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) til að semja nýtt hljóðfæraverk eða breyta einstökum röddum. Lestu 5. grein og viðauka A í [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Samþykktu skilmálana og niðurhalið og ýttu svo á `Setja Flash upp á þessu tæki` og síðan á `Ræsa eða tengja`.

**Lego** — Til að bæta við laglínu eða breyta kafla skaltu kynna þér skilmála [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) og skilmálana fyrir [grunnlíkan](https://huggingface.co/ACE-Music/acestep-v15-base). Veldu reiknieiningu og uppsetningarstað, samþykktu skilmálana og byrjaðu uppsetninguna. Þú getur tengt fyrirliggjandi vinnuumhverfi með því að velja möppuna þess.

Líkönin eru sótt beint í tækið frá opinberum dreifingarstöðum. MIT-leyfi Amigo gildir ekki um utanaðkomandi verkfæri og líkön. [AI · MCP](../../docs/ai-integration.md)

### Vista og deila

Stöðvaðu spilun og veldu `Allt · Lag` og `Heildarblanda` undir `Skrá → Flytja út hljóð…`. Vistaðu lagið sem MP3, WAV, FLAC eða Ogg til að hlusta á það án Amigo.

Veldu hljóðfærarás í hamnum Nótnablöð til að forskoða síður í stærðinni A4. Veldu Laga að breidd og smelltu á Vista PDF… til að vista allar síður valinnar raddar sem PDF-skjal með vigurteikningum. Nóturnar birtast í 4/4 takti á grind með sextándapartsnótum (1/16).

[Klavíatur](../../docs/playing.md#pc-키보드-연주) · [Nótnaritill](../../docs/playing.md#타임라인-탐색) · [Texti](../../docs/playing.md#곡-정보와-가사) · [Hljóðborð](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Þegar þú snertir píanóið, trommurnar, bassagítarinn eða flautuna lýsist snertiflöturinn upp og heiti nótunnar birtist efst. Þegar þú býrð til hljóðfæri geturðu teiknað snertisvæði á eigin mynd. Haltu blýantinum í horninu inni meðan þú spilar til að gera breytingar.

![C2 birtist þegar slegið er á trommu](../../docs/screenshots/instrument-drums.png)

### Taka upp trommur með símanum

1. Tengdu tölvuna og símann við sama net. Virkjaðu `Inntök → Leyfa tengingar` í Musician, pikkaðu á `Tengja við Musician` í símanum og veldu tölvuna. Eftir tengingu heyrist hljóðið úr tölvunni.
2. Ýttu aðeins á `Tengja · Í lagi` í tölvunni ef staðfestingarnúmerin á báðum tækjum eru eins.
3. Veldu símann undir `Inntök → Breyta svæði…`. Veldu rásina Studio Kit fyrir `Markmið` og ýttu á `Virkja`.
4. Opnaðu trommusettið í símanum og ýttu á upptökuhnappinn í hamnum `Flutningur` í Musician. Upptakan hefst við fyrsta högg.

Í tölvunni opnast Instrument í sjálfgefna vafranum. Hljóðfæri sem þú býrð til vistast í þeim vafra.

### [Samspil með síma](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#learn-4)

Sjálfgefið er slökkt á heimild til að nota snertifletina þótt þú samþykkir tenginguna í tölvunni. Sjálfvirkt val notar fyrstu rásina sem tækinu var úthlutað. Fullar heimildir leyfa einnig að skipta um senu og stöðva allt.

Tengdu Amigo Instrument og veittu aðeins aðgang að einni rás. Opnaðu „Snertifletir í beinni“ í símanum, ýttu á reit og færðu sleðann. Gakktu úr skugga um að aðeins þessi rás breytist í tölvunni. Athugaðu uppröðunina eftir að þú tengist aftur og stilltu heimildir að nýju fyrir hvert nýtt tæki.

[Hljóðfæri](../../docs/playing.md#터치-악기) · [Inntök](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Sæktu [Parallax Postcard](../../samples/modules/parallax-postcard.amm) og opnaðu lagið með möppuhnappinum. Nóturnar lýsast upp þegar þær fara yfir miðlínuna. Auk AMM geturðu hlustað á MIDI, MOD, XM, S3M og IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Horfa á myndband af flutningnum · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Horfa á myndband af flutningnum · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Opnaðu spilunarlistann í Amigo Player og bættu við lögum. Dragðu línurnar í rétta röð og vistaðu listann sem AML. Ef listinn notar afstæðar slóðir skaltu halda möppuskipaninni óbreyttri og senda listann ásamt AMM-skránum og tengdum AMI-hljóðfærasöfnum. Ef sjálfvirk spilun sleppir lagi skaltu færa músarbendilinn yfir viðvörunartáknið til að sjá hvers vegna.

Bættu lögum á listann með + og kveiktu á endurtekningu eða spilun í handahófsröð. Þú getur vistað listann úr valmyndinni. Þegar þú opnar AML-skrá kemur hún í stað núverandi lista og spilun hefst frá fyrsta lagi.

Hægrismelltu í tölvunni. Í Android skaltu halda opnunarhnappinum inni. → `Vista lista…`

Í Android heldur tónlistin áfram þegar þú læsir skjánum. Stjórnaðu spilun af lásskjánum og lokaðu Player í yfirliti nýlegra forrita til að hætta.

## Hlustaðu á sýnishornin

Öll hljóðfæri fylgja hverri AMM-skrá. Ein skrá nægir til að hlusta í Player eða breyta laginu í Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Banjó og stáltrommur kallast á í þessu jólalagi. Fylgstu með textanum á ensku og kóresku.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Aktu meðfram ströndinni að næturlagi við bassa og hljóðgervla þessa borgarpopplags.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Klarínettan syngur yfir píanóvalsi. Textinn lýsist upp eitt atkvæði í einu.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Hlustaðu á selestu og plokkaða strengi í þessum dansi úr Hnotubrjótnum. Skýringar birtast við hverja hendingu.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Óbóið leikur stefið við undirleik hörpu. Kannaðu allar 25 rásirnar í atriðinu úr öðrum þætti.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Hljóðgervill svarar synkóperaðri bassalínu.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Orgel leikur á veiku slögunum yfir mjúkum hljómum í víðómi.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Hlustaðu á 70 hljóðfæri, eitt í einu. Nöfnin birtast í lagatextanum.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Við 0:58 rennur aðallaglínan upp á við.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Við 1:31 þagnar bassatromman og bassi og kór verða eftir.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Gítar og bjöllur skiptast á í fyrstu átta taktunum.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Vistaðu þennan spilunarlista og lögin þrjú beint fyrir ofan í sömu möppu.

[Heimildir og notkunarskilmálar hvers lags](../../MUSIC.md)

## Hvaða skrár á ég að geyma?

| Skrá | Tilgangur         | Hvað þarf að fylgja?                                                          |
|------|-------------------|-------------------------------------------------------------------------------|
| AMM  | Lag til að breyta | Ef þú tengdir utanaðkomandi hljóðfæri þarftu viðeigandi AMI-skrá.             |
| AMI  | Hljóðfærasafn     | Haltu afstæðum slóðum milli lags og hljóðfærasafns óbreyttum.                 |
| AML  | Spilunarlisti     | Listinn inniheldur aðeins slóðir að lögunum. Þú þarft líka tónlistarskrárnar. |
| AMR  | Breytingaferill   | Settu skrána við hlið samnefndrar AMM-skrár til að endurheimta ferilinn.      |

> Ef þú þarft ekki breytingaferilinn geturðu eytt AMR-skránni einni. Þú getur áfram spilað og breytt laginu sem er vistað í AMM-skránni.

Veldu `Skrá → Vista afrit með hljóðsýnum…` til að senda lagið ásamt utanaðkomandi hljóðfærum í einni skrá.

## Aðstoð

- Ef þú heyrir ekkert skaltu smella utan við textareitinn og spila aftur. Prófaðu að velja Sjálfgefið tækis í Hljóð → Úttak. Athugaðu í þessari röð Aðalstyrkur efst, Þagga allt undir 00 Stýringar, hnappana Þagga·Einleikur á rásinni og hljóðúttak stýrikerfisins.
- Opnaðu AMM-skrána í skráastjóranum eða veldu að deila henni með Amigo Player. Ef forritið sést ekki á listanum skaltu nota möppuhnappinn í Player. Ef viðvörun birtist á AML-spilunarlista skaltu halda fingri á listanum og veita aðgang að lagamöppunni með Tengja tónlistarmöppu…. Spilun heldur áfram þegar þú lokar skjánum. Þú getur gert hlé eða hætt með spilunarstýringunum í tilkynningum. Það fer eftir tækinu hvaða hnappar sjást.
- Ef þér verður á við breytingar skaltu afturkalla með Ctrl+Z eða velja í `Breyta → Ferill` þann stað sem þú vilt fara aftur á.
- Ef GitHub sýnir aðeins upplýsingar um lagið eða myndbandið skaltu ýta á niðurhalshnappinn.

## Læra í vafranum

- [Notendahandbók](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=is) — Kynntu þér vinnsluskjáinn á meðan þú horfir á myndbönd af flutningnum.
- [Kennsluefni](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=is) — Fylgdu 8 skrefum í hreyfimyndinni, frá fyrsta áslætti þar til þú vistar lagið.
- [Leita að hljóðfærum](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Finndu hljómblæinn sem þú vilt og sæktu AMI-hljóðfærasafnið.

Til að skoða efnið án nettengingar skaltu afþjappa [Allt kóðasafnið sem ZIP-skrá](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) og opna `index.html`, `tutorial.html` og `instruments.html` úr möppunni `docs/guide` í vafranum. Haltu möppuskipaninni óbreyttri svo myndbönd og æfingalög virki.

[Persónuverndarstefna](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Þróun og þýðing frumkóða](../../README.dev.md)
