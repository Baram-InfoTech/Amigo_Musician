# Amigo Suite · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Omnes linguae](../../docs/readme/README.md) · **Latina**

Pelle tympana telephono mobili et adde melodiam clavibus computatri. Primum carmen componere potes etiamsi nullum instrumentum musicum habes.

Documenta AMI et AMM in quibus plura instrumenta eisdem sonorum exemplis utuntur versione 0.2.0 vel recentiore aperi. Imagines nonnullae velamenti ex versione 0.1.4 sumptae sunt.

[Documenta ad institutionem recipe](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Primum cantum excipere](#first-take) · [Cantus et emendatio](../../docs/playing.md) · [Imagines velamenti secundum systemata](../../docs/screenshots/README.md)

[Enchiridion utentis](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la) · [Exercitatio](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=la) · [Instrumenta quaere](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Normae de rebus privatis tuendis](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Licentia codicis](../../LICENSE) · [Condiciones musicae et instrumentorum adhibendorum](../../MUSIC.md) · [Notitiae de typis litterarum](../../assets/Korean-font-LICENSE.txt)

## Quod programma aperiam?

- [Amigo Musician](#musician) — Fac instrumenta et melodiae concentum adde.
- [Amigo Instrument](#instrument) — Cane piano vel tympanis in telephono mobili.
- [Amigo Player](#player) — Audi carmina et compone indices cantuum.

## Institutio

Fasciculus computatris destinatus tria programmata continet. In Android separatim apparent Instrument et Player.

- **Windows 10/11** — Institue fasciculum MSI 64 bitorum et programmata e tabula initiali excita. Si versione portatili uteris, antequam eam excites omnia e documento ZIP extrahe.
- **Linux** — In Ubuntu utere PPA vel fasciculo DEB. Fasciculum Flatpak per administratorem programmatum aperi.
- **Android 8+** — Ad institutionem aperi documentum APK in involucro documentorum receptorum.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Ex fonte publico PPA tria programmata simul instituere potes. Versiones alpha quoque ibi praebentur.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Si mandatum `add-apt-repository` deest, primum exsequere `sudo apt update`, deinde `sudo apt install software-properties-common`.

Programmata e tabula programmatum excita. Postea per instrumentum renovationis Ubuntu ea renova. Mandato `apt policy amigo-suite` vide quam versionem habeas et quae ad institutionem proponatur.

### Uno tantum programmate in Linux uti · AppImage x86_64

Serva documentum AppImage programmatis quod desideras, permitte ut exsequi possit, deinde bis in eo pulsa. Ut programma in tabula programmatum atque in indice quo documenta aperiuntur apud administratorem documentorum appareat, nomen documenti apta et haec mandata in involucro documentorum receptorum exsequere.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Eodem mandato programma ex indicibus tollere potes. Si nulla fenestra dialogi apparet, utere `--integrate` ut id adscribas et `--unintegrate` ut eximas. Si documentum transtuleris aut aliud in eius locum posueris, iterum adscribito. [Sine FUSE incipere](../../README.dev.md#linux-appimage)

## Linguam programmatis mutare

Initio lingua systematis adhibetur. Lingua quam singulis programmatibus eligis statim adhibetur et manet cum ea iterum aperis. Primum indicis locum elige ut lingua rursus sponte eligatur.

- **Amigo Musician** — `Optiones → Lingua / Language`
- **Amigo Player** — In computatro dextram muris clavem preme. In Android bullam qua documenta aperis diu preme. → `Lingua / Language`
- **Amigo Instrument** — Elige linguam in summa bibliotheca instrumentorum.

Tituli carminum, verba et nomina quae ipse instrumentis dedisti non mutantur. Nuntii nonnulli Anglice vel Coreane apparent. Versio in linguam Quenya adhuc temptatur.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Excipe sonum plausus manuum eumque clavibus cane. Si sonos piani et tympanorum separatis canalibus excipis, tympana rursus pulsare vel eorum volumen mutare potes, piano intacto.

[ACE Music](https://acemusic.ai) · [Carmina et membra musica ope intellegentiae artificialis facere](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Specta imagines motas cantus · Jingle Bells (1:03)">
  </picture>
</a>

[Specta imagines motas cantus · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Primum cantum excipere

[First Light · AMM](../../examples/first-light.amm) · [Exercitatio](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=la)

1. **Carmen exercitationis aperire** — Recipe First Light supra propositum, cui instrumentum inest. In Fasciculus → Cantu aperto… elige first-light.amm ut canalis Melody et instrumentum Bell keys parentur.
2. **Tres notas prius audire** — In modo Instrumentum elige Bell keys et verifica Q=C4. Ordine preme et remitte claves Q, E et T. Observa cursorem cantus in imagine undae et inspice C4, E4 et G4 in clavibus.
3. **Canalem ad canendum addere** — In modo Canere preme + Canalis in indice canalium. Elige novum canalem et vide num in campo instrumenti appareat Bell keys. Ambo canales eodem sono utuntur, sed novus canalis nondum notas habet.
4. **Sonum a prima nota excipere** — Elige novum canalem, constitue initium in ictu 0 et activa Ad ictum apta. Cum ● Excipe premis, programma primam notam exspectat. Percute Q, E et T uno ictu inter singulas claves interposito, deinde preme ■ Siste. Tria segmenta manent.
5. **Segmentum movere et longitudinem mutare** — In conspectu horizontali modi Emenda trahe medium segmentum G4 dimidio ictu ad dextram ut ab ictu 2.5 incipiat. Trahe marginem dextrum ut nota unum ictum duret. Preme Ctrl+Z et deinde Ctrl+Y ut mutationem longitudinis revoces ac restituas.
6. **Cantum tuum servare** — Elige Fasciculus → Serva ut…, scribe my-first-take.amm et serva. Hoc exemplum instrumentum inclusum habet. Carmen apertum relinque donec historiam emendationum servaveris.
7. **Ramum historiae emendationum servare** — Eodem opere adhuc aperto, elige Fasciculus → Historia · Serva…. Historiam nomine my-first-take.amr iuxta carmen quod modo composuisti serva. Documentum AMM carmen continet, documentum AMR historiam qua inter varios operis status transire potes.
8. **Primos quattuor ictus forma WAV exportare** — Elige Fasciculus → Sonum exporta…. Elige WAV, sonum stereophonicum et Selectio, deinde scribe 0 pro initio et 4 pro fine. Elige Mixtura tota et preme Exporta… ut my-first-take.wav servetur.

### Carmen a quattuor mensuris componere et disponere

`Fasciculus → Cantus novus` · Studio Kit / Studio Piano

1. Cum cantus intermissus est, preme F8 et aperi `Componere`. In Studio Kit divide unam mensuram in 16 partes. Pone C2 in partibus 1, 5, 9, 13 et D2 in partibus 5 et 13. Eandem mensuram ter amplius exscribe.
2. In Studio Piano insere C · G · Am · F ita ut singuli concentus quattuor ictus durent, deinde notas singulorum ordine percute ut arpeggia fiant. Petere etiam potes ut concentus melodiae congruentes tibi proponantur.
3. In dispositione, membra musica inter se conexa simul mutantur. Ut ultimum tantum mutes, id trahe dum Ctrl premis, ut exemplar separatum facias.
4. Fragmenta soni quae se superponunt coniunge altero paulatim languescente, altero crescente. Plures eiusdem apparatus introitus separatim excipere potes et ex singulis eligere quam soni exceptionem retineas.
5. Fac sonos synthesi analogica, synthesi FM vel tabula undarum. Ex decem lineis curvis unam elige quae mutationem coloris aut voluminis soni regat.
6. In canali principali metire potentiam integratam et culmen verum totius carminis, deinde mensuras cum iis carminis originalis compara.

[Componere](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#studio-1) · [Dispositio](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#studio-2) · [Synthesizer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#studio-3)

### Instrumentum · Mixer

Per Importa instrumenta… aperi AMI, SF2 vel SF3, nota quae ex sonis praeparatis desideras et preme Electum · Adde. Hic quoque instrumenta e documentis generis tracker extrahere potes. In Exporta copiam… elige sonos quos ipse fecisti eosque forma AMI serva.

Activa compressorem in canali basso et pro signo proprio sume signum laterale e canali tympani pedalis. Demitte limen donec sonus bassus paulum minuatur solum cum tympanum pedale pulsatur. Si sonus bassus ad ictum sequentem adhuc debilis est, tempus relaxationis brevia.

### [Mensura et initium](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-1)

Primum metronomi signum ictum fortem indicat. Etiam cum cantus sistitur, metronomum pulsare pergit. Si apparatus primam notam exspectat ut sonum registret, ab ea nota ictus denuo numerantur.

In «Canere» elige 4/4 et metronomum accende. Numera quattuor ictus, deinde muta in 6/8. In 6/8 duae notae quartae punctis auctae unam mensuram efficiunt. Vide num primum signum et sonus acutior simul redeant.

### [Scaenae et partes](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-2)

In tabula «Coram» singuli ordines scaenas, singulae columnae canales significant. Cellae ad locos cantus originalis referuntur. Cum scaena mutatur, cella vacua canalem suum sistit.

Siste cantum plurium mensurarum. In «Coram» preme «Scaenas propone», examina quod proponitur, deinde preme «Consilium adhibe». Ut cellam vacuam impleas, elige «Comple automatice» et constitue primum ictum ac longitudinem. Incipe primum ordinem et constitue ut secundus proxima mensura incipiat. Ad initium mensurae signum ad alterum ordinem transit. Si unam cellam premis, solus eius canalis mutatur.

### [A concentu ad dispositionem](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-3)

«Concentum registra» transitus qui re vera fiunt notat. «Ordinationi adde» in fine cantus notas et praecepta quibus vis soni ac situs inter laevam et dextram reguntur addit. Resonantia et soni qui inter se miscentur aliter audiri possunt.

Activa «Concentum registra» et duas scaenas deinceps cane. Regulam deprime, deinde attolle. Preme «Omnia siste», tum «Ordinationi adde». Audi mensuras additas, uno actu additionem revoca, deinde preme «Restitue». Cum cantum claudis, concentus quos non addidisti pereunt.

### [Transitus musici in ludo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-5)

Pro intensitate ludi canales sonare incipiunt aut silent. Si scaenam proximam et numerum repetitionum statuis et condicionem activas, in fine scaenae intensitas decernit qua via eatur.

Activa «Status ludi» et limen tympanorum pone ad 0.7. Auge intensitatem a 0.6 ad 0.7. Transitum ad 2 ictus dispone et ex decem curvis Linear et Ease inter se compara. Si «Potentia aequa» electa est, audi vim soni medio transitu et inspice summa eius fastigia. Preme ✦ ut brevis clausula semel super cantum qui pergit sonet. Apparatus ordinarius cantum secundum dispositionem praefinitam reddit.

[Musicam per machinam ludi statim moderari](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Altitudinem vocis emendare](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-6)

In «Vox» importa cantum unius vocis et preme «Examina automatice». Apparebunt linea quae veram soni altitudinem ostendit et quadrata quae notas optatas indicant. Notae breviores quam 50 ms et notae incertae omittuntur.

Sine ut tonalitas sponte eligatur, tum preme «Emenda automatice». Trahe quadrata sursum vel deorsum et tempera vim correctionis ac tempus transitus. Si «Vibrato» ad 100% ponitur, pristinus vocis tremor servatur. Compara vocem pristinam cum emendata et emendatam novo canali adde. Si «In notas converte» eligis, instrumentum electum notas optatas ab ictu praesenti canit.

### [Partes separare](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-7)

HPSS sonos percussos a sonis productis separat. Solam vocem non eximit. ACE-Step Base ope exemplaris in hoc computatro instituti partem electam aestimat.

Importa cantum qui non ultra 10 minuta durat et partes per HPSS separatas singillatim audi. Si exemplar habes, sola tympana separa et eundem locum compara. Si sonus debilis est, monitionem lege. Aliquid soni pristini admisceri potest aut notae deesse possunt. Solas partes quibus eges novis canalibus adde. Modus solitus tempora et situm sonorum inter dextram et sinistram servat. Si signum ab AI redditum nimis debile est, pro tympanis et basso proponuntur separatim partes HPSS ex sola signi analysi. Ad solum exemplar audiendum elige ACE-Step solum.

### [Bibliotheca et communicatio](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-8)

In «Fasciculi mei» scrinium in indicem refer ut fasciculos AMI, AMM et AML in ipso scrinio quaeras. Cum exempla publica deponis, fasciculi conexi quoque deponuntur et magnitudo ac summa comprobatoria SHA-256 examinantur.

In indice GitHub inspice originem et condiciones usus cantus Disco Shark, tum eum depone. Simul deponitur ArcadeBand. Elige «Serva ut» et alio nomine serva antequam cantum mutes. Pone fasciculos quos communicare vis et fasciculos conexos in eodem scrinio. Fac ut tibi liceat etiam instrumenta et verba cantus distribuere, et scribe originem et condiciones. «Scrinium commune crea…» sola exemplaria in tuo computatro facit neque quidquam in rete mittit.

<a name="ai"></a>

### Carmina et membra musica ope intellegentiae artificialis facere

In computatro aperi `AI → Institutio et nexus…`. Sola quae ad coniunctionem pertinent inclusa sunt. Etiam sine exemplaribus et instrumentis externis potes sonos excipere, emendare et audire.

[ACE Music](https://acemusic.ai) V1 Flash — Institue [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) ut novum carmen solis instrumentis canendum componas aut partes emendes. Lege articulum 5 et appendicem A licentiae [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Adsenti condicionibus et receptioni documentorum, deinde preme `Flash hic institue` et postea `Incipe aut coniunge`.

**Lego** — Ut melodiam addas vel partem mutes, inspice condiciones quae ad [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) et ad [exemplar primarium](https://huggingface.co/ACE-Music/acestep-v15-base) pertinent. Elige apparatum computationi destinatum et locum institutionis, condicionibus adsentire ac deinde institue. Si iam habes ambitum operandi, eum coniungere potes involucro eius electo.

Exemplaria ex fontibus publicis ipsorum auctorum recta in apparatum tuum recipiuntur. Licentia MIT programmatis Amigo ad instrumenta externa exemplariaque non pertinet. [AI · MCP](../../docs/ai-integration.md)

### Servare et communicare

Siste cantum et in `Fasciculus → Sonum exporta…` elige `Omnia · Cantus` et `Mixtura tota`. Serva carmen forma MP3, WAV, FLAC vel Ogg ut illud etiam sine Amigo audias.

In modo Partitura elige canalem instrumenti ut paginas A4 inspicias. Elige Ad latitudinem et preme Serva PDF… ut omnes paginae partis electae in documento PDF lineis vectorialibus delineatae serventur. Notae in mensura 4/4 et reticulo notarum sextarum decimarum (1/16) apparent.

[Claves](../../docs/playing.md#pc-키보드-연주) · [Emenda notas](../../docs/playing.md#타임라인-탐색) · [Verba](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Cum pianum, tympana, citharam gravem vel tibiam tangis, locus tactus fulget et nomen notae supra apparet. Cum novum instrumentum facis, regiones tangendas in imagine tua delinea. Dum canis, stilum in angulo diu preme ut instrumentum emendes.

![C2 apparet cum tympanum tangitur](../../docs/screenshots/instrument-drums.png)

### Sonum tympanorum telephono mobili excipere

1. Computatrum et telephonum eidem reti coniunge. In Musician `Aditus → Admitte nexus` activa, deinde in telephono `Coniunge Musician` tange et computatrum elige. Coniunctione facta sonus e computatro auditur.
2. In computatro preme `Coniunge · Ita` tantum si idem numerus confirmationis in utroque apparatu apparet.
3. In `Aditus → Muta regionem…` elige telephonum. Pro `Meta` elige canalem Studio Kit et preme `Adhibe`.
4. Aperi tympana in telephono et preme bullam ad sonos excipiendos in modo `Canere` programmatis Musician. Sonus a primo ictu excipitur.

In computatro Instrument in navigatro praefinito aperitur. Instrumenta quae ipse fecisti in eodem navigatro servantur.

### [Una canere ope telephoni mobilis](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#learn-4)

Etiam postquam nexum in computatro probavisti, initio non licet tabulis uti. Si delectio sponte fit, primus canalis attributus eligitur. Qui plenam potestatem habet, scaenas quoque mutare et omnia sistere potest.

Coniunge Amigo Instrument et unum tantum canalem permitte. In telephono aperi «Tabulae vivae», preme cellam, deinde move regulam. In computatro vide num solus ille canalis mutetur. Nexu restituto, ordinem tabularum inspice et cuique novo apparatui potestates denuo tribue.

[Instrumentum](../../docs/playing.md#터치-악기) · [Aditus](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Recipe [Parallax Postcard](../../samples/modules/parallax-postcard.amm) et aperi carmen bulla quae imaginem involucri habet. Notae fulgent cum lineam mediam transeunt. Praeter AMM etiam documenta MIDI, MOD, XM, S3M et IT audire potes.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Specta imagines motas cantus · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Specta imagines motas cantus · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Aperi indicem cantuum in Amigo Player et adde carmina. Trahe ordines ut carmina disponas, deinde indicem forma AML serva. Si index vias relativas adhibet, ordinem involucrorum conserva et indicem una cum documentis AMM et collectionibus AMI conexis mitte. Si in cantu automatico carmen omittitur, indicem muris ad signum monitionis admove ut causam videas.

Adde carmina indici signo + et elige repetitionem vel ordinem fortuitum. Indicem e tabula servare potes. Cum documentum AML aperis, index novus in locum praesentis succedit et primum carmen cani incipit.

In computatro dextram muris clavem preme. In Android bullam qua documenta aperis diu preme. → `Serva indicem…`

In Android musica pergit etiam cum velamentum obseras. Cantum e velamento obserato rege. Ut finias, claude Player inter programmata nuper adhibita.

## Audi carmina ad exemplum data

Singula documenta AMM omnia instrumenta continent. Unum recipe ut carmen in Player audias aut in Musician emendes.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — In hoc cantico natalicio banjo et tympana chalybea alternis sonant. Verba Anglice et Coreane legere potes.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Noctu secundum litus veheris ad sonos graves et electronicos huius cantionis urbanae.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Clarinetum canit dum clavicymbalum malleatum modum triplicem pulsat. Singulae syllabae ordine suo illustrantur.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Audi caelestam et chordas digitis pulsatas in hac saltatione ex Nucifrangibulo. Singulas partes comitantur explanationes.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Tibia oboa cantum praecipuum canit cithara comitante. Scaena actus secundi in 25 canales divisa est.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Instrumentum electronicum pulsibus syncopatis vocis gravis respondet.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Organum in partibus infirmis mensurae sonat super sonum continuum stereophonicum.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Audi septuaginta instrumenta singula. Nomina in verbis cantus apparent.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Ad 0:58 vox princeps leniter ascendit.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Ad 1:31 tympanum tacet, vox gravis et chorus manent.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — In primis octo mensuris cithara et tintinnabula alternant.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Hunc indicem et tria carmina proxime supra posita in eadem capsa serva.

[Fontes et condiciones usus singulorum carminum](../../MUSIC.md)

## Quae documenta servare debeo?

| Documentum | Usus                     | Quae una servanda sint                                                            |
|------------|--------------------------|-----------------------------------------------------------------------------------|
| AMM        | Carmen emendandum        | Si instrumenta externa coniunxisti, documento AMI ad ea pertinente opus est.      |
| AMI        | Collectio instrumentorum | Serva vias relativas inter carmen et collectionem instrumentorum.                 |
| AML        | Index cantuum            | Index solas vias ad carmina continet. Ipsis quoque documentis musicis opus est.   |
| AMR        | Historia emendationum    | Pone hoc documentum iuxta documentum AMM eiusdem nominis ut historia restituatur. |

> Si historia emendationum non eges, solum documentum AMR delere potes. Carmen in documento AMM servatum adhuc audire et emendare potes.

Elige `Fasciculus → Serva exemplum cum sonis…` ut carmen una cum instrumentis externis uno documento mittas.

## Si auxilio eges

- Si nihil audis, pulsa extra aream in qua litteras scribis et iterum cane. Conare Praefinitum apparatus in Sonus → Exitus applicare. Ordine inspice Vis summa in summo, Sileant omnes in 00 Moderamina, bullas Sile·Solus canalis et apparatum quo systema operativum sonum emittit.
- In administratore documentorum aperi documentum AMM vel elige Amigo Player cui documentum communices. Si programma in indice non apparet, utere bulla involucri in Player. Si index AML monitionem ostendit, eum diu preme ac per Coniunge tabularium… aditum ad involucrum carminum permitte. Cantus pergit etiam cum velamentum claudis. Inter nuntios, in tabella instrumentorum musicorum, cantum intermittere aut programma claudere potes. Quae bullae appareant ex apparatu pendet.
- Si quid per errorem mutasti, mutationem revoca clavibus Ctrl+Z aut in `Emenda → Historia` elige tempus ad quod redire vis.
- Si GitHub tantum notitias de carmine aut de imaginibus motis ostendit, preme bullam qua documentum recipitur.

## In navigatro discere

- [Enchiridion utentis](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=la) — Inspice fenestram emendationis dum imagines motas cantus spectas.
- [Exercitatio](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=la) — Sequere 8 gradus imaginum animatarum a prima clave pressa usque ad carmen servatum.
- [Instrumenta quaere](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Quaere colorem soni quem desideras et recipe collectionem instrumentorum AMI.

Ut haec sine conexu interretiali inspicias, extrahe quae in [Totum repositorium forma ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) continentur et ex involucro `docs/guide` aperi `index.html`, `tutorial.html` et `instruments.html` in navigatro. Serva ordinem involucrorum ut imagines motae et carmina exercitationi destinata recte operentur.

[Normae de rebus privatis tuendis](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Elaboratio et compilatio](../../README.dev.md)
