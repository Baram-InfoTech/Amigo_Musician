# Suite Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Toutes les langues](../../docs/readme/README.md) · **Français**

Jouez de la batterie sur votre téléphone et ajoutez une mélodie au clavier de votre ordinateur. Vous pouvez créer votre premier morceau même sans instrument.

Utilisez la version 0.2.0 ou ultérieure pour ouvrir les fichiers AMI et AMM dont plusieurs instruments partagent les mêmes échantillons. Certaines captures d’écran datent de la version 0.1.4.

[Télécharger les fichiers d’installation](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Enregistrer votre première interprétation](#first-take) · [Jeu et édition](../../docs/playing.md) · [Captures d’écran par plateforme](../../docs/screenshots/README.md)

[Guide d’utilisation](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr) · [Tutoriel](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=fr) · [Recherche d’instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Politique de confidentialité](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Licence du code source](../../LICENSE) · [Conditions d’utilisation de la musique et des instruments](../../MUSIC.md) · [Mentions relatives aux polices](../../assets/Korean-font-LICENSE.txt)

## Quelle application ouvrir ?

- [Amigo Musician](#musician) — Créez des instruments et ajoutez un accompagnement à votre mélodie.
- [Amigo Instrument](#instrument) — Jouez du piano ou de la batterie sur votre téléphone.
- [Amigo Player](#player) — Écoutez des morceaux et créez des listes de lecture.

## Installation

Le paquet pour ordinateur réunit les trois applications. Sur Android, Instrument et Player apparaissent séparément.

- **Windows 10/11** — Installez le paquet MSI 64 bits et lancez les applications depuis le menu Démarrer. Pour la version portable, extrayez tout le contenu du ZIP avant de la lancer.
- **Linux** — Sur Ubuntu, utilisez le PPA ou le paquet DEB. Ouvrez le paquet Flatpak avec le gestionnaire de logiciels.
- **Android 8+** — Ouvrez le fichier APK dans le dossier des téléchargements pour l’installer.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Le PPA officiel permet d’installer les trois applications ensemble. Il propose aussi des versions alpha.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Si la commande `add-apt-repository` est introuvable, exécutez d’abord `sudo apt update` puis `sudo apt install software-properties-common`.

Lancez les applications depuis le menu des applications. Utilisez ensuite le gestionnaire de mises à jour d’Ubuntu et consultez les versions installée et candidate avec `apt policy amigo-suite`.

### Utiliser une seule application sous Linux · AppImage x86_64

Enregistrez l’AppImage de l’application souhaitée, autorisez son exécution et double-cliquez dessus. Pour l’ajouter au menu des applications et à la liste « Ouvrir avec » du gestionnaire de fichiers, adaptez le nom du fichier et exécutez les commandes suivantes dans le dossier des téléchargements.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

La même commande permet de retirer ces entrées. Si aucune boîte de dialogue ne s’affiche, utilisez `--integrate` pour les ajouter et `--unintegrate` pour les retirer. Renouvelez l’intégration si vous déplacez ou remplacez le fichier. [Lancer sans FUSE](../../README.dev.md#linux-appimage)

## Changer la langue d’affichage

Au départ, chaque application utilise la langue du système. Votre choix s’applique immédiatement à l’application concernée et reste actif au prochain lancement. La première option rétablit la sélection automatique.

- **Amigo Musician** — `Réglages → Langue / Language`
- **Amigo Player** — Sur ordinateur, faites un clic droit. Sur Android, maintenez le bouton d’ouverture enfoncé. → `Langue / Language`
- **Amigo Instrument** — Choisissez la langue en haut de la bibliothèque d’instruments.

Les titres des morceaux, les paroles et les noms que vous donnez aux instruments restent inchangés. Certains messages s’affichent en anglais ou en coréen. La traduction en quenya est expérimentale.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Enregistrez un claquement de mains et jouez-le au clavier. En enregistrant le piano et la batterie sur des canaux distincts, vous pouvez rejouer la partie de batterie ou en modifier le volume sans toucher au piano.

[ACE Music](https://acemusic.ai) · [Créer des morceaux et des phrases avec l’IA](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Voir l’interprétation en vidéo · Jingle Bells (1:03)">
  </picture>
</a>

[Voir l’interprétation en vidéo · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Enregistrer votre première interprétation

[First Light · AMM](../../examples/first-light.amm) · [Tutoriel](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=fr)

1. **Ouvrez le morceau d’exercice** — Téléchargez ci-dessus la version de First Light avec instrument intégré. Dans Fichier → Ouvrir un morceau…, choisissez first-light.amm pour charger le canal Melody et l’instrument Bell keys.
2. **Écoutez trois notes musicales** — Dans Instrument, sélectionnez Bell keys et vérifiez la correspondance Q=C4. Appuyez successivement sur Q, E et T en relâchant chaque touche. Observez le curseur de lecture sur la forme d’onde et vérifiez C4, E4 et G4 sur le clavier.
3. **Ajoutez un canal d'enregistrement** — Dans Jouer, cliquez sur + Canal dans la liste des canaux. Sélectionnez le nouveau canal et vérifiez que son champ d'instrument affiche Bell keys. Les deux canaux utilisent le même son et le nouveau canal n'a pas encore de notes.
4. **Enregistrez dès la première note** — Sélectionnez le nouveau canal, réglez le temps de départ sur 0 et activez Quantifier à la prise. Appuyez sur ● Enregistrer pour mettre le logiciel en attente de la première note. Jouez Q, E et T à un temps d’intervalle et appuyez sur ■ Arrêter. Il reste trois blocs.
5. **Déplacez et redimensionnez une note** — Dans la vue horizontale de Édition, faites glisser le corps du bloc G4 d'un demi-temps vers la droite afin qu'il commence au temps 2.5. Faites glisser le bord droit pour porter la durée de la note à un temps. Appuyez sur Ctrl+Z puis sur Ctrl+Y pour annuler et rétablir le changement de longueur.
6. **Enregistrez votre prise** — Choisissez Fichier → Enregistrer sous…, entrez my-first-take.amm et enregistrez. Cet exemple a un instrument intégré. Laissez la chanson ouverte jusqu'à ce que vous enregistriez l'historique des modifications.
7. **Conservez une branche de l’historique des modifications** — Avec le même projet toujours ouvert, choisissez Fichier → Enregistrer l’historique…. Enregistrez l'historique en tant que my-first-take.amr à côté de la chanson que vous venez de créer. Le fichier AMM contient la chanson et le fichier AMR stocke l'historique pour passer d'un état d'édition à l'autre.
8. **Exportez les quatre premiers temps au format WAV** — Choisissez Fichier → Exporter l’audio…. Sélectionnez WAV, stéréo et Sélection, puis saisissez 0 pour le début et 4 pour la fin. Choisissez Mixage complet et cliquez sur Exporter… pour enregistrer my-first-take.wav.

### Composer et arranger à partir de quatre mesures

`Fichier → Nouveau morceau` · Studio Kit / Studio Piano

1. Une fois la lecture arrêtée, appuyez sur F8 et ouvrez `Composer`. Dans Studio Kit, divisez une mesure en 16 pas. Placez C2 sur les pas 1, 5, 9 et 13 et D2 sur les pas 5 et 13. Recopiez cette mesure trois fois de plus.
2. Dans Studio Piano, saisissez C · G · Am · F à raison de quatre temps par accord, puis décomposez les accords en arpèges. Vous pouvez aussi obtenir des suggestions d’accords adaptés à la mélodie.
3. Dans l’arrangement, les phrases liées se modifient ensemble. Pour ne changer que la dernière, faites-la glisser en maintenant Ctrl enfoncée afin de créer une copie indépendante.
4. Reliez les clips audio qui se chevauchent par un fondu enchaîné. Vous pouvez enregistrer séparément plusieurs entrées d’un même appareil et choisir la prise à conserver pour chacune.
5. Créez des sons par synthèse analogique, FM ou à table d’ondes. Choisissez parmi dix courbes celle qui régira l’évolution du timbre ou du volume.
6. Sur le canal master, analysez la sonie intégrée et la crête vraie du morceau entier, puis comparez les résultats à ceux de l’original.

[Composer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#studio-1) · [Arrangement](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#studio-2) · [Synthétiseur](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#studio-3)

### Instrument · Mixeur

Ouvrez un fichier AMI, SF2 ou SF3 avec Importer des instruments…, cochez les préréglages souhaités et cliquez sur Sélection · Ajouter. Vous pouvez aussi extraire ici les instruments d’un fichier de tracker. Sélectionnez vos propres sons dans Exporter la banque… et enregistrez-les dans une banque AMI.

Activez le compresseur de la basse et remplacez son propre signal par le canal de grosse caisse comme source de la chaîne latérale. Abaissez le seuil jusqu’à ce que le volume de la basse diminue légèrement à chaque coup de grosse caisse et seulement à ce moment-là. Si la basse reste trop faible au temps suivant, raccourcissez le temps de relâchement.

### [Mesure et point de départ](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-1)

Le premier repère du métronome indique le temps fort. Le clic continue même à l’arrêt. Quand l’enregistrement est en attente, le décompte reprend à zéro dès la première note jouée.

Dans « Jouer », choisissez 4/4 et activez le métronome. Comptez quatre clics, puis passez à 6/8. En 6/8, deux noires pointées forment une mesure. Vérifiez que le premier repère et le clic aigu reviennent en même temps.

### [Scènes et clips](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-2)

Dans la grille du mode « Direct », chaque ligne correspond à une scène et chaque colonne à un canal. Les cases renvoient à des passages du morceau d’origine. Une case vide arrête le canal correspondant au changement de scène.

Arrêtez un morceau de plusieurs mesures. Dans « Direct », cliquez sur « Suggérer des scènes », vérifiez le résultat puis cliquez sur « Appliquer la suggestion ». Pour remplir une case vide, utilisez « Remplissage auto » et réglez le temps de départ et la durée. Lancez la première ligne et programmez la deuxième pour la mesure suivante. L’indicateur de lecture change de ligne au début de la mesure. Si vous cliquez sur une seule case, seul le canal correspondant change.

### [Du direct à l’arrangement](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-3)

« Enregistrer la prestation » consigne les transitions réellement effectuées. « Ajouter à l’arrangement » ajoute des notes et des commandes de volume et de panoramique à la fin du morceau. La réverbération et les sons superposés peuvent varier.

Activez « Enregistrer la prestation » et jouez deux scènes à la suite. Baissez puis remontez le fader. Cliquez sur « Tout arrêter », puis sur « Ajouter à l’arrangement ». Écoutez les mesures ajoutées, annulez l’ajout en une seule fois, puis cliquez sur « Rétablir ». Les prestations que vous n’avez pas ajoutées sont perdues à la fermeture du morceau.

### [Transitions dans la musique de jeu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-5)

Les canaux entrent en jeu ou se taisent selon l’intensité. Si vous définissez la scène suivante et le nombre de répétitions et activez la condition, l’intensité détermine la suite à la fin de la scène.

Activez « État du jeu » et réglez le seuil de la batterie sur 0.7. Faites passer l’intensité de 0.6 à 0.7. Réglez la transition sur 2 temps et comparez Linear et Ease parmi les dix courbes proposées. Avec « Puissance constante », écoutez le volume à mi-transition et vérifiez les crêtes. Appuyez sur ✦ pour jouer une seule fois une courte phrase par-dessus la musique de fond. Le lecteur classique joue l’arrangement par défaut.

[Commande en temps réel dans le moteur](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Justesse de la voix](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-6)

Dans « Voix », importez une voix solo et lancez l’analyse automatique. La courbe de hauteur réelle et les blocs des notes cibles s’affichent. Les notes de moins de 50 ms ou dont la détection est incertaine sont ignorées.

Laissez l’application choisir la tonalité, puis cliquez sur « Correction auto ». Faites glisser les blocs vers le haut ou le bas et réglez la force de correction et le temps de transition. À 100%, le vibrato conserve les oscillations d’origine. Comparez la voix d’origine à la voix corrigée et ajoutez cette dernière à un nouveau canal. Avec « Convertir en notes », l’instrument choisi joue les notes cibles à partir du temps actuel.

### [Séparation des parties](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-7)

HPSS sépare les sons percussifs des sons tenus. Il ne permet pas d’isoler la voix seule. ACE-Step Base estime la partie choisie à l’aide du modèle installé localement.

Importez un morceau de 10 minutes maximum et écoutez séparément les résultats de HPSS. Si le modèle est installé, isolez uniquement la batterie et comparez le même passage. Si le signal est faible, consultez l’avertissement. Des restes du mixage d’origine peuvent subsister ou des notes manquer. N’ajoutez à de nouveaux canaux que les parties nécessaires. Le mode par défaut conserve le placement rythmique et l’image stéréo d’origine. Si le signal de l’IA est trop faible, la batterie et la basse peuvent apparaître séparément comme estimations HPSS issues de la seule analyse du signal. Choisissez ACE-Step seul pour écouter le modèle.

### [Bibliothèque et partage](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-8)

Ajoutez un dossier dans « Mes fichiers » pour rechercher les fichiers AMI, AMM et AML qui s’y trouvent directement. Les téléchargements officiels incluent les fichiers liés et vérifient la taille et l’empreinte SHA-256.

Dans la liste GitHub, consultez la source et les conditions d’utilisation de Disco Shark avant de télécharger le morceau. ArcadeBand est téléchargé en même temps. Utilisez « Enregistrer sous » pour modifier une copie portant un autre nom. Placez les fichiers à partager et les fichiers liés dans le même dossier. Vérifiez les droits de redistribution, y compris pour les instruments et les paroles, et indiquez la source et les conditions. « Créer un dossier de partage… » crée uniquement des copies locales et ne met rien en ligne.

<a name="ai"></a>

### Créer des morceaux et des phrases avec l’IA

Sur ordinateur, ouvrez `AI → Installation et connexion…`. Seules les fonctions d’intégration sont incluses. Vous pouvez enregistrer, modifier et écouter vos morceaux sans modèle ni outil externe.

[ACE Music](https://acemusic.ai) V1 Flash — Installez l’interface en ligne de commande [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) pour créer un morceau instrumental ou modifier des parties. Lisez l’article 5 et l’annexe A de la [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Acceptez les conditions et le téléchargement, puis cliquez sur `Installer Flash localement` et ensuite sur `Démarrer ou se connecter`.

**Lego** — Pour ajouter une mélodie ou modifier un passage, consultez les conditions de [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) et du [modèle de base](https://huggingface.co/ACE-Music/acestep-v15-base). Choisissez le périphérique de calcul et le dossier d’installation, acceptez les conditions et lancez l’installation. Vous pouvez rattacher un environnement existant en sélectionnant son dossier.

Les modèles sont téléchargés directement sur votre appareil depuis les sources officielles. La licence MIT d’Amigo ne s’applique ni aux outils externes ni aux modèles. [AI · MCP](../../docs/ai-integration.md)

### Enregistrer et partager

Arrêtez la lecture et sélectionnez `Morceau entier` et `Mixage complet` dans `Fichier → Exporter l’audio…`. Enregistrez votre morceau au format MP3, WAV, FLAC ou Ogg pour l’écouter sans Amigo.

Dans Partition, choisissez un canal d’instrument pour prévisualiser les pages A4. Choisissez Ajuster à la largeur et cliquez sur Enregistrer PDF… pour enregistrer toutes les pages de la partie sélectionnée au format PDF vectoriel. La partition s’affiche en 4/4 avec une grille de doubles croches (1/16).

[Touches](../../docs/playing.md#pc-키보드-연주) · [Éditeur de notes](../../docs/playing.md#타임라인-탐색) · [Paroles](../../docs/playing.md#곡-정보와-가사) · [Mixeur](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Quand vous touchez le piano, la batterie, la basse ou la flûte, la zone touchée s’illumine et le nom de la note apparaît en haut. Pour créer un instrument, dessinez des zones tactiles sur votre propre photo. Pendant le jeu, maintenez le doigt sur le crayon dans le coin pour passer à l’édition.

![Affichage de C2 au toucher de la batterie](../../docs/screenshots/instrument-drums.png)

### Enregistrer la batterie avec le téléphone

1. Connectez le téléphone et l’ordinateur au même réseau. Activez `Entrées → Accepter les connexions` dans Musician, puis touchez `Connexion à Musician` sur le téléphone et choisissez l’ordinateur. Une fois la connexion établie, le son sort de l’ordinateur.
2. Sur l’ordinateur, cliquez sur `Accepter la connexion` uniquement si les deux appareils affichent le même numéro de confirmation.
3. Sélectionnez le téléphone dans `Entrées → Zone · Modifier…`. Pour `Cible`, choisissez le canal Studio Kit, puis cliquez sur `Appliquer`.
4. Ouvrez la batterie sur le téléphone et lancez l’enregistrement en mode `Jouer` dans Musician. L’enregistrement commence dès la première frappe.

Sur ordinateur, Instrument s’ouvre dans le navigateur par défaut. Les instruments que vous créez sont conservés dans ce navigateur.

### [Jouer ensemble avec un téléphone](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#learn-4)

Même après avoir accepté la connexion sur le PC, la commande par les pads reste désactivée par défaut. La sélection automatique utilise le premier canal attribué. L’accès complet permet aussi de changer de scène et de tout arrêter.

Connectez Amigo Instrument et n’autorisez l’accès qu’à un seul canal. Sur le téléphone, ouvrez « Pads en direct », touchez une case et déplacez le fader. Vérifiez sur le PC que seul ce canal change. Contrôlez la disposition après reconnexion et réattribuez les autorisations à chaque nouvel appareil.

[Instrument](../../docs/playing.md#터치-악기) · [Entrées](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Téléchargez [Parallax Postcard](../../samples/modules/parallax-postcard.amm) et ouvrez le morceau à l’aide du bouton en forme de dossier. Les notes s’illuminent en franchissant la ligne centrale. Outre le format AMM, vous pouvez écouter les formats MIDI, MOD, XM, S3M et IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Voir l’interprétation en vidéo · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Voir l’interprétation en vidéo · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Ouvrez la liste de lecture dans Amigo Player et ajoutez des morceaux. Faites glisser les lignes dans l’ordre souhaité et enregistrez la liste au format AML. Si la liste utilise des chemins relatifs, conservez l’arborescence des dossiers et transmettez la liste avec les fichiers AMM et les banques AMI associées. Si la lecture automatique saute un morceau, survolez l’icône d’avertissement pour en connaître la raison.

Ajoutez des morceaux à la liste avec + et activez la répétition ou la lecture aléatoire. Vous pouvez enregistrer la liste depuis le menu. L’ouverture d’un fichier AML remplace la liste actuelle et lance la lecture du premier morceau.

Sur ordinateur, faites un clic droit. Sur Android, maintenez le bouton d’ouverture enfoncé. → `Enregistrer la liste…`

Sur Android, la musique continue quand vous verrouillez l’écran. Pilotez la lecture depuis l’écran de verrouillage et fermez Player dans les applications récentes pour quitter.

## Écouter les morceaux d’exemple

Chaque fichier AMM contient ses instruments. Un seul fichier suffit pour écouter le morceau dans Player ou le modifier dans Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Le banjo et les steel drums se répondent dans ce chant de Noël. Les paroles s’affichent en anglais et en coréen simultanément.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Longez la côte de nuit au son de la basse et des synthés de ce morceau de city pop.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — La clarinette chante sur une valse au piano. Les paroles changent de couleur syllabe par syllabe.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Découvrez le célesta et les pizzicatos des cordes de Casse-Noisette au fil des commentaires synchronisés.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Le hautbois expose le thème sur un accompagnement de harpe. Explorez les 25 pistes de la scène du deuxième acte.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Le synthé répond à la ligne de basse syncopée.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — L’orgue joue à contretemps sur une nappe stéréo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Écoutez 70 instruments un à un. Leurs noms défilent dans les paroles.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — À 0:58, la mélodie glisse vers l’aigu.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — À 1:31, la grosse caisse s’arrête. Il reste la basse et le chœur.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — La guitare et les cloches alternent pendant les huit premières mesures.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Enregistrez cette liste de lecture et les trois morceaux juste au-dessus dans le même dossier.

[Sources et conditions d’utilisation par morceau](../../MUSIC.md)

## Quels fichiers conserver ?

| Fichier | Usage                        | Éléments à conserver avec le fichier                                                             |
|---------|------------------------------|--------------------------------------------------------------------------------------------------|
| AMM     | Morceau à modifier           | Si vous avez lié des instruments externes, il vous faut le fichier AMI correspondant.            |
| AMI     | Banque d’instruments         | Conservez les chemins relatifs entre le morceau et la banque d’instruments.                      |
| AML     | Liste de lecture             | La liste contient uniquement les chemins des morceaux. Il vous faut aussi les fichiers musicaux. |
| AMR     | Historique des modifications | Placez ce fichier à côté du fichier AMM du même nom pour restaurer l’historique.                 |

> Si vous n’avez plus besoin de l’historique des modifications, vous pouvez supprimer uniquement le fichier AMR. Vous pourrez toujours écouter et modifier le morceau enregistré dans le fichier AMM.

Pour envoyer le morceau et ses instruments externes dans un seul fichier, sélectionnez `Fichier → Enregistrer avec les échantillons…`.

## Besoin d’aide ?

- Si vous n’entendez rien, cliquez en dehors du champ de saisie et rejouez. Essayez d’appliquer Par défaut du périphérique dans Audio → Sortie. Vérifiez dans l’ordre Volume général en haut de l’écran, Tout couper dans 00 Commandes du morceau, les boutons Muet·Solo du canal et le périphérique de sortie audio du système d’exploitation.
- Dans le gestionnaire de fichiers, ouvrez le fichier AMM ou choisissez Amigo Player comme destination de partage. Si l'application est manquante dans la liste, utilisez le bouton de dossier du lecteur. Si une playlist AML affiche un avertissement, appuyez longuement dessus et accordez l'accès au dossier de chansons via Lier un dossier musical…. La lecture se poursuit lorsque vous fermez l’écran. Vous pouvez mettre en pause ou quitter en utilisant la carte multimédia dans les notifications. Les boutons disponibles peuvent varier selon l'appareil.
- En cas d’erreur, annulez la modification avec Ctrl+Z ou choisissez dans `Édition → Historique` l’état auquel vous souhaitez revenir.
- Si GitHub affiche uniquement les informations sur le morceau ou la vidéo, cliquez sur le bouton de téléchargement.

## Apprendre dans le navigateur

- [Guide d’utilisation](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=fr) — Explorez l’éditeur en regardant les vidéos des interprétations.
- [Tutoriel](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=fr) — Suivez les 8 étapes de l’animation, de la première touche à l’enregistrement du morceau.
- [Recherche d’instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Trouvez le timbre souhaité et téléchargez la banque d’instruments AMI.

Pour une consultation hors ligne, décompressez l’archive [Dépôt complet au format ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip). Dans le dossier `docs/guide`, ouvrez `index.html`, `tutorial.html` et `instruments.html` avec votre navigateur. Conservez l’arborescence des dossiers pour que les vidéos et les morceaux d’exercice fonctionnent.

[Politique de confidentialité](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Développement et compilation](../../README.dev.md)
