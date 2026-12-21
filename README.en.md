# Amigo Suite

[한국어](README.md) · **English** · [24 more languages](docs/readme/README.md)

This guide covers **0.2.1**. Use version 0.2.0 or later to open new AMI and AMM files with shared samples. Some screenshots show 0.1.4.

Play drums on your phone and add a melody with your computer keyboard. You can start without a musical instrument. To listen to a finished song, open it in Amigo Player.

[Download Amigo](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Record your first take](#record-your-first-take) · [Screenshots by platform](docs/screenshots/README.md)

[Handbook](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en) · [Instrument search](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Privacy policy](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Code license](LICENSE) · [Music and instrument credits](MUSIC.md) · [Font notice](assets/Korean-font-LICENSE.txt)

[ACE Music](https://acemusic.ai) · Optional local composition in Amigo Musician for desktop. [Setup and terms](#compose-a-song-or-a-phrase-with-ai)

## Which app should I open?

- **[Amigo Musician](#amigo-musician)** lets you make instruments, record parts, and edit a song.
- **[Amigo Instrument](#amigo-instrument)** turns a phone into a playable piano, drum kit, or custom touch instrument.
- **[Amigo Player](#amigo-player)** plays songs and lets you organize them into playlists.

## Installation

The desktop suite includes all three apps. Individual apps are also available for Linux. Android includes Instrument and Player.

- **Windows 10 or 11** — Open the 64-bit MSI and launch an app from the Start menu. For the portable ZIP, extract the entire folder before launching an app.
- **Linux** — On Ubuntu, follow the PPA instructions below or download the DEB file. If you use Flatpak, open the Flatpak bundle in your software manager.
- **Android 8 or later** — Open the APK in your Downloads folder. Instrument and Player appear separately in the app list.

### Install on Ubuntu from the Launchpad PPA

On **amd64 (x86-64)** systems running Ubuntu 24.04 LTS or 26.04 LTS, install Musician, Instrument and Player together from the [official Amigo PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo). This repository also publishes alpha builds.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Open any of the three apps from the applications menu. Future versions arrive through Ubuntu’s Software Updater. Run `apt policy amigo-suite` to see the installed version and the upgrade candidate.

If `add-apt-repository` is missing, first run `sudo apt update` and `sudo apt install software-properties-common`.

### Run a single app on Linux

If the release includes AppImages, choose the x86_64 file for Musician, Player or Instrument. Save it to a permanent location, allow execution in its file properties and double-click it. Instrument opens in your default browser.

To add the app to your menu and **Open With**, run these commands in the download folder, adjusting the filename to match your version.

```sh
chmod +x Amigo-Player-0.2.0-x86_64.AppImage
./Amigo-Player-0.2.0-x86_64.AppImage --desktop-integration
```

Run the second command again to remove the entries. Without a dialog utility, use `--integrate` or `--unintegrate`. Register the new file after moving or replacing it. If FUSE is unavailable, prefix each invocation with `APPIMAGE_EXTRACT_AND_RUN=1`. Desktop integration requires Python 3.

## Display language

Each app follows your system language by default. A manual selection takes effect immediately and is saved for the next launch.

- **Musician** — Open **Settings → Language**.
- **Player** — Right-click the player or long-press on Android, then choose **Language**.
- **Instrument** — Use the language selector at the top of the instrument library.

Choose the first option to follow the system again. Song titles, lyrics and custom instrument names stay unchanged. Some advanced settings and messages still appear in English or Korean. The Elvish option is an experimental Quenya translation.

## Amigo Musician

**Linux · Windows**

Record a handclap and play it at different pitches, or try a melody on the built-in piano. Give the piano and drums separate channels so you can record the drums again or adjust their volume without changing the piano part.

<a href="https://baram-infotech.github.io/Amigo_Musician/?lang=en#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Timeline.svg">
    <img src="docs/guide/videos/Timeline-preview.webp" width="840" alt="Watch Jingle Bells on the vertical timeline in Amigo Musician">
  </picture>
</a>

[Watch the demo · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/?lang=en#demo-musician) · [MP4 · 8.2 MiB](docs/guide/videos/AmigoTimeline.mp4)

### Compose a song or a phrase with AI

Choose **AI → Setup and connection** in Musician for desktop. The integration is built in. Models and external tools are separate downloads. You can record, edit and play music without AI.

- **ACE Music V1 Flash** can draft a new instrumental song or edit parts. Install the [official CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Review the [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE), including Section 5 and the Acceptable Use Policy in Exhibit A. Accept the terms and authorize the download, then install Flash and start the local service.
- **Lego** can add a melody or rewrite a passage. Review the [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) and [Base model](https://huggingface.co/ACE-Music/acestep-v15-base) terms. Choose a device and folder, accept the terms, authorize the download and start installation. You can also select an existing installation.

Downloads go directly from the official sources to your device. Amigo’s MIT license covers our integration code. External tools and models keep their own licenses. See [requirements and MCP use](docs/ai-integration.md#english).

### Record your first take

[Get First Light](examples/first-light.amm) · [Follow the animated tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en)

1. In **File → Open song / Import**, open First Light. The song includes its instrument.
2. In **Instrument**, choose **Bell keys** and check that **Q = C4**. Press **Q, E, T** in turn to hear C, E, and G.
3. In **Perform**, choose **+ Channel**. Leave the melody on channel 01 and select **Bell keys** for the new channel 02.
4. Set the start beat to **0**, enable **Recording snap**, and press **Record**. Recording starts on your first note. Play **Q, E, T** one beat apart and press **Stop**. Look for three notes on channel 02.
5. In the horizontal timeline in **Edit** mode, drag the right edge of the last note, **G4**, to make it longer. Play from the beginning to hear both parts.

### Save and share

- **Keep editing** — Use **File → Save as** to save your take under a new name and keep the original song.
- **Send a recording** — Stop playback, open **File → Export audio**, and choose the entire song and full mix. Choose MP3, WAV, FLAC, or Ogg to share with friends who don't have Amigo.
- **Print a part** — In **Score**, choose a channel and save its sheet music as a PDF.

## Amigo Instrument

**Android · Linux · Windows**

Pick a piano, drum kit, bass, or flute in the library. As you play, the spot you touch lights up and the note name appears above it. Choose **+ New instrument** to draw touch zones on your own photo. Hold the pencil button in the corner to edit the layout.

![Touch feedback on the kick drum and the C2 note at the top of the screen](docs/screenshots/instrument-drums.png)

### Record drums from your phone

1. Connect both devices to the same network. In Musician on your computer, go to **Input devices → Open connection**.
2. In Instrument on your phone, tap **Connect to Musician** and select the computer. Check that the numbers match and approve the connection on the computer.
3. In Musician, set up a channel with **Studio Kit**. In **Input devices → Edit zones**, choose your phone, set that channel as the destination, and apply the settings.
4. Open the drum kit on the phone and tap a drum. While connected, **the sound comes from the computer**. Press **Record** in Musician’s Perform mode and start playing.

On a computer, Instrument runs in your default browser. Your custom instruments stay in that browser’s library.

## Amigo Player

**Android · Linux · Windows**

Download [Parallax Postcard](samples/modules/parallax-postcard.amm) and open it with the folder button. Notes light up as they cross the center line. You can also play MIDI files and tracker modules such as MOD, XM, S3M, and IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/?lang=en#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Player.svg">
    <img src="docs/guide/videos/Player-preview.webp" width="610" alt="Watch Bayshore, 22:00 in Amigo Player">
  </picture>
</a>

[Watch the demo · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/?lang=en#demo-player) · [MP4 · 25.5 MiB](docs/guide/videos/AmigoPlayer.mp4)

- **Queue songs** — Open the playlist, press **+**, and drag songs into order. You can also repeat or shuffle the list.
- **Save the playlist** — Right-click the desktop player or hold the Open button on Android and select **Save playlist**. Opening a saved playlist replaces the current queue and starts the first song.
- **Listen on your phone** — Music continues when you lock the screen. Use the notification or lock screen to control playback. Closing Player from Recent Apps stops it.

<!-- songs -->
## Listen to the sample songs

Each AMM includes its instruments. Download a single file to listen in Player or edit in Musician.

- [Jingle Bells](samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Banjo and steel drums trade phrases in this carol. Follow the lyrics in English and Korean.
- [Bayshore, 22:00](samples/modules/bayshore-2200.amm) (7.5 MB) — Take a night drive by the sea with the bass and synths of this city pop track.
- [Hymn of Death](samples/modules/saui-chanmi.amm) (9.6 MB) — A clarinet sings over a piano waltz. The lyrics light up one syllable at a time.
- [Dance of the Sugar Plum Fairy](samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Listen for the celesta and plucked strings in this dance from The Nutcracker. Commentary appears with each phrase.
- [Swan Lake · Scene from Act II](samples/modules/swan-lake-scene.amm) (89.2 MB) — The oboe plays the theme over the harp. Explore the scene from Act II across 25 tracks.
- [Switchyard at Dawn](samples/modules/switchyard-at-dawn.amm) (0.7 MB) — A synth answers a syncopated bass line.
- [Parallax Postcard](samples/modules/parallax-postcard.amm) (0.8 MB) — An offbeat organ plays over a stereo pad.
- [Tracker Three · Solo Demo](samples/modules/tracker-three-solo.amm) (1.5 MB) — Listen to 70 instruments one at a time. Their names appear in the lyrics.
- [Night Relay](samples/modules/night-relay.amm) (0.5 MB) — At 0:58 the lead slides up in pitch.
- [Glass Orbit](samples/modules/glass-orbit.amm) (0.5 MB) — At 1:31 the kick drops out, leaving bass and choir.
- [Letters on the Wind](samples/modules/letters-on-the-wind.amm) (0.2 MB) — Guitar and bells take turns in the first eight bars.
- [Light Routes · AML](samples/modules/light-routes.aml) (113 B) — Save this playlist and the three tracks directly above it in the same folder.

[Sources and terms for each song](MUSIC.md)
<!-- /songs -->

## Which files should I keep?

- **AMM** is the editable song. If it uses an external instrument bank, keep the AMI too. To share a single file, choose **File → Save a copy with embedded samples**.
- **AMI** is a collection of instruments. Keep it in the same location relative to songs that use it.
- **AML** stores the playlist. Take the music files with it when you move it.
- **AMR** stores editing history. Keep it beside the AMM with the same base name.

## Troubleshooting

- **No sound?** Click outside any text field, then try the keys again. Check Musician’s output device, main volume, and channel mute controls.
- **Android won't open a song?** Use Player’s folder button. If playlist entries are missing, choose **Link music folder** and select the folder containing the songs.
- **Made a mistake?** Press **Ctrl+Z** or pick an earlier point in the edit history.

If GitHub shows a file preview for a song or video, use the download button.

## Learn in your browser

- [Handbook](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en) — Watch a performance and explore the editor.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en) — Follow eight animated steps from playing notes to saving your song.
- [Instrument search](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Search the presets and download AMI instrument banks.

**Offline use** — [Download the repository ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) and extract it. Open `index.html`, `tutorial.html` or `instruments.html` in `docs/guide` and select English. Keep the folders together so the video and practice songs work offline.

[Privacy policy](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Developer guide in Korean](README.dev.md)
