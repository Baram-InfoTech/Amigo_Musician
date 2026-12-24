# Suite Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Totes les llengües](../../docs/readme/README.md) · **Català**

Toca la bateria amb el telèfon i afegeix-hi una melodia amb el teclat de l’ordinador. Pots crear la teva primera cançó encara que no tinguis cap instrument.

Fes servir la versió 0.2.0 o posterior per obrir fitxers AMI i AMM en què diversos instruments comparteixen les mateixes mostres de so. Algunes captures de pantalla són de la versió 0.1.4.

[Baixa els instal·ladors](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Enregistrar la teva primera interpretació](#first-take) · [Interpretació i edició](../../docs/playing.md) · [Captures de pantalla per plataforma](../../docs/screenshots/README.md)

[Guia d’ús](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ca) · [Cerca d’instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Política de privadesa](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Llicència del codi](../../LICENSE) · [Condicions d’ús de la música i els instruments](../../MUSIC.md) · [Avisos sobre els tipus de lletra](../../assets/Korean-font-LICENSE.txt)

## Quina aplicació obro?

- [Amigo Musician](#musician) — Crea instruments i afegeix un acompanyament a la melodia.
- [Amigo Instrument](#instrument) — Toca el piano o la bateria amb el telèfon.
- [Amigo Player](#player) — Escolta cançons i crea llistes de reproducció.

## Instal·lació

El paquet d’escriptori inclou les tres aplicacions. A l’Android, Instrument i Player apareixen per separat.

- **Windows 10/11** — Instal·la el paquet MSI de 64 bits i engega les aplicacions des del menú Inici. Si fas servir la versió portable, extreu tot el contingut del ZIP abans d’executar-la.
- **Linux** — A l’Ubuntu, fes servir el PPA o el paquet DEB. Obre el paquet Flatpak amb el gestor de programari.
- **Android 8+** — Obre l’APK a la carpeta de baixades per instal·lar-lo.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — El PPA oficial permet instal·lar les tres aplicacions alhora. També ofereix versions alfa.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Si no tens l’ordre `add-apt-repository`, executa primer `sudo apt update` i després `sudo apt install software-properties-common`.

Engega les aplicacions des del menú d’aplicacions. A partir d’ara, actualitza-les amb el gestor d’actualitzacions de l’Ubuntu i consulta la versió instal·lada i la candidata amb `apt policy amigo-suite`.

### Fer servir una sola aplicació al Linux · AppImage x86_64

Desa l’AppImage de l’aplicació que vulguis, dona-li permís d’execució i fes-hi doble clic. Per afegir-la al menú d’aplicacions i a la llista «Obre amb» del gestor de fitxers, ajusta el nom del fitxer i executa aquestes ordres a la carpeta de baixades.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Amb la mateixa ordre pots treure aquestes entrades. Si no apareix cap diàleg, fes servir `--integrate` per afegir-les i `--unintegrate` per treure-les. Si mous o substitueixes el fitxer, torna’l a registrar. [Executar sense FUSE](../../README.dev.md#linux-appimage)

## Canviar la llengua de la interfície

Al principi es fa servir la llengua del sistema. El canvi s’aplica de seguida a cada aplicació i es manté quan la tornes a obrir. La primera opció restableix la selecció automàtica.

- **Amigo Musician** — `Ajustos → Idioma / Language`
- **Amigo Player** — A l’ordinador, fes clic amb el botó dret. A l’Android, mantén premut el botó d’obrir. → `Idioma / Language`
- **Amigo Instrument** — Tria la llengua a la part superior de la biblioteca d’instruments.

Els títols de les cançons, les lletres i els noms que hagis donat als instruments no canvien. Alguns missatges apareixen en anglès o en coreà. La traducció al quenya és experimental.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Enregistra una picada de mans i toca’n el so amb el teclat. Si enregistres el piano i la bateria en canals diferents, pots tornar a tocar la bateria o canviar-ne el volum sense alterar el piano.

[ACE Music](https://acemusic.ai) · [Crear cançons i frases amb IA](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Veure el vídeo de la interpretació · Jingle Bells (1:03)">
  </picture>
</a>

[Veure el vídeo de la interpretació · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Enregistrar la teva primera interpretació

[First Light · AMM](../../examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ca)

1. **Obre la cançó de pràctica** — Baixa la versió de First Light amb l’instrument inclòs des de l’enllaç de dalt. A Fitxer → Obre la cançó…, tria first-light.amm per carregar el canal Melody i l’instrument Bell keys.
2. **Escolta tres notes musicals** — A Instrument, selecciona Bell keys i comprova l’assignació Q=C4. Prem i deixa anar Q, E i T per ordre. Observa el cursor de reproducció a la forma d’ona i comprova C4, E4 i G4 al teclat.
3. **Afegeix un canal per tocar** — A Toca, prem + Canal a la llista de canals. Selecciona el canal nou i comprova que el camp de l’instrument mostri Bell keys. Els dos canals fan servir el mateix timbre i el canal nou encara no té notes.
4. **Enregistra des de la primera nota** — Selecciona el canal nou, estableix el temps inicial a 0 i activa Quantitza en enregistrar. Prem ● Enregistra per esperar la primera nota. Toca Q, E i T amb un temps de separació i prem ■ Atura. Queden tres blocs.
5. **Arrossega i redimensiona una nota** — A la vista horitzontal de Edita, arrossega el cos del bloc G4 mig temps cap a la dreta perquè comenci al temps 2.5. Arrossega la vora dreta fins que la nota duri un temps. Prem Ctrl+Z i després Ctrl+Y per desfer i refer el canvi de durada.
6. **Desa la teva presa** — Tria Fitxer → Anomena i desa…, escriu my-first-take.amm i desa la cançó. Aquest exemple inclou l’instrument al fitxer. Mantén la cançó oberta fins que desis l’historial d’edició.
7. **Conserva una branca de l’historial d’edició** — Amb el mateix projecte encara obert, tria Fitxer → Desa l’historial…. Desa l’historial com a my-first-take.amr al costat de la cançó que acabes de crear. El fitxer AMM conté la cançó i el fitxer AMR desa l’historial per passar d’una versió a una altra.
8. **Exporta els quatre primers temps a WAV** — Tria Fitxer → Exporta l’àudio…. Selecciona WAV, estèreo i Selecció, i introdueix 0 com a inici i 4 com a final. Tria Mescla completa i prem Exporta… per desar my-first-take.wav.

### Compondre i fer arranjaments a partir de quatre compassos

`Fitxer → Cançó nova` · Studio Kit / Studio Piano

1. Amb la reproducció aturada, prem F8 i obre `Compon`. A Studio Kit, divideix un compàs en 16 passos. Posa C2 als passos 1, 5, 9 i 13, i D2 als passos 5 i 13. Copia el compàs tres vegades més.
2. A Studio Piano, introdueix C · G · Am · F amb quatre temps per acord i prova de tocar-los en arpegis. També pots demanar suggeriments d’acords que encaixin amb la melodia.
3. A l’arranjament, les frases enllaçades canvien alhora. Per modificar només l’última, arrossega-la amb la tecla Ctrl premuda per crear-ne una còpia independent.
4. Uneix els clips d’àudio que se superposin amb una fosa creuada. Pots enregistrar per separat diverses entrades d’un dispositiu i triar la presa que vulguis per a cadascuna.
5. Crea sons amb síntesi analògica, FM o per taula d’ones. Tria entre deu corbes per definir com varia el timbre o el volum.
6. Al canal mestre, analitza la sonoritat integrada i el pic real de tota la cançó i compara els resultats amb els de l’original.

[Compon](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#studio-1) · [Arranjament](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#studio-2) · [Sintetitzador](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#studio-3)

### Instrument · Mesclador

Obre un fitxer AMI, SF2 o SF3 amb Importa instruments…, marca els sons predefinits que vulguis i prem Selecció · Afegeix. Aquí també pots extreure instruments de fitxers de tracker. Tria els sons que hagis creat a Exporta el banc… i desa’ls com a banc AMI.

Activa el compressor del baix i canvia la font de la cadena lateral del senyal propi al canal del bombo. Abaixa el llindar fins que el volum del baix disminueixi una mica només quan soni el bombo. Si el baix encara sona massa fluix al temps següent, escurça el temps d’alliberament.

### [Compàs i punt d’inici](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-1)

La primera marca del metrònom indica el temps fort. El clic continua sonant encara que la reproducció estigui aturada. Si la gravació està en espera, el recompte torna a començar quan toques la primera nota.

A «Toca», tria 4/4 i activa el metrònom. Compta quatre clics i passa a 6/8. En 6/8, dues negres amb punt formen un compàs. Comprova que la primera marca i el clic agut tornin a coincidir.

### [Escenes i clips](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-2)

A la graella d’«En directe», cada fila és una escena i cada columna, un canal. Les cel·les fan referència a passatges de la peça original. Una cel·la buida atura el canal corresponent en canviar d’escena.

Atura una peça de diversos compassos. A «En directe», prem «Suggereix escenes», revisa el resultat i prem «Aplica el suggeriment». Per omplir una cel·la buida, fes servir «Emplenament automàtic» i ajusta el temps inicial i la durada. Engega la primera fila i programa la segona per al compàs següent. L’indicador de reproducció canvia de fila quan comença el compàs. Si prems una sola cel·la, només canvia el canal corresponent.

### [De l’actuació a l’arranjament](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-3)

«Enregistra l’actuació» registra les transicions que s’han fet realment. «Afegeix a l’arranjament» afegeix notes i controls de volum i panoràmica al final de la peça. La reverberació i els sons superposats poden variar.

Activa «Enregistra l’actuació» i toca dues escenes seguides. Abaixa i apuja el fàder. Prem «Atura-ho tot» i després «Afegeix a l’arranjament». Escolta els compassos afegits, desfés l’operació en un sol pas i prem «Refés». En tancar la peça es perden les actuacions que no hi hagis afegit.

### [Transicions de la música del joc](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-5)

Els canals entren i surten segons la intensitat. Si tries l’escena següent, fixes el nombre de repeticions i actives la condició, la intensitat determina el camí que cal seguir al final de l’escena.

Activa «Estat del joc» i fixa el llindar de la bateria a 0.7. Puja la intensitat de 0.6 a 0.7. Ajusta la transició a 2 temps i compara Linear i Ease entre les deu corbes disponibles. Amb «Potència constant», escolta el volum a mitja transició i comprova els pics. Prem ✦ per tocar una frase breu una sola vegada sobre la música de fons. Al reproductor normal sentiràs l’arranjament per defecte.

[Control en temps real des del motor](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Afinació de la veu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-6)

A «Veu», importa una veu solista i fes l’anàlisi automàtica per veure la corba d’afinació real i els blocs de les notes de destinació. S’ometen les notes de menys de 50 ms o de detecció dubtosa.

Selecciona la tonalitat automàticament i prem «Correcció automàtica». Arrossega els blocs amunt o avall i ajusta la força de correcció i el temps de transició. El vibrato al 100% manté l’oscil·lació original. Compara la veu original amb la corregida i afegeix la versió corregida a un canal nou. Amb «Converteix en notes», l’instrument triat toca les notes de destinació a partir del temps actual.

### [Separació de parts](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-7)

HPSS separa els sons percussius dels sostinguts. No aïlla la veu sola. ACE-Step Base fa una estimació de la part triada amb el model instal·lat localment.

Importa una peça de 10 minuts com a màxim i escolta per separat els resultats de l’HPSS. Si tens el model, separa només la bateria i compara el mateix passatge. Si el resultat és feble, revisa l’avís. Hi poden quedar restes de la mescla original o hi poden faltar notes. Afegeix només les parts necessàries a canals nous. El mode predeterminat conserva el temps i la imatge estèreo originals. Si el senyal de la IA és massa feble, la bateria i el baix poden aparèixer com a propostes HPSS separades obtingudes només per anàlisi del senyal. Tria només ACE-Step per escoltar el model.

### [Biblioteca i compartició](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-8)

Registra una carpeta a «Els meus fitxers» per cercar els fitxers AMI, AMM i AML que hi ha directament a dins. Les baixades oficials inclouen els fitxers enllaçats i comproven la mida i el resum SHA-256.

A la llista de GitHub, consulta la procedència i les condicions d’ús de Disco Shark i baixa la peça. També es baixa ArcadeBand. Fes servir «Anomena i desa» per editar una còpia amb un altre nom. Posa els fitxers que vols compartir i els fitxers enllaçats a la mateixa carpeta. Comprova que també tinguis permís per distribuir els instruments i les lletres, i indica la procedència i les condicions. «Crea una carpeta compartida…» només crea còpies locals i no puja res a la xarxa.

<a name="ai"></a>

### Crear cançons i frases amb IA

A l’ordinador, obre `AI → Instal·lació i connexió…`. Només s’hi inclouen les funcions d’integració. Pots enregistrar, editar i reproduir sense models ni eines externes.

[ACE Music](https://acemusic.ai) V1 Flash — Instal·la la interfície de línia d’ordres [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) per crear una peça instrumental o editar-ne les parts. Llegeix l’article 5 i l’apèndix A de la [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Accepta les condicions i la baixada i prem primer `Instal·la Flash localment` i després `Inicia o connecta`.

**Lego** — Per afegir una melodia o canviar un passatge, consulta les condicions de [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) i del [model base](https://huggingface.co/ACE-Music/acestep-v15-base). Tria el dispositiu de càlcul i la ubicació de la instal·lació, accepta les condicions i inicia la instal·lació. Pots enllaçar un entorn existent seleccionant-ne la carpeta.

Els models es baixen directament al dispositiu des de les fonts oficials. La llicència MIT de l’Amigo no s’aplica a les eines externes ni als models. [AI · MCP](../../docs/ai-integration.md)

### Desar i compartir

Atura la reproducció i tria `Cançó sencera` i `Mescla completa` a `Fitxer → Exporta l’àudio…`. Desa la cançó en MP3, WAV, FLAC o Ogg per escoltar-la sense l’Amigo.

A Partitura, tria un canal d’instrument per previsualitzar les pàgines A4. Tria Ajusta a l’amplada i prem Desa PDF… per desar totes les pàgines de la part seleccionada en un PDF vectorial. La partitura es mostra en compàs de 4/4 amb una graella de semicorxeres (1/16).

[Tecles](../../docs/playing.md#pc-키보드-연주) · [Editor de notes](../../docs/playing.md#타임라인-탐색) · [Lletra](../../docs/playing.md#곡-정보와-가사) · [Mesclador](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Quan toques el piano, la bateria, el baix o la flauta, la zona que toques s’il·lumina i el nom de la nota apareix a dalt. Quan creïs un instrument, dibuixa zones tàctils sobre una foto teva. Mentre toques, mantén premut el llapis de la cantonada per editar.

![Indicació de C2 en tocar la bateria](../../docs/screenshots/instrument-drums.png)

### Enregistrar la bateria amb el telèfon

1. Connecta l’ordinador i el telèfon a la mateixa xarxa. Activa `Entrades → Accepta connexions` a Musician, toca `Connecta a Musician` al telèfon i tria l’ordinador. Un cop connectats, el so surt de l’ordinador.
2. Prem `Accepta la connexió` a l’ordinador només si els números de confirmació dels dos dispositius coincideixen.
3. Tria el telèfon a `Entrades → Zona · Edita…`. A `Destinació`, selecciona el canal Studio Kit i prem `Aplica`.
4. Obre la bateria al telèfon i prem el botó d’enregistrament en el mode `Toca` del Musician. L’enregistrament comença amb el primer cop.

A l’ordinador, l’Instrument s’obre al navegador predeterminat. Els instruments que creïs es desen en aquest navegador.

### [Tocar en grup amb el mòbil](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#learn-4)

Encara que acceptis la connexió a l’ordinador, el control dels pads està desactivat per defecte. La selecció automàtica tria el primer canal assignat. L’accés complet també permet canviar d’escena i aturar-ho tot.

Connecta Amigo Instrument i dona accés a un sol canal. Al mòbil, obre «Pads en directe», toca una cel·la i mou el fàder. Comprova a l’ordinador que només canviï aquest canal. Revisa la disposició quan et tornis a connectar i torna a assignar els permisos a cada dispositiu nou.

[Instrument](../../docs/playing.md#터치-악기) · [Entrades](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Baixa [Parallax Postcard](../../samples/modules/parallax-postcard.amm) i obre la peça amb el botó de la carpeta. Les notes s’il·luminen quan travessen la línia central. A més d’AMM, pots escoltar fitxers MIDI, MOD, XM, S3M i IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Veure el vídeo de la interpretació · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Veure el vídeo de la interpretació · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Obre la llista de reproducció a Amigo Player i afegeix-hi cançons. Arrossega les files per ordenar-les i desa la llista com a AML. Si la llista fa servir camins relatius, mantén l’estructura de carpetes i envia-la amb els fitxers AMM i els bancs AMI enllaçats. Si la reproducció automàtica se salta una cançó, posa el punter sobre la icona d’avís per veure’n el motiu.

Afegeix cançons a la llista amb + i activa la repetició o la reproducció aleatòria. Pots desar la llista des del menú. Quan obres un fitxer AML, se substitueix la llista actual i es comença a reproduir la primera cançó.

A l’ordinador, fes clic amb el botó dret. A l’Android, mantén premut el botó d’obrir. → `Desa la llista…`

A l’Android, la música continua sonant quan bloqueges la pantalla. Controla la reproducció des de la pantalla de bloqueig i tanca el Player des de les aplicacions recents per sortir.

## Escolta les peces d’exemple

Cada AMM inclou els instruments. Amb un sol fitxer pots escoltar la peça al Player o editar-la al Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — El banjo i els tambors d’acer dialoguen en aquesta nadala. Segueix la lletra en anglès i en coreà.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Recorre la costa de nit al ritme del baix i els sintetitzadors d’aquest tema de city pop.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — El clarinet canta sobre un vals de piano. La lletra s’il·lumina síl·laba a síl·laba.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Escolta la celesta i les cordes en pizzicato en aquesta dansa d’El trencanous. Els comentaris acompanyen cada frase.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — L’oboè toca el tema amb l’acompanyament de l’arpa. Explora els 25 canals de l’escena del segon acte.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Un sintetitzador respon a la línia de baix sincopada.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — L’orgue toca a contratemps sobre un fons de sintetitzador en estèreo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Escolta 70 instruments un per un. Els noms apareixen a la lletra.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Al minut 0:58 la melodia llisca cap a l’agut.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — A 1:31 el bombo s’atura i queden el baix i el cor.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — La guitarra i les campanes s’alternen durant els vuit primers compassos.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Desa aquesta llista de reproducció i les tres peces de just a sobre a la mateixa carpeta.

[Fonts i condicions d’ús de cada peça](../../MUSIC.md)

## Quins fitxers he de conservar?

| Fitxer | Ús                    | Què cal conservar al costat del fitxer                                                 |
|--------|-----------------------|----------------------------------------------------------------------------------------|
| AMM    | Cançó editable        | Si has enllaçat instruments externs, et cal el fitxer AMI corresponent.                |
| AMI    | Banc d’instruments    | Mantén els camins relatius entre la cançó i el banc d’instruments.                     |
| AML    | Llista de reproducció | La llista només conté els camins de les cançons. També et calen els fitxers de música. |
| AMR    | Historial d’edició    | Posa aquest fitxer al costat de l’AMM del mateix nom per restaurar l’historial.        |

> Si ja no et cal l’historial d’edició, pots suprimir només l’AMR. Podràs continuar escoltant i editant la cançó desada a l’AMM.

Per enviar la cançó amb els instruments externs en un sol fitxer, tria `Fitxer → Desa una còpia amb mostres…`.

## Ajuda

- Si no sents res, fes clic fora del camp de text i torna a tocar. Prova d’aplicar Per defecte del dispositiu a Àudio → Sortida. Comprova per ordre Volum general a la part superior, Silencia tot a 00 Ordres de la peça, els botons Silenci·Solo del canal i el dispositiu de sortida d’àudio del sistema operatiu.
- Al gestor de fitxers, obre el fitxer AMM o tria compartir-lo amb Amigo Player. Si l’aplicació no apareix a la llista, fes servir el botó de la carpeta del Player. Si una llista de reproducció AML mostra un avís, mantén-la premuda i concedeix accés a la carpeta de cançons amb Enllaça carpeta de música…. La reproducció continua quan tanques la pantalla. Pots posar la reproducció en pausa o sortir des de la targeta multimèdia de les notificacions. Els botons disponibles poden variar segons el dispositiu.
- Si t’equivoques en editar, desfés el canvi amb Ctrl+Z o tria a `Edita → Historial` el punt al qual vols tornar.
- Si el GitHub només mostra la informació de la cançó o del vídeo, prem el botó de baixada.

## Aprendre al navegador

- [Guia d’ús](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=ca) — Explora l’editor mentre mires els vídeos de les interpretacions.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=ca) — Segueix els 8 passos de l’animació, des de la primera tecla fins que desis la cançó.
- [Cerca d’instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Cerca el timbre que vulguis i baixa el banc d’instruments AMI.

Per consultar el material sense connexió, descomprimeix l’arxiu [Repositori complet en ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) i obre `index.html`, `tutorial.html` i `instruments.html` de la carpeta `docs/guide` amb el navegador. Mantén l’estructura de carpetes perquè funcionin els vídeos i les peces de pràctica.

[Política de privadesa](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Desenvolupament i compilació](../../README.dev.md)
