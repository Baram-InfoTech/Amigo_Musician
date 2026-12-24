# Amigo Suite · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Alle Sprachen](../../docs/readme/README.md) · **Deutsch**

Spiele Schlagzeug auf dem Handy und füge mit der Computertastatur eine Melodie hinzu. So entsteht dein erster Song auch ohne eigenes Instrument.

Öffne AMI- und AMM-Dateien, in denen sich mehrere Instrumente dieselben Samples teilen, mit Version 0.2.0 oder neuer. Einige Bildschirmfotos stammen aus Version 0.1.4.

[Installationsdateien herunterladen](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Deine erste Aufnahme](#first-take) · [Spielen und Bearbeiten](../../docs/playing.md) · [Bildschirmfotos nach Plattform](../../docs/screenshots/README.md)

[Benutzerhandbuch](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=de) · [Instrumentensuche](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Datenschutzerklärung](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Lizenz für den Quellcode](../../LICENSE) · [Nutzungsbedingungen für Musik und Instrumente](../../MUSIC.md) · [Hinweise zu den Schriftarten](../../assets/Korean-font-LICENSE.txt)

## Welche App soll ich öffnen?

- [Amigo Musician](#musician) — Erstelle Instrumente und ergänze deine Melodie um eine Begleitung.
- [Amigo Instrument](#instrument) — Spiele auf dem Handy Klavier oder Schlagzeug.
- [Amigo Player](#player) — Höre dir Songs an und erstelle Wiedergabelisten.

## Installation

Das Desktop-Paket enthält alle drei Apps. Unter Android erscheinen Instrument und Player getrennt.

- **Windows 10/11** — Installiere das 64-Bit-MSI-Paket und starte die Apps über das Startmenü. Entpacke die portable ZIP-Datei vor dem Start vollständig.
- **Linux** — Nutze unter Ubuntu das PPA oder das DEB-Paket. Öffne das Flatpak-Bundle mit der Softwareverwaltung.
- **Android 8+** — Öffne die APK-Datei im Download-Ordner, um sie zu installieren.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Über das offizielle PPA kannst du alle drei Apps zusammen installieren. Dort gibt es auch Alpha-Versionen.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Falls der Befehl `add-apt-repository` fehlt, führe zuerst `sudo apt update` und `sudo apt install software-properties-common` aus.

Starte die Apps über das Anwendungsmenü. Nutze danach die Aktualisierungsverwaltung von Ubuntu für Updates. Mit `apt policy amigo-suite` siehst du die installierte Version und den Installationskandidaten.

### Nur eine App unter Linux verwenden · AppImage x86_64

Speichere das AppImage der gewünschten App, mache es ausführbar und öffne es per Doppelklick. Um die App ins Anwendungsmenü und in die Liste „Öffnen mit“ des Dateimanagers aufzunehmen, passe den Dateinamen an und führe diese Befehle im Download-Ordner aus.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Mit demselben Befehl entfernst du die Einträge wieder. Erscheint kein Dialog, füge sie mit `--integrate` hinzu oder entferne sie mit `--unintegrate`. Registriere die Datei erneut, wenn du sie verschoben oder ersetzt hast. [Ohne FUSE starten](../../README.dev.md#linux-appimage)

## Anzeigesprache ändern

Anfangs gilt die Systemsprache. Änderungen pro App greifen sofort und bleiben beim nächsten Start erhalten. Der erste Eintrag aktiviert wieder die automatische Auswahl.

- **Amigo Musician** — `Einstellungen → Sprache / Language`
- **Amigo Player** — Klicke am Computer mit der rechten Maustaste. Halte unter Android die Schaltfläche zum Öffnen gedrückt. → `Sprache / Language`
- **Amigo Instrument** — Wähle die Sprache oben in der Instrumentenbibliothek aus.

Songtitel, Liedtexte und selbst vergebene Instrumentennamen bleiben unverändert. Einige Meldungen erscheinen auf Englisch oder Koreanisch. Die Übersetzung ins Quenya ist experimentell.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Nimm ein Händeklatschen auf und spiele es auf den Tasten. Nimmst du Klavier und Schlagzeug auf getrennten Kanälen auf, kannst du das Schlagzeug neu einspielen oder seine Lautstärke ändern, ohne das Klavier zu verändern.

[ACE Music](https://acemusic.ai) · [Songs und Phrasen mit KI erstellen](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Video der Darbietung ansehen · Jingle Bells (1:03)">
  </picture>
</a>

[Video der Darbietung ansehen · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Deine erste Aufnahme

[First Light · AMM](../../examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=de)

1. **Öffne das Übungslied** — Lade oben First Light mit eingebettetem Instrument herunter. Wähle unter Datei → Song öffnen… die Datei first-light.amm, um den Kanal Melody und das Instrument Bell keys zu laden.
2. **Höre dir drei Töne an** — Wähle in Instrument das Instrument Bell keys aus und prüfe die Zuordnung Q=C4. Drücke nacheinander Q, E und T und lasse jede Taste wieder los. Beobachte den Wiedergabecursor auf der Wellenform und prüfe C4, E4 und G4 auf den Tasten.
3. **Füge einen Aufnahmekanal hinzu** — Klicke in Einspielen in der Kanalliste auf + Kanal. Wähle den neuen Kanal aus und prüfe, ob im Instrumentenfeld Bell keys steht. Beide Kanäle nutzen denselben Klang, aber der neue Kanal enthält noch keine Noten.
4. **Nimm vom ersten Ton auf** — Wähle den neuen Kanal aus, setze den Startschlag auf 0 und aktiviere Auto-Quantisierung. Drücke ● Aufnahme, damit das Programm auf den ersten Ton wartet. Spiele Q, E und T im Abstand von jeweils einem Schlag und drücke ■ Stopp. Drei Blöcke bleiben stehen.
5. **Verschiebe einen Block und ändere seine Länge** — Fasse in der horizontalen Ansicht von Bearbeiten den Block G4 in der Mitte an und ziehe ihn einen halben Schlag nach rechts, sodass er bei Schlag 2.5 beginnt. Ziehe den rechten Rand so weit, dass die Note genau einen Schlag dauert. Drücke Ctrl+Z und dann Ctrl+Y, um die Längenänderung rückgängig zu machen und wiederherzustellen.
6. **Speichere deinen Take** — Wähle Datei → Speichern unter…, gib my-first-take.amm ein und speichere den Song. Das Instrument ist in diesem Beispiel eingebettet. Lass den Song geöffnet, bis du den Bearbeitungsverlauf gespeichert hast.
7. **Sichere den Zweig im Bearbeitungsverlauf** — Lass dasselbe Projekt geöffnet und wähle Datei → Bearbeitungsverlauf speichern…. Speichere den Verlauf als my-first-take.amr neben dem gerade erstellten Song. Die AMM-Datei enthält den Song, die AMR-Datei den Verlauf, mit dem du zwischen Bearbeitungsständen wechseln kannst.
8. **Exportiere die ersten vier Schläge als WAV** — Wähle Datei → Audio exportieren…. Wähle WAV, Stereo und Auswahl und gib als Start 0 und als Ende 4 ein. Wähle Gesamtmix und klicke auf Exportieren…, um my-first-take.wav zu speichern.

### Komponieren und Arrangieren mit vier Takten

`Datei → Neuer Song` · Studio Kit / Studio Piano

1. Drücke bei gestoppter Wiedergabe F8 und öffne `Komponieren`. Teile in Studio Kit einen Takt in 16 Schritte. Setze C2 auf die Schritte 1, 5, 9 und 13 und D2 auf 5 und 13. Kopiere den Takt noch dreimal.
2. Gib in Studio Piano C · G · Am · F mit jeweils vier Schlägen ein und löse die Akkorde in Arpeggien auf. Du kannst dir auch passende Akkorde zur Melodie vorschlagen lassen.
3. Verknüpfte Phrasen im Arrangement ändern sich gemeinsam. Um nur die letzte zu ändern, halte beim Ziehen Ctrl gedrückt und erstelle so eine unabhängige Kopie.
4. Verbinde überlappende Audioclips mit einer Kreuzblende. Du kannst mehrere Eingänge eines Geräts getrennt aufnehmen und für jeden Eingang den gewünschten Take wählen.
5. Erzeuge Klänge mit Analog-, FM- oder Wavetable-Synthese. Wähle aus zehn Kurven den Verlauf von Klangfarbe oder Lautstärke.
6. Analysiere im Master die integrierte Lautheit und den True Peak des gesamten Songs und vergleiche die Werte mit dem Original.

[Komponieren](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#studio-1) · [Arrangement](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#studio-2) · [Synthesizer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#studio-3)

### Instrument · Mixer

Öffne über Instrumente importieren… eine Datei im Format AMI, SF2 oder SF3, markiere die gewünschten Presets und klicke auf Auswahl · Hinzufügen. Hier kannst du auch Instrumente aus Tracker-Dateien extrahieren. Wähle unter Bank exportieren… deine eigenen Klänge aus und speichere sie als AMI-Bank.

Aktiviere den Kompressor auf dem Basskanal und wechsle als Sidechain-Quelle vom eigenen Signal zum Kickdrum-Kanal. Senke den Schwellenwert, bis der Bass nur beim Einsetzen der Kickdrum etwas leiser wird. Ist der Bass beim nächsten Schlag noch zu leise, verkürze die Release-Zeit.

### [Taktart und Startpunkt](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-1)

Die erste Markierung des Metronoms zeigt die betonte Zählzeit an. Der Klick läuft auch bei gestoppter Wiedergabe weiter. Ist die Aufnahme bereit, beginnt die Zählung mit dem ersten gespielten Ton von vorn.

Wähle unter „Einspielen“ die Taktart 4/4 und schalte das Metronom ein. Zähle vier Klicks und wechsle dann zu 6/8. Im 6/8-Takt bilden zwei punktierte Viertel einen Takt. Prüfe, ob die erste Markierung und der hohe Klick wieder zusammenfallen.

### [Szenen und Clips](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-2)

Im Live-Raster steht jede Zeile für eine Szene und jede Spalte für einen Kanal. Die Zellen verweisen auf Abschnitte des Originalstücks. Eine leere Zelle stoppt beim Szenenwechsel den zugehörigen Kanal.

Stoppe ein Stück mit mehreren Takten. Wähle unter „Live“ erst „Szenen vorschlagen“, prüfe das Ergebnis und klicke auf „Vorschlag übernehmen“. Wähle für eine leere Zelle „Automatisch ausfüllen“ und lege Startschlag und Länge fest. Starte die erste Zeile und merke die zweite für den nächsten Takt vor. An der Taktgrenze wechselt die Wiedergabeanzeige die Zeile. Klickst du eine einzelne Zelle an, ändert sich nur dieser Kanal.

### [Vom Auftritt zum Arrangement](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-3)

„Auftritt aufnehmen“ erfasst die tatsächlich ausgeführten Wechsel. „An Arrangement anhängen“ fügt am Ende des Stücks Noten sowie Steuerdaten für Lautstärke und Panorama ein. Hall und überlagerte Klänge können anders klingen.

Aktiviere „Auftritt aufnehmen“ und spiele zwei Szenen nacheinander. Ziehe den Fader herunter und wieder hoch. Wähle „Alle stoppen“ und dann „An Arrangement anhängen“. Hör dir die angehängten Takte an, mache das Anhängen in einem Schritt rückgängig und wähle „Wiederholen“. Nicht übernommene Auftritte gehen beim Schließen des Stücks verloren.

### [Übergänge in der Spielmusik](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-5)

Je nach Intensität setzen Kanäle ein oder aus. Lege die nächste Szene und die Anzahl der Wiederholungen fest und aktiviere die Bedingung. Am Szenenende entscheidet dann die Intensität über den weiteren Verlauf.

Aktiviere „Spielzustand“ und stelle den Schwellenwert für das Schlagzeug auf 0.7. Erhöhe die Intensität von 0.6 auf 0.7. Stelle die Übergangsdauer auf 2 Schläge und vergleiche zwei der zehn Kurven, Linear und Ease. Achte bei „Konstante Leistung“ auf die Lautstärke in der Mitte des Übergangs und prüfe die Spitzenpegel. Mit ✦ spielst du einmal eine kurze Phrase über der Hintergrundmusik ab. Im normalen Player hörst du das Standardarrangement.

[Echtzeitsteuerung in der Engine](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Gesang nachstimmen](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-6)

Importiere unter „Gesang“ eine einzelne Gesangsstimme und wähle „Automatisch analysieren“. Du siehst den tatsächlichen Tonhöhenverlauf und Blöcke für die Zieltöne. Töne unter 50 ms und unsicher erkannte Töne werden übersprungen.

Lass die Tonart automatisch auswählen und klicke auf „Automatisch korrigieren“. Ziehe die Blöcke nach oben oder unten und passe Korrekturstärke und Übergangszeit an. Bei 100% Vibrato bleibt die ursprüngliche Schwingung erhalten. Vergleiche das Original mit der korrigierten Fassung und füge diese einem neuen Kanal hinzu. Mit „In Noten umwandeln“ spielt das gewählte Instrument die Zieltöne ab dem aktuellen Schlag.

### [Stimmen trennen](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-7)

HPSS trennt perkussive von anhaltenden Klängen. Gesang allein lässt sich damit nicht isolieren. ACE-Step Base schätzt den gewählten Anteil mithilfe des lokal installierten Modells.

Importiere ein Stück von höchstens 10 Minuten und höre dir die HPSS-Ergebnisse einzeln an. Wenn das Modell installiert ist, trenne nur das Schlagzeug ab und vergleiche dieselbe Stelle. Beachte bei schwachen Ergebnissen die Warnung. Reste der Originalmischung können hörbar bleiben oder Töne fehlen. Füge nur die benötigten Stimmen als neue Kanäle hinzu. Der Standardmodus erhält Timing und Stereobild des Originals. Bei zu schwachem KI-Signal erscheinen für Schlagzeug und Bass gesonderte HPSS-Vorschläge aus reiner Signalanalyse. Wähle nur ACE-Step, um die Modellausgabe zu hören.

### [Bibliothek und Freigabe](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-8)

Registriere unter „Meine Dateien“ einen Ordner, um direkt darin nach AMI-, AMM- und AML-Dateien zu suchen. Offizielle Downloads laden auch verknüpfte Dateien herunter und prüfen Größe und SHA-256-Prüfsumme.

Prüfe in der GitHub-Liste die Quelle und die Nutzungsbedingungen von Disco Shark und lade das Stück herunter. ArcadeBand wird mit heruntergeladen. Wähle vor dem Bearbeiten „Speichern unter“ und vergib einen anderen Namen. Lege die Dateien für die Freigabe und alle verknüpften Dateien in denselben Ordner. Prüfe die Rechte zur Weitergabe auch für Instrumente und Liedtexte und gib Quelle und Bedingungen an. „Freigabeordner erstellen…“ erstellt nur lokale Kopien und lädt nichts hoch.

<a name="ai"></a>

### Songs und Phrasen mit KI erstellen

Öffne am Computer `AI → Installation und Verbindung…`. Enthalten ist nur die Anbindung. Aufnehmen, Bearbeiten und Abspielen funktionieren auch ohne Modelle und externe Werkzeuge.

[ACE Music](https://acemusic.ai) V1 Flash — Installiere die [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases), um ein neues Instrumentalstück zu erstellen oder einzelne Stimmen zu bearbeiten. Lies Abschnitt 5 und Anhang A der [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Stimme den Bedingungen und dem Download zu und klicke dann zuerst auf `Flash lokal installieren` und anschließend auf `Starten oder verbinden`.

**Lego** — Um eine Melodie hinzuzufügen oder einen Abschnitt zu ändern, prüfe die Bedingungen für [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) und das [Basismodell](https://huggingface.co/ACE-Music/acestep-v15-base). Wähle das Rechengerät und den Installationsort, stimme den Bedingungen zu und starte die Installation. Eine vorhandene Umgebung kannst du über ihren Ordner einbinden.

Die Modelle werden direkt von den offiziellen Bezugsquellen auf dein Gerät geladen. Die MIT-Lizenz von Amigo gilt nicht für externe Werkzeuge und Modelle. [AI · MCP](../../docs/ai-integration.md)

### Speichern und teilen

Stoppe die Wiedergabe und wähle unter `Datei → Audio exportieren…` die Optionen `Ganzer Song` und `Gesamtmix`. Als MP3, WAV, FLAC oder Ogg kannst du den Song auch ohne Amigo anhören.

Wähle in Partitur einen Instrumentenkanal aus, um die A4-Seiten in der Vorschau zu sehen. Wähle An Breite anpassen und klicke auf PDF speichern…, um alle Seiten der ausgewählten Stimme als Vektor-PDF zu speichern. Die Notenansicht verwendet einen 4/4-Takt und ein Sechzehntelraster (1/16).

[Tasten](../../docs/playing.md#pc-키보드-연주) · [Noteneditor](../../docs/playing.md#타임라인-탐색) · [Liedtext](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Berührst du Klavier, Schlagzeug, E-Bass oder Flöte, leuchtet die berührte Stelle auf und oben erscheint der Notenname. Zeichne für ein neues Instrument Spielflächen auf dein eigenes Foto. Halte beim Spielen das Stiftsymbol in der Ecke gedrückt, um es zu bearbeiten.

![Anzeige von C2 beim Antippen des Schlagzeugs](../../docs/screenshots/instrument-drums.png)

### Schlagzeug mit dem Handy aufnehmen

1. Verbinde Computer und Smartphone mit demselben Netzwerk. Aktiviere in Musician `Eingänge → Verbindungen zulassen`, tippe auf dem Smartphone auf `Mit Musician verbinden` und wähle den Computer aus. Nach dem Verbinden hörst du den Ton über den Computer.
2. Klicke am Computer nur dann auf `Verbindung zulassen`, wenn die Bestätigungsnummern auf beiden Geräten übereinstimmen.
3. Wähle unter `Eingänge → Zonen bearbeiten…` dein Handy aus. Stelle unter `Ziel` den Kanal Studio Kit ein und klicke auf `Anwenden`.
4. Öffne das Schlagzeug auf dem Handy und drücke in Musician im Modus `Einspielen` auf Aufnahme. Die Aufzeichnung beginnt mit dem ersten Schlag.

Am Computer öffnet sich Instrument im Standardbrowser. Deine eigenen Instrumente bleiben in diesem Browser gespeichert.

### [Mit dem Smartphone zusammenspielen](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#learn-4)

Auch nach Bestätigung der Verbindung am PC ist die Pad-Steuerung standardmäßig deaktiviert. Die automatische Auswahl nimmt den ersten zugewiesenen Kanal. Mit Vollzugriff kannst du auch Szenen wechseln und alle Kanäle stoppen.

Verbinde Amigo Instrument und gib nur einen Kanal frei. Öffne auf dem Smartphone „Live-Pads“, tippe auf eine Zelle und bewege den Fader. Prüfe am PC, ob sich nur dieser Kanal ändert. Kontrolliere nach dem erneuten Verbinden die Anordnung und vergib die Rechte für neue Geräte erneut.

[Instrument](../../docs/playing.md#터치-악기) · [Eingänge](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Lade [Parallax Postcard](../../samples/modules/parallax-postcard.amm) herunter und öffne den Song über die Ordnerschaltfläche. Die Noten leuchten beim Überqueren der Mittellinie auf. Neben AMM kannst du auch MIDI, MOD, XM, S3M und IT abspielen.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Video der Darbietung ansehen · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Video der Darbietung ansehen · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Öffne die Wiedergabeliste in Amigo Player und füge Songs hinzu. Ziehe die Zeilen in die gewünschte Reihenfolge und speichere die Liste als AML. Verwendet die Liste relative Pfade, behalte die Ordnerstruktur bei und gib die Liste zusammen mit den AMM-Dateien und den verknüpften AMI-Instrumentenbanken weiter. Überspringt die automatische Wiedergabe einen Song, bewege den Mauszeiger über das Warnsymbol, um den Grund zu sehen.

Füge mit + Songs zur Liste hinzu und aktiviere die Wiederholung oder die Zufallswiedergabe. Im Menü kannst du die Liste speichern. Öffnest du eine AML-Datei, ersetzt sie die aktuelle Liste und die Wiedergabe beginnt beim ersten Song.

Klicke am Computer mit der rechten Maustaste. Halte unter Android die Schaltfläche zum Öffnen gedrückt. → `Liste speichern…`

Unter Android läuft die Musik bei gesperrtem Bildschirm weiter. Steuere sie über den Sperrbildschirm und schließe Player in der Übersicht der zuletzt verwendeten Apps, um die Wiedergabe zu beenden.

## Beispielstücke anhören

Jede AMM-Datei enthält alle Instrumente. Eine einzige Datei genügt zum Anhören in Player oder zum Bearbeiten in Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Banjo und Steeldrums wechseln sich in diesem Weihnachtslied ab. Der englische und der koreanische Text erscheinen gleichzeitig.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Bass und Synthesizer begleiten die nächtliche Fahrt an der Küste in diesem City-Pop-Stück.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Die Klarinette singt zu einem Klavierwalzer. Der Liedtext wechselt Silbe für Silbe die Farbe.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Hören Sie Celesta und gezupfte Streicher aus dem Nussknacker. Erläuterungen erscheinen passend zur Musik.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Die Oboe spielt das Thema zur Harfe. Entdecken Sie die 25 Spuren der Szene aus dem zweiten Akt.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Der Synthesizer antwortet auf die synkopierte Basslinie.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Die Orgel spielt auf den Zwischenzählzeiten über einer breiten Stereofläche.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Höre 70 Instrumente nacheinander. Ihre Namen stehen im Liedtext.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Bei 0:58 gleitet die Melodiestimme nach oben.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Bei 1:31 setzt die Kickdrum aus. Bass und Chor bleiben.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — In den ersten acht Takten wechseln sich Gitarre und Glocken ab.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Speichere diese Wiedergabeliste mit den drei Titeln direkt darüber im selben Ordner.

[Quellen und Nutzungsbedingungen je Stück](../../MUSIC.md)

## Welche Dateien soll ich aufbewahren?

| Datei | Zweck                | Was dazugehört                                                                      |
|-------|----------------------|-------------------------------------------------------------------------------------|
| AMM   | Bearbeitbarer Song   | Bei verknüpften externen Instrumenten brauchst du die zugehörige AMI-Datei.         |
| AMI   | Instrumentensammlung | Behalte die relativen Pfade zwischen Song und Instrumentensammlung bei.             |
| AML   | Wiedergabeliste      | Die Liste enthält nur die Pfade zu den Songs. Du brauchst auch die Musikdateien.    |
| AMR   | Bearbeitungsverlauf  | Lege die Datei neben die gleichnamige AMM-Datei, um den Verlauf wiederherzustellen. |

> Brauchst du den Bearbeitungsverlauf nicht mehr, kannst du die AMR-Datei allein löschen. Den in der AMM-Datei gespeicherten Song kannst du weiterhin abspielen und bearbeiten.

Wähle `Datei → Kopie mit Samples speichern…`, um den Song samt externen Instrumenten in einer Datei zu verschicken.

## Hilfe

- Wenn du nichts hörst, klicke außerhalb des Texteingabefelds und spiele erneut. Probiere unter Audio → Ausgabegerät die Einstellung Gerätestandard aus. Prüfe der Reihe nach oben Master, dann Alle stumm unter 00 Songbefehle, die Schaltflächen Stumm·Solo des Kanals und das Audioausgabegerät des Betriebssystems.
- Öffne die AMM-Datei im Dateimanager oder wähle beim Teilen Amigo Player als Ziel aus. Fehlt die App in der Liste, nutze die Ordnerschaltfläche in Player. Erscheint bei einer AML-Wiedergabeliste eine Warnung, halte die Liste gedrückt und erlaube über Musikordner verknüpfen… den Zugriff auf den Songordner. Die Wiedergabe läuft weiter, wenn du die Ansicht schließt. Über die Mediensteuerung in den Benachrichtigungen kannst du die Wiedergabe pausieren oder die App beenden. Die Schaltflächen können je nach Gerät variieren.
- Mache eine versehentliche Änderung mit Ctrl+Z rückgängig oder wähle unter `Bearbeiten → Bearbeitungsverlauf` den gewünschten früheren Stand aus.
- Zeigt GitHub nur Informationen zum Song oder Video an, klicke auf die Download-Schaltfläche.

## Im Browser lernen

- [Benutzerhandbuch](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=de) — Erkunde den Editor anhand von Videos, die das Spielen zeigen.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=de) — Folge der Animation in 8 Schritten vom ersten Tastendruck bis zum Speichern des Songs.
- [Instrumentensuche](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Suche den gewünschten Klang und lade die AMI-Instrumentensammlung herunter.

Entpacke für die Offline-Nutzung die Datei [Gesamtes Repository als ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) und öffne im Ordner `docs/guide` die Dateien `index.html`, `tutorial.html` und `instruments.html` im Browser. Behalte die Ordnerstruktur bei, damit Videos und Übungsstücke funktionieren.

[Datenschutzerklärung](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Entwicklung und Build](../../README.dev.md)
