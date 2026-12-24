# Rangkaian Aplikasi Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Semua bahasa](../../docs/readme/README.md) · **Bahasa Indonesia**

Mainkan drum di ponsel lalu tambahkan melodi dengan papan ketik komputer. Anda bisa membuat lagu pertama meski belum punya alat musik.

Buka berkas AMI dan AMM yang berbagi sampel audio dengan versi 0.2.0 atau yang lebih baru. Sebagian tangkapan layar diambil dari versi 0.1.4.

[Unduh paket instalasi](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Merekam permainan pertama Anda](#first-take) · [Bermain musik dan menyunting](../../docs/playing.md) · [Tangkapan layar tiap platform](../../docs/screenshots/README.md)

[Panduan pengguna](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=id) · [Cari instrumen](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Kebijakan privasi](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Lisensi kode sumber](../../LICENSE) · [Ketentuan penggunaan musik dan instrumen](../../MUSIC.md) · [Pemberitahuan tentang fon](../../assets/Korean-font-LICENSE.txt)

## Aplikasi mana yang perlu dibuka?

- [Amigo Musician](#musician) — Buat instrumen dan tambahkan iringan pada melodi.
- [Amigo Instrument](#instrument) — Mainkan piano atau drum di ponsel.
- [Amigo Player](#player) — Dengarkan lagu dan buat daftar putar.

## Instalasi

Paket untuk komputer menyertakan ketiga aplikasi. Di Android, Instrument dan Player tampil sebagai dua aplikasi terpisah.

- **Windows 10/11** — Instal paket MSI 64 bit lalu jalankan aplikasi dari menu Mulai. Untuk versi portabel dalam format ZIP, ekstrak semua berkas sebelum menjalankan aplikasi.
- **Linux** — Di Ubuntu, gunakan PPA atau paket DEB. Buka bundel Flatpak dengan pengelola perangkat lunak.
- **Android 8+** — Buka APK di folder Unduhan untuk menginstal aplikasi.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Anda bisa menginstal ketiga aplikasi sekaligus dari PPA resmi. Versi alfa juga tersedia di sana.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Jika perintah `add-apt-repository` tidak tersedia, jalankan `sudo apt update` lalu `sudo apt install software-properties-common` terlebih dahulu.

Jalankan dari menu aplikasi. Untuk pembaruan berikutnya, gunakan pemutakhir perangkat lunak Ubuntu. Periksa versi yang terinstal dan versi kandidat dengan `apt policy amigo-suite`.

### Menggunakan satu aplikasi saja di Linux · AppImage x86_64

Simpan AppImage untuk aplikasi yang Anda inginkan, beri izin eksekusi, lalu klik dua kali. Untuk menambahkannya ke menu aplikasi dan daftar «Buka dengan» di pengelola berkas, sesuaikan nama berkas lalu jalankan perintah berikut di folder unduhan.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Jalankan kembali perintah yang sama untuk membatalkan pendaftaran. Jika dialog tidak muncul, gunakan `--integrate` untuk mendaftarkan aplikasi dan `--unintegrate` untuk membatalkannya. Daftarkan kembali setelah berkas dipindahkan atau diganti. [Menjalankan aplikasi tanpa FUSE](../../README.dev.md#linux-appimage)

## Mengubah bahasa tampilan

Saat pertama dibuka, aplikasi mengikuti bahasa sistem. Anda dapat mengubah bahasa tiap aplikasi secara terpisah. Perubahan langsung berlaku dan tetap tersimpan saat aplikasi dibuka kembali. Pilih entri pertama untuk kembali ke pemilihan otomatis.

- **Amigo Musician** — `Setelan → Bahasa / Language`
- **Amigo Player** — Klik kanan di komputer atau tekan lama tombol Buka di Android. → `Bahasa / Language`
- **Amigo Instrument** — Pilih bahasa di bagian atas Koleksi instrumen.

Judul lagu, lirik, dan nama instrumen yang Anda buat tetap sama. Beberapa pesan muncul dalam bahasa Inggris atau Korea. Terjemahan bahasa Quenya masih dalam tahap percobaan.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Rekam suara tepuk tangan lalu coba mainkan dengan tuts. Rekam piano dan drum di kanal terpisah agar Anda bisa merekam ulang drum atau mengubah volumenya tanpa mengubah bagian piano.

[ACE Music](https://acemusic.ai) · [Membuat lagu dan frasa dengan AI](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Tonton video pertunjukan · Jingle Bells (1:03)">
  </picture>
</a>

[Tonton video pertunjukan · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Merekam permainan pertama Anda

[First Light · AMM](../../examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=id)

1. **Buka lagu latihan** — Unduh First Light yang sudah memuat instrumennya di atas. Pilih first-light.amm melalui Berkas → Buka lagu… untuk memuat kanal Melody dan instrumen Bell keys.
2. **Dengarkan tiga nada** — Dalam mode Instrumen, pilih Bell keys dan pastikan setelannya Q=C4. Tekan lalu lepaskan Q, E, dan T secara berurutan. Perhatikan kursor pemutaran pada bentuk gelombang dan periksa C4, E4, dan G4 pada tuts piano.
3. **Tambahkan kanal untuk bermain** — Dalam mode Mainkan, klik + Kanal di daftar kanal. Pilih kanal baru dan pastikan kolom instrumen menampilkan Bell keys. Kedua kanal menggunakan warna suara yang sama dan kanal baru belum berisi not.
4. **Rekam mulai dari nada pertama** — Pilih kanal baru, atur ketukan awal ke 0, lalu aktifkan Kuantisasi saat rekam. Tekan ● Rekam agar perekam menunggu nada pertama. Mainkan Q, E, dan T dengan selang satu ketukan lalu tekan ■ Stop. Tiga blok not akan terlihat.
5. **Pindahkan blok dan ubah panjangnya** — Di tampilan horizontal Sunting, seret bagian tengah blok G4 setengah ketukan ke kanan agar dimulai pada ketukan 2.5. Seret tepi kanan untuk memperpanjang not menjadi satu ketukan. Tekan Ctrl+Z untuk mengurungkan perubahan panjang, lalu Ctrl+Y untuk mengulanginya.
6. **Simpan rekaman Anda** — Pilih Berkas → Simpan sebagai…, masukkan my-first-take.amm, lalu simpan. Berkas lagu latihan ini sudah memuat instrumennya. Biarkan lagu terbuka sampai Anda menyimpan riwayat penyuntingan.
7. **Simpan riwayat penyuntingan** — Dengan proyek yang sama masih terbuka, pilih Berkas → Simpan riwayat suntingan…. Simpan riwayat sebagai my-first-take.amr di folder yang sama dengan lagu yang baru Anda buat. Berkas AMM menyimpan lagu, sedangkan AMR menyimpan riwayat agar Anda dapat beralih ke berbagai tahap penyuntingan.
8. **Ekspor empat ketukan pertama ke WAV** — Pilih Berkas → Ekspor audio…. Pilih WAV, stereo dan Pilihan, lalu masukkan 0 untuk awal dan 4 untuk akhir. Pilih Mix lengkap dan klik Ekspor… untuk menyimpan my-first-take.wav.

### Mulai menggubah dan mengaransemen dengan empat birama

`Berkas → Lagu baru` · Studio Kit / Studio Piano

1. Saat pemutaran berhenti, tekan F8 lalu buka `Komposisi`. Di Studio Kit, bagi satu birama menjadi 16 langkah. Tempatkan C2 pada langkah 1, 5, 9, dan 13, serta D2 pada langkah 5 dan 13. Salin birama ini tiga kali lagi.
2. Di Studio Piano, masukkan C · G · Am · F masing-masing sepanjang empat ketukan, lalu coba uraikan akor menjadi arpeggio. Anda juga bisa mendapatkan saran akor yang sesuai dengan melodi.
3. Frasa yang ditautkan dalam aransemen akan berubah bersama. Untuk mengubah frasa terakhir saja, tahan Ctrl sambil menyeretnya untuk membuat salinan terpisah.
4. Sambungkan klip audio yang bertumpang tindih dengan efek crossfade. Anda bisa merekam beberapa masukan dari satu perangkat secara terpisah dan memilih hasil rekaman yang disukai untuk tiap masukan.
5. Buat bunyi dengan sintesis analog, FM, atau wavetable. Pilih salah satu dari sepuluh kurva untuk mengatur perubahan warna suara atau volume.
6. Di kanal master, analisis kenyaringan terintegrasi dan puncak sejati, lalu bandingkan dengan lagu asli.

[Komposisi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#studio-1) · [Aransemen](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#studio-2) · [Synthesizer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#studio-3)

### Instrumen · Mixer

Buka AMI, SF2, atau SF3 melalui Impor instrumen…, centang preset yang diinginkan, lalu klik Pilihan · Tambah. Anda juga bisa mengekstrak instrumen dari berkas tracker di sini. Di Ekspor bank…, pilih warna suara yang Anda buat dan simpan sebagai bank instrumen AMI.

Aktifkan kompresor pada bas lalu ganti sumber sidechain dari sinyal bas itu sendiri ke kanal kick drum. Turunkan ambang batas agar volume bas sedikit berkurang hanya saat kick drum berbunyi. Jika volume bas masih rendah pada ketukan berikutnya, perpendek waktu rilis.

### [Tanda birama dan awal hitungan](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-1)

Penanda pertama pada metronom menunjukkan ketukan kuat. Bunyi klik tetap terdengar saat pemutaran berhenti. Saat perekaman siaga, hitungan dimulai ulang begitu Anda memainkan not pertama.

Di “Mainkan”, pilih 4/4 dan nyalakan metronom. Hitung empat bunyi klik, lalu coba ganti ke 6/8. Dalam birama 6/8, dua not seperempat bertitik mengisi satu birama. Periksa apakah klik bernada lebih tinggi berbunyi saat indikator kembali ke penanda pertama.

### [Adegan dan klip](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-2)

Di tabel “Langsung”, setiap baris mewakili satu adegan dan setiap kolom mewakili satu kanal. Tiap sel merujuk ke bagian lagu asli. Saat adegan berganti, kanal yang selnya kosong akan berhenti.

Hentikan pemutaran lagu yang terdiri dari beberapa birama. Di “Langsung”, tekan “Sarankan adegan”, periksa hasilnya, lalu tekan “Terapkan saran”. Untuk mengisi sel kosong, gunakan “Isi otomatis” dan atur ketukan awal serta durasinya. Mulai baris pertama, lalu jadwalkan baris kedua untuk “Birama berikutnya”. Penanda pemutaran berpindah saat birama berganti. Menekan satu sel hanya akan mengubah kanal yang bersangkutan.

### [Menambahkan pertunjukan ke aransemen](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-3)

“Rekam pertunjukan” mencatat perpindahan yang benar-benar terjadi. “Tambahkan ke aransemen” menambahkan not serta data kontrol volume dan pan di akhir lagu. Gema dan bunyi yang bertumpuk mungkin terdengar berbeda.

Aktifkan “Rekam pertunjukan” dan mainkan dua adegan secara berurutan. Turunkan lalu naikkan fader. Tekan “Hentikan semua”, lalu “Tambahkan ke aransemen”. Dengarkan birama yang baru ditambahkan. Tekan “Urungkan” sekali, lalu “Ulangi”. Pertunjukan yang belum ditambahkan ke aransemen akan hilang saat lagu ditutup.

### [Transisi musik gim](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-5)

Kanal mulai atau berhenti berbunyi sesuai intensitas. Atur adegan berikutnya dan jumlah pengulangan, lalu aktifkan kondisi. Intensitas di titik transisi akan menentukan jalur berikutnya.

Aktifkan “Status gim” dan atur ambang drum ke 0.7. Naikkan intensitas dari 0.6 ke 0.7. Atur durasi transisi ke 2 ketukan lalu pilih Linear dan Ease dari sepuluh kurva untuk dibandingkan. Dengarkan volume di tengah transisi “Daya konstan” dan periksa level puncak. Tekan ✦ untuk memainkan frasa pendek satu kali di atas musik latar. Pemutar biasa akan memutar aransemen bawaan.

[Kendali waktu nyata di mesin gim](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Menyunting tinggi nada vokal](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-6)

Di “Vokal”, impor rekaman vokal solo lalu tekan “Analisis otomatis” untuk melihat kurva tinggi nada aktual dan blok nada sasaran. Nada yang lebih pendek dari 50 ms atau tidak terdeteksi dengan pasti akan dilewati.

Pilih nada dasar secara otomatis lalu tekan “Koreksi otomatis”. Seret blok ke atas atau bawah dan sesuaikan kekuatan koreksi serta waktu transisi. Vibrato 100% mempertahankan getaran nada asli. Bandingkan suara asli dan hasil koreksi, lalu tambahkan hasilnya ke kanal baru. Jika Anda menekan “Ubah menjadi not”, instrumen yang dipilih akan memainkan nada sasaran mulai dari ketukan saat ini.

### [Memisahkan bagian lagu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-7)

HPSS memisahkan bunyi perkusi dari bunyi yang berkelanjutan. Fitur ini tidak dapat mengekstrak vokal saja. ACE-Step Base memperkirakan bagian yang dipilih dengan model yang terpasang di perangkat.

Impor lagu berdurasi maksimal 10 menit, lalu dengarkan hasil pemisahan HPSS satu per satu. Jika model tersedia, pilih dan pisahkan drum saja, lalu bandingkan bagian yang sama. Jika suara hasil pemisahan lemah, periksa peringatannya. Suara asli bisa ikut tercampur atau sebagian bunyi bisa hilang. Tambahkan hanya bagian yang diperlukan ke kanal baru. Mode bawaan mempertahankan waktu dan posisi stereo asli. Jika sinyal AI terlalu lemah, drum dan bas ditampilkan terpisah sebagai perkiraan HPSS dari analisis sinyal saja. Pilih ACE-Step saja untuk mendengar hasil model.

### [Pustaka dan berbagi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-8)

Daftarkan folder di “Berkas saya” untuk mencari berkas AMI, AMM, dan AML yang berada langsung di dalamnya. Saat mengunduh konten resmi, aplikasi juga mengunduh berkas terkait dan memeriksa ukuran serta SHA-256.

Di daftar GitHub, periksa sumber dan ketentuan penggunaan Disco Shark, lalu unduh. ArcadeBand akan ikut diunduh. Gunakan “Simpan sebagai” untuk menyimpan dengan nama lain sebelum menyunting. Tempatkan berkas yang akan dibagikan beserta berkas terkait dalam satu folder. Pastikan Anda berhak mendistribusikan semuanya, termasuk instrumen dan lirik. Cantumkan sumber dan ketentuan penggunaan. “Buat folder berbagi…” hanya membuat salinan lokal tanpa mengunggahnya.

<a name="ai"></a>

### Membuat lagu dan frasa dengan AI

Di komputer, buka `AI → Instalasi dan koneksi…`. Aplikasi hanya menyertakan fitur integrasi. Anda tetap bisa merekam, menyunting, dan memutar musik tanpa model atau alat eksternal.

[ACE Music](https://acemusic.ai) V1 Flash — Untuk membuat karya instrumental baru atau menyunting satu bagian, instal [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Baca Pasal 5 dan Lampiran A dalam [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Setelah menyetujui ketentuan dan pengunduhan, tekan `Pasang Flash secara lokal` lalu `Mulai atau sambung`.

**Lego** — Untuk menambah melodi atau mengganti sebagian lagu, periksa ketentuan [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) dan [Model dasar](https://huggingface.co/ACE-Music/acestep-v15-base). Pilih perangkat komputasi dan lokasi instalasi, setujui ketentuan, lalu instal. Anda juga bisa menghubungkan lingkungan yang sudah tersedia dengan memilih foldernya.

Model diunduh langsung dari sumber resmi ke perangkat Anda. Lisensi MIT Amigo tidak berlaku untuk alat eksternal dan model. [AI · MCP](../../docs/ai-integration.md)

### Menyimpan dan membagikan lagu

Hentikan pemutaran lalu pilih `Seluruh lagu` dan `Mix lengkap` di `Berkas → Ekspor audio…`. Simpan dalam format MP3, WAV, FLAC, atau Ogg agar lagu bisa didengarkan tanpa Amigo.

Dalam mode Partitur, pilih kanal instrumen untuk melihat pratinjau halaman A4. Pilih Sesuaikan lebar dan klik Simpan PDF… untuk menyimpan semua halaman bagian yang dipilih dalam format PDF vektor. Partitur menggunakan tanda birama 4/4 dan kisi not seperenam belas (1/16).

[Tuts](../../docs/playing.md#pc-키보드-연주) · [Editor not](../../docs/playing.md#타임라인-탐색) · [Lirik](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Sentuh piano, drum, gitar bas, atau seruling. Bagian yang disentuh akan menyala dan nama nada muncul di atasnya. Saat membuat instrumen baru, gambar zona sentuh pada foto Anda. Untuk menyunting sambil bermain, tekan lama ikon pensil di sudut layar.

![Tampilan C2 saat drum disentuh](../../docs/screenshots/instrument-drums.png)

### Merekam drum menggunakan ponsel

1. Hubungkan komputer dan ponsel ke jaringan yang sama. Aktifkan `Masukan → Terima koneksi` di Musician, lalu ketuk `Hubungkan ke Musician` di ponsel dan pilih komputer. Setelah tersambung, suara keluar dari komputer.
2. Tekan `Hubungkan · OK` di komputer hanya jika kode konfirmasi di kedua perangkat sama.
3. Pilih ponsel Anda di `Masukan → Zona · Edit…`. Atur `Tujuan` ke kanal Studio Kit lalu tekan `Terapkan`.
4. Buka set drum di ponsel lalu tekan Rekam dalam mode `Mainkan` di Musician. Perekaman dimulai sejak pukulan pertama.

Di komputer, Instrument terbuka di peramban bawaan. Instrumen buatan Anda tersimpan di peramban tersebut.

### [Bermain bersama lewat ponsel](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#learn-4)

Meski koneksi sudah disetujui di PC, izin untuk mengendalikan pad secara bawaan tetap nonaktif. “Otomatis · Pilih” memilih kanal pertama yang ditetapkan. Dengan izin penuh, Anda juga dapat mengganti adegan dan memakai “Hentikan semua”.

Hubungkan Amigo Instrument dan izinkan kendali atas satu kanal saja. Buka “Pad langsung” di ponsel, ketuk satu sel, lalu geser fader. Di PC, pastikan hanya kanal itu yang berubah. Periksa kembali tata letak setelah tersambung ulang dan atur ulang izin untuk perangkat baru.

[Instrumen](../../docs/playing.md#터치-악기) · [Masukan](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Unduh [Parallax Postcard](../../samples/modules/parallax-postcard.amm) lalu buka dengan tombol folder. Not menyala saat melintasi garis tengah. Selain AMM, Anda juga bisa memutar berkas MIDI, MOD, XM, S3M, dan IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Tonton video pertunjukan · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Tonton video pertunjukan · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Buka daftar putar di Amigo Player lalu tambahkan lagu. Seret baris untuk mengatur urutan lalu simpan sebagai AML. Untuk daftar putar yang menggunakan jalur relatif, pertahankan struktur folder dan kirim juga berkas AMM beserta bank instrumen AMI yang ditautkan. Jika pemutaran otomatis melewati lagu, arahkan penunjuk ke ikon peringatan untuk melihat alasannya.

Tekan + di daftar putar untuk menambah lagu, lalu aktifkan mode ulang atau acak. Anda bisa menyimpan daftar putar dari menu. Membuka AML akan mengganti daftar putar saat ini dan memulai pemutaran dari lagu pertama.

Klik kanan di komputer atau tekan lama tombol Buka di Android. → `Simpan daftar…`

Di Android, musik terus diputar saat layar dikunci. Anda bisa mengontrol pemutaran dari layar kunci. Untuk keluar, tutup Player dari daftar aplikasi terbaru.

## Dengarkan lagu contoh

Setiap berkas AMM sudah memuat instrumennya. Unduh satu berkas untuk mendengarkannya di Player atau menyuntingnya di Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Banjo dan drum baja bersahutan dalam lagu Natal ini. Lirik bahasa Inggris dan Korea tampil bersamaan.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Susuri pesisir pada malam hari diiringi bas dan synth dalam lagu city pop ini.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Klarinet bernyanyi diiringi waltz piano. Warna lirik berubah per suku kata.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Ikuti penjelasan yang muncul seiring bunyi celesta dan petikan dawai dalam The Nutcracker.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Obo memainkan tema diiringi harpa. Jelajahi 25 trek untuk adegan babak kedua.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Synth menjawab alunan bas bersinkopasi.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Organ berbunyi pada ketukan lemah di atas pad stereo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Dengarkan 70 alat musik satu per satu. Namanya tampil di bagian lirik.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — Pada 0:58, nada melodi utama meluncur naik.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — Pada 1:31, kick berhenti dan hanya bas serta paduan suara yang tersisa.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Gitar dan lonceng bergantian selama delapan birama pertama.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Simpan daftar putar ini dan tiga lagu tepat di atasnya dalam satu folder.

[Sumber dan ketentuan penggunaan tiap lagu](../../MUSIC.md)

## Berkas mana yang perlu disimpan?

| Berkas | Kegunaan                  | Yang perlu disimpan bersama                                                               |
|--------|---------------------------|-------------------------------------------------------------------------------------------|
| AMM    | Lagu yang dapat disunting | Jika Anda menautkan instrumen eksternal, simpan juga AMI yang sesuai.                     |
| AMI    | Bank instrumen            | Pertahankan jalur relatif antara lagu dan bank instrumen.                                 |
| AML    | Daftar putar              | Daftar putar hanya menyimpan jalur lagu, jadi simpan juga berkas musiknya.                |
| AMR    | Riwayat penyuntingan      | Letakkan bersama AMM dengan nama dasar yang sama di satu folder untuk memulihkan riwayat. |

> Jika riwayat penyuntingan tidak diperlukan lagi, Anda bisa menghapus AMR saja. Lagu yang tersimpan dalam AMM tetap bisa diputar dan disunting.

Untuk mengirim lagu beserta instrumen eksternal dalam satu berkas, pilih `Berkas → Simpan salinan beserta sampel…`.

## Saat memerlukan bantuan

- Jika tidak terdengar suara, klik di luar kolom teks lalu coba mainkan lagi. Coba terapkan Bawaan perangkat di Audio → Keluaran. Periksa secara berurutan Volume master di bagian atas, Bisukan semua di 00 Perintah lagu, tombol Senyap·Solo pada kanal, lalu perangkat keluaran audio sistem operasi.
- Di pengelola berkas, buka AMM atau pilih Amigo Player sebagai tujuan berbagi. Jika aplikasi tidak ada dalam daftar, gunakan tombol folder di Player. Jika daftar putar AML menampilkan peringatan, tekan lama lalu izinkan akses ke folder lagu melalui Tautkan folder musik…. Pemutaran berlanjut saat Anda menutup layar. Anda dapat menjeda pemutaran atau keluar melalui kartu media di notifikasi. Tombol yang tersedia bisa berbeda di tiap perangkat.
- Jika salah menyunting, tekan Ctrl+Z untuk mengurungkan perubahan atau pilih titik pemulihan di `Sunting → Riwayat`.
- Jika GitHub hanya menampilkan informasi berkas lagu atau video, tekan tombol unduh.

## Belajar di peramban

- [Panduan pengguna](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=id) — Jelajahi layar penyuntingan sambil menonton video pertunjukan.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=id) — Ikuti animasi dalam 8 langkah, dari menekan tuts hingga menyimpan lagu.
- [Cari instrumen](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Temukan warna suara yang Anda inginkan lalu unduh bank instrumen AMI.

Untuk membuka panduan tanpa internet, ekstrak [ZIP berisi seluruh repositori](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) lalu gunakan peramban untuk membuka `index.html`, `tutorial.html`, dan `instruments.html` dari `docs/guide`. Pertahankan struktur folder agar video dan lagu latihan bisa diputar.

[Kebijakan privasi](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Pengembangan dan kompilasi](../../README.dev.md)
