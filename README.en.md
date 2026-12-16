# Amigo Suite

[한국어](README.md) · **English**

Play drums on your phone and add a melody with your computer keyboard. You can start without a musical instrument. To listen to a finished song, open it in Amigo Player.

[Download Amigo](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Record your first take](#record-your-first-take) · [Screenshots by platform](docs/screenshots/README.md)

[Handbook](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en) · [Instrument search](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Privacy policy](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Code license](LICENSE) · [Music and instrument credits](MUSIC.md) · [Font notice](assets/Korean-font-LICENSE.txt)

## Which app should I open?

- **[Amigo Musician](#amigo-musician)** lets you make instruments, record parts, and edit a song.
- **[Amigo Instrument](#amigo-instrument)** turns a phone into a playable piano, drum kit, or custom touch instrument.
- **[Amigo Player](#amigo-player)** plays songs and lets you organize them into playlists.

## Installation

One installer includes all three apps on a computer. Android includes Instrument and Player.

- **Windows 10 or 11** — Open the 64-bit MSI and launch an app from the Start menu. For the portable ZIP, extract the entire folder before launching an app.
- **Linux** — Open the Ubuntu DEB or Flatpak bundle in your software manager. Launch the apps from the applications menu.
- **Android 8 or later** — Open the APK in your Downloads folder. Instrument and Player appear separately in the app list.

## Amigo Musician

**Linux · Windows**

Record a handclap and play it at different pitches, or try a melody on the built-in piano. Give the piano and drums separate channels so you can record the drums again or adjust their volume without changing the piano part.

![Parallax Postcard playing on the vertical timeline above the keyboard in Amigo Musician](docs/guide/videos/AmigoMusician-preview.webp)

[View the full-size Edit screen](docs/screenshots/linux-musician.png)

### Record your first take

[Get First Light](examples/first-light.amm) · [Get the eight-step tutorial](#offline-handbook-and-tutorial)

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

![Waveform and channel notes while Amigo Player plays Bayshore, 22:00](docs/guide/videos/Player-preview.webp)

[Windows demo · Bayshore, 22:00 (3:39, MP4, 23.8 MiB)](docs/guide/videos/AmigoPlayer.mp4)

- **Queue songs** — Open the playlist, press **+**, and drag songs into order. You can also repeat or shuffle the list.
- **Save the playlist** — Right-click the desktop player or hold the Open button on Android and select **Save playlist**. Opening a saved playlist replaces the current queue and starts the first song.
- **Listen on your phone** — Music continues when you lock the screen. Use the notification or lock screen to control playback. Closing Player from Recent Apps stops it.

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
