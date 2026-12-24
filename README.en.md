# Amigo Suite · 0.3.0

[한국어](README.md) · **English** · [All languages](docs/readme/README.md)

Play drums on your phone and add a melody on your computer keyboard. You can make your first song without owning an instrument.

Open AMI and AMM files that share samples in 0.2.0 or later. Some screenshots show 0.1.4.

[Download](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Record your first take](#first-take) · [Playing and editing](docs/playing.md) · [Screenshots by platform](docs/screenshots/README.md)

[Manual](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en) · [Find instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Privacy policy](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Code license](LICENSE) · [Music and instrument licenses](MUSIC.md) · [Font notices](assets/Korean-font-LICENSE.txt)

## Which app should I open?

- [Amigo Musician](#musician) — Build instruments and add backing tracks to a melody.
- [Amigo Instrument](#instrument) — Play piano or drums on your phone.
- [Amigo Player](#player) — Listen to songs and build playlists.

## Installation

The desktop bundle includes all three apps. On Android, Instrument and Player appear as separate apps.

- **Windows 10/11** — Install the 64-bit MSI and launch an app from the Start menu. For the portable ZIP, extract all files before launching.
- **Linux** — On Ubuntu, use the PPA or the DEB. Open the Flatpak bundle in your software manager.
- **Android 8+** — Open the APK in Downloads to install it.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Install all three apps from the official PPA. It also carries alpha releases.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

If `add-apt-repository` is missing, run `sudo apt update` and `sudo apt install software-properties-common` first.

Launch an app from the applications menu. Use Ubuntu’s Software Updater for future updates. Check the installed version and the candidate with `apt policy amigo-suite`.

### Run one app on Linux · AppImage x86_64

Save the AppImage for the app you want, make it executable and double-click it. To add it to the applications menu and your file manager’s Open With list, run these commands in the download folder, adjusting the filename.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Run the same command to remove the entry. Without a dialog, use `--integrate` to register or `--unintegrate` to unregister. Register again if you move or replace the file. [Run without FUSE](README.dev.md#linux-appimage)

## Change the display language

Each app starts in your system language. Changes take effect immediately and persist between launches. Select the first entry to return to automatic detection.

- **Amigo Musician** — `Settings → Language`
- **Amigo Player** — Right-click on desktop or press and hold the Open button on Android. → `Language`
- **Amigo Instrument** — Choose a language at the top of the instrument library.

Song titles, lyrics and instrument names you entered stay as written. Some messages appear in English or Korean. The Quenya translation is experimental.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Record a handclap and play it on the keys. Record piano and drums on separate channels so you can redo the drums or change their volume without touching the piano.

[ACE Music](https://acemusic.ai) · [Compose a song or phrase with AI](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Timeline.svg">
    <img src="docs/guide/videos/Timeline-preview.webp" width="840" alt="Watch the performance · Jingle Bells (1:03)">
  </picture>
</a>

[Watch the performance · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#demo-musician) · [MP4 · 8.2 MiB](docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Record your first take

[First Light · AMM](examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en)

1. **Open the practice song** — Download First Light using the link above. The instrument is included. Choose first-light.amm under File → Open song… to load the Melody channel and the Bell keys instrument.
2. **Audition three notes** — In Instrument mode, select Bell keys and check that Q=C4. Press and release Q, E and T in order. Watch the playback cursor on the waveform and check C4, E4 and G4 on the piano keys.
3. **Add a recording channel** — In Performance mode, click + Channel in the channel list. Select the new channel and check that its instrument field shows Bell keys. Both channels use the same sound and the new channel has no notes yet.
4. **Record from the first key** — Select the new channel, set the start beat to 0 and enable Record quantize. Press ● Record to wait for the first note. Play Q, E and T one beat apart and press ■ Stop. Three blocks remain.
5. **Move and resize a note** — In the horizontal view of Edit mode, drag the body of the G4 block half a beat to the right so it starts at beat 2.5. Drag its right edge to extend the note to one beat. Press Ctrl+Z and then Ctrl+Y to undo and redo the length change.
6. **Save your take** — Choose File → Save as…, enter my-first-take.amm and save. This example has an embedded instrument. Keep the song open until you save the edit history.
7. **Keep your edit history** — With the same project still open, choose File → Save edit history…. Save the history as my-first-take.amr beside the song you just created. The AMM file contains the song and the AMR file stores the history for moving between edit states.
8. **Export four beats to WAV** — Choose File → Export audio…. Select WAV, stereo and Selection, then enter 0 for the start and 4 for the end. Choose Full mix and click Export… to save my-first-take.wav.

### Compose and arrange four bars

`File → New song` · Studio Kit / Studio Piano

1. Stop playback, press F8 and open `Compose`. In Studio Kit, divide a bar into 16 steps. Place C2 on steps 1, 5, 9 and 13 and D2 on 5 and 13. Copy the bar three more times.
2. In Studio Piano, enter C · G · Am · F for four beats each. Turn the chords into an arpeggio or get chord suggestions that fit your melody.
3. Linked phrases in the arrangement change together. To vary only the last phrase, hold Ctrl and drag to make an independent copy.
4. Crossfade overlapping audio clips. Record multiple inputs from one device separately and choose a take for each input.
5. Create sounds with analog, FM and wavetable synthesis. Choose from ten curves to shape changes in timbre or volume.
6. Analyze integrated loudness and true peak on the master and compare with the original song.

[Compose](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#studio-1) · [Arrange](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#studio-2) · [Synthesizer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#studio-3)

### Instrument · Mixer

Open AMI, SF2 or SF3 via Import instruments…, check the desired presets and click Add selected instruments. You can also extract instruments from tracker files here. Select your own sounds in Export bank… and save them as an AMI bank.

Enable the compressor on the bass and change its sidechain source from its own signal to the kick drum channel. Lower the threshold until the bass dips slightly only when the kick sounds. If the bass is still quiet at the next beat, shorten the release time.

### [Pulse and starting point](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-1)

The first metronome light marks the downbeat. The click continues while stopped. In record standby, your first note restarts the count.

In Perform, choose 4/4 and turn on the metronome. Count four clicks, then switch to 6/8. In 6/8, two dotted quarter notes make a bar. Check that the first light and the higher click return together.

### [Scenes and clips](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-2)

In Live, rows are scenes and columns are channels. Each cell refers to a passage in the score. An empty cell stops that channel when you change scenes.

Stop a song with several bars. In Live, review and apply the automatic scene suggestions. Use autofill in an empty cell to set the start beat and length. Launch the first row and queue the second for the next bar. The playback highlight moves at the boundary. Trigger a single cell to switch just its channel.

### [Turn a performance into an arrangement](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-3)

Performance recording captures transitions as they happen. Appending the take adds notes, volume and pan commands after the song. Reverb tails and overlaps may sound different.

Enable performance recording and play two scenes in sequence. Lower and raise a fader. Stop all, then append the take to the arrangement. Listen to the added bars. Undo the entire take in one step and redo it. Closing the song discards any take you have not added.

### [Adaptive game music](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-5)

Channels enter and leave as intensity changes. Set a follow-up scene and repeat count, then enable the condition to branch by intensity at the boundary.

Enable game state and set the drum threshold to 0.7. Raise intensity from 0.6 to 0.7. Set a two-beat transition and compare Linear and Ease among the ten curves. Listen to the midpoint of the equal-power transition and watch the peak. Press ✦ to play a short phrase once over the backing. The regular player plays the default arrangement.

[Real-time engine control](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-9) · [Godot · Unity · Unreal](engines/README.md)

### [Edit vocal pitch](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-6)

Import a solo voice in Vocals and run automatic analysis to see the detected pitch curve and target note blocks. Uncertain notes and notes shorter than 50 ms are skipped.

Auto-select the key, then apply automatic correction. Drag blocks vertically and adjust the strength and time to reach the target. Vibrato at 100% retains the original variation. Compare the original and corrected takes, then add the result to a new channel. Converting to notes plays the targets on the selected instrument from the current beat.

### [Separate parts](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-7)

HPSS splits percussive and sustained sounds. It cannot isolate vocals alone. ACE-Step Base estimates the selected parts with a locally installed model.

Import up to 10 minutes of music and listen to the HPSS parts separately. If the model is installed, extract just the drums and compare the same passage. Check warnings for weak results. Parts may bleed through or notes may be missing. Add only the parts you need to new channels. The default mode retains the original timing and stereo image. If the AI signal is too weak, drums and bass may appear as separate HPSS estimates based on signal analysis alone. Select “ACE-Step” to hear only the model output.

### [Library and sharing](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-8)

Register a folder under My Files to search AMI, AMM and AML files directly inside it. Official downloads include linked files and check sizes and SHA-256 hashes.

Find Disco Shark in the GitHub catalog, check its source and terms, then download it. ArcadeBand comes with it. Save under a new name before editing. Keep all files and their dependencies in one folder. Confirm distribution rights for the instruments and lyrics too, then enter the sources and terms. Creating a shared folder makes local copies without uploading them.

<a name="ai"></a>

### Compose a song or phrase with AI

On desktop, open `AI → Setup and connection…`. Only the integration is bundled. You can record, edit and play music without models or external tools.

[ACE Music](https://acemusic.ai) V1 Flash — To create an instrumental or edit a part, install the [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Read Article 5 and Appendix A of the [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). After accepting the terms and agreeing to the download, select `Install Flash locally`, then `Start or connect`.

**Lego** — To add a melody or replace a section, check the terms for [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) and the [Base model](https://huggingface.co/ACE-Music/acestep-v15-base). Choose a compute device and installation folder, accept the terms and install. You can also link an existing installation by selecting its folder.

Download models directly to your device from their official sources. Amigo’s MIT license does not cover external tools or models. [AI · MCP](docs/ai-integration.md)

### Save and share

Stop playback and select `Entire song` and `Full mix` in `File → Export audio…`. Save as MP3, WAV, FLAC or Ogg so others can listen without Amigo.

In Score mode, choose an instrument channel to preview the A4 pages. Choose Fit width and click Save PDF… to save all pages of the selected part as a vector PDF. The score uses a 4/4 time signature and a sixteenth-note (1/16) grid.

[Keys](docs/playing.md#pc-키보드-연주) · [Note editor](docs/playing.md#타임라인-탐색) · [Lyrics](docs/playing.md#곡-정보와-가사) · [Mixer](docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Tap the piano, drums, bass guitar or flute. The area lights up and the note name appears above it. Draw touch zones on your photo when creating an instrument. Hold the pencil in the corner to edit while playing.

![C2 lights up when you tap the drum](docs/screenshots/instrument-drums.png)

### Record drums from your phone

1. Connect the computer and phone to the same network. Enable `Inputs → Accept connections` in Musician, then tap `Connect to Musician` on the phone and choose the computer. Once connected, audio plays on the computer.
2. Select `Accept connection` on the computer only if the codes match on both devices.
3. Choose your phone in `Inputs → Edit zones…`. Set `Target` to the Studio Kit channel and select `Apply`.
4. Open the drum kit on your phone and press Record in Musician’s `Perform` mode. Recording starts with the first hit.

On desktop, Instrument opens in your default browser. Your custom instruments are stored in that browser.

### [Play together from a phone](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#learn-4)

Pad access starts off even after you approve the connection on the PC. Auto-select chooses the first assigned channel. Full access also allows scene changes and stopping all channels.

Connect Instrument and grant access to just one channel. Open Live Pads on the phone, tap a cell and move the fader. Check that only that channel changes on the PC. Check the layout after reconnecting and set permissions again for a new device.

[Instrument](docs/playing.md#터치-악기) · [Inputs](docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Download [Parallax Postcard](samples/modules/parallax-postcard.amm) and open it with the folder button. Notes light up as they cross the center line. You can also play MIDI, MOD, XM, S3M and IT files alongside AMM.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/guide/videos/Player.svg">
    <img src="docs/guide/videos/Player-preview.webp" width="610" alt="Watch the performance · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Watch the performance · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en#demo-player) · [MP4 · 25.5 MiB](docs/guide/videos/AmigoPlayer.mp4)

Open the playlist in Amigo Player and add songs. Drag the rows to reorder the songs, then save the playlist as an AML file. For a playlist with relative paths, preserve the folder structure and include the AMM files and any linked AMI banks. If automatic playback skips a song, hover over its warning icon to see why.

Use + in the playlist to add songs. Turn on repeat or shuffle and save the playlist from the menu. Opening an AML replaces the current playlist and starts the first song.

Right-click on desktop or press and hold the Open button on Android. → `Save playlist…`

On Android, music continues when you lock the screen. Control playback from the lock screen and close Player in Recents to stop it.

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

## Which files should I keep?

| File | Purpose         | Keep with it                                                           |
|------|-----------------|------------------------------------------------------------------------|
| AMM  | Editable song   | Keep the corresponding AMI if you linked external instruments.         |
| AMI  | Instrument bank | Keep the same relative paths between the song and its instrument bank. |
| AML  | Playlist        | The playlist only stores paths, so keep the music files too.           |
| AMR  | Edit history    | Place it beside the AMM with the same base name to restore history.    |

> If you no longer need the edit history, you can delete just the AMR. You can still play and edit the song saved in the AMM.

To send a single file including external instruments, choose `File → Save embedded copy…`.

## Troubleshooting

- If you hear nothing, click outside any text field and try playing again. Try applying Device default in Audio → Output device. Check Master volume at the top, then Mute all in 00 Song commands, the channel’s Mute·Solo buttons and finally the audio output selected in your system settings.
- In the file manager, open the AMM file or choose Amigo Player as the sharing destination. If the app is missing from the list, use the player's folder button. If an AML playlist displays a warning, press and hold it and grant access to the song folder via Link music folder…. Playback continues with the screen off. You can pause playback or close the player from the media controls in the notification panel. The available buttons may vary by device.
- To undo an edit, press Ctrl+Z or choose a point in `Edit → Edit history`.
- If GitHub only shows file details for a song or video, click Download.

## Learn in your browser

- [Manual](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=en) — Explore the editor alongside performance videos.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=en) — Follow eight animated steps from playing notes to saving your song.
- [Find instruments](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Find the sound you want and download an AMI instrument bank.

For offline use, extract the [Full repository ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) and open `index.html`, `tutorial.html` and `instruments.html` from `docs/guide` in your browser. Keep the folder structure intact so videos and practice songs work.

[Privacy policy](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Development and builds](README.dev.md)
