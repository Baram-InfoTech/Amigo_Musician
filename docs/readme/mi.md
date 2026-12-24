# Te huinga taupānga Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Ngā reo katoa](../../docs/readme/README.md) · **Māori**

Patua ngā pahū ki tō waea, ā, tāpirihia he rangi mā te papapātuhi o tō rorohiko. Ka taea e koe te tito i tō waiata tuatahi ahakoa kāore āu taonga puoro.

Whakatuwheratia ngā kōnae AMI me AMM e whakamahi tahi ana i ngā tīpako oro ki te putanga 0.2.0, ki tētahi putanga hou ake rānei. I tangohia ētahi whakaahua mata i te putanga 0.1.4.

[Tikiake i ngā kōnae tāuta](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Hopu i tō whakatangihanga tuatahi](#first-take) · [Te whakatangi me te whakatika](../../docs/playing.md) · [Ngā whakaahua mata mō ia pūnaha](../../docs/screenshots/README.md)

[Pukapuka ārahi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi) · [Akoranga](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=mi) · [Rapu taonga puoro](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Kaupapahere tūmataiti](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Raihana waehere](../../LICENSE) · [Ngā tikanga whakamahi i te puoro me ngā taonga puoro](../../MUSIC.md) · [Ngā pānui mō ngā momotuhi](../../assets/Korean-font-LICENSE.txt)

## Ko tēhea taupānga hei whakatuwhera māku?

- [Amigo Musician](#musician) — Hangaia ō ake taonga puoro, ka tāpiri i te puoro hei tautoko i te rangi.
- [Amigo Instrument](#instrument) — Whakatangihia te piana, ngā pahū rānei ki tō waea.
- [Amigo Player](#player) — Whakarongo ki ngā waiata, ka hanga rārangipāpāho.

## Tāutanga

Kei te mōkihi rorohiko ngā taupānga e toru. Ki Android, ka kitea motuhaketia a Instrument me Player.

- **Windows 10/11** — Tāutahia te MSI moka 64, ka whakarewa i te taupānga mai i te tahua Tīmata. Mō te ZIP kawe, wetekina ngā kōnae katoa i mua i te whakarewatanga.
- **Linux** — Ki Ubuntu, whakamahia te PPA, te DEB rānei. Whakatuwheratia te mōkihi Flatpak ki te kaiwhakahaere pūmanawa.
- **Android 8+** — Hei tāuta, whakatuwheratia te APK i te kōpaki Tikiake.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — Ka taea te tāuta ngātahi i ngā taupānga e toru mai i te PPA whai mana. Kei reira hoki ngā putanga whakamātau ārepa.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Ki te kore te tono `add-apt-repository` e wātea, whakahaerehia te `sudo apt update` i te tuatahi, kātahi ko te `sudo apt install software-properties-common`.

Whakarewahia mai i te tahua taupānga. Mō ngā whakahōutanga ā muri ake, whakamahia te pūwhakahōu pūmanawa o Ubuntu. Mā te `apt policy amigo-suite` e whakaatu te putanga kua tāutatia me te putanga e marohitia ana hei tāuta.

### Te whakamahi i te taupānga kotahi ki Linux · AppImage x86_64

Tiakina te AppImage o te taupānga e hiahiatia ana, tukua kia taea te whakahaere, kātahi ka pāwhiri rua. Hei tāpiri ki te tahua taupānga me te rārangi «Whakatuwhera mā» o te kaiwhakahaere kōnae, whakahāngaitia te ingoa kōnae, ka whakahaere i ēnei tono i te kōpaki Tikiake.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Ka taea te whakakore i te rēhitatanga mā taua tono anō. Ki te kore he pouaka kōrero e puta, whakamahia te `--integrate` hei rēhita, te `--unintegrate` hei whakakore. Ki te nukuhia, ki te whakakapia rānei te kōnae, rēhitatia anō. [Te whakahaere me te kore FUSE](../../README.dev.md#linux-appimage)

## Te huri i te reo whakaatu

I te tīmatanga ka whai ia taupānga i te reo o te pūnaha. Ka huri tonu te reo o te taupānga e tautuhia ana, ka mau tonu hoki i te whakarewatanga o muri. Kōwhiria te tūemi tuatahi kia tīpako aunoa anō ai te pūnaha.

- **Amigo Musician** — `Tautuhinga → Reo / Language`
- **Amigo Player** — Ki te rorohiko, pāwhiritia te pātene matau o te kiore. Ki Android, pēhia tonutia te pātene whakatuwhera. → `Reo / Language`
- **Amigo Instrument** — Kōwhiria te reo i te tihi o te puna taonga puoro.

Ka mau tonu ngā taitara waiata, ngā kupu me ngā ingoa nāu i tapa ki ngā taonga puoro. Kei te reo Ingarihi, te reo Kōrea rānei ētahi karere. He whakamātautau te whakawhitinga kupu ki te reo Quenya.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Hopu i te oro o te pakipaki, ka whakatangi mā ngā pātuhi. Ki te hopukina te piana me ngā pahū ki ngā hongere motuhake, ka taea te patu anō i ngā pahū anake, te huri rānei i te kaha o te tangi, me te noho tonu o te piana ki tōna āhua.

[ACE Music](https://acemusic.ai) · [Te tito waiata me ngā rerenga puoro mā te atamai waihanga](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Mātakitaki i te ataata whakatangi · Jingle Bells (1:03)">
  </picture>
</a>

[Mātakitaki i te ataata whakatangi · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Hopu i tō whakatangihanga tuatahi

[First Light · AMM](../../examples/first-light.amm) · [Akoranga](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=mi)

1. **Whakatuwheratia te waiata whakaharatau** — Tikiake i te putanga o First Light kei runga ake nei, kua whakaurua kētia te taonga puoro ki roto. I te Kōnae → Huaki waiata…, kōwhiria te first-light.amm hei uta i te hongere Melody me te taonga puoro Bell keys.
2. **Whakarongo ki ngā nota e toru** — I te Taonga pūoro, kōwhiria te Bell keys, ka tirohia mēnā ko Q=C4 te tautuhinga. Pēhia, tukua hoki ngā pātuhi Q, E me T, takitahi, i taua raupapa. Mātakina te pehu purei i te āhua ngaru, ka tirohia te C4, te E4 me te G4 i ngā pātuhi o te piana.
3. **Tāpirihia he hongere whakatangi** — I te Whakatangi, pāwhiritia te + Hongere i te rārangi hongere. Kōwhiria te hongere hou, ka tirohia mēnā kei te āpure taonga puoro te Bell keys. He ōrite te tangi o ngā hongere e rua, ā, kāore anō kia whai nota te hongere hou.
4. **Hopu mai i te nota tuatahi** — Kōwhiria te hongere hou, tautuhia te taki tīmata ki te 0, ka whakakā i te Whakatika ki te taki. Pēhia te ● Hopu kia tatari ai te taupānga ki te nota tuatahi. Whakatangihia te Q, te E me te T, kia kotahi te taki i waenga i ia nota, kātahi ka pēhi i te ■ Whakamutu. E toru ngā poraka ka toe.
5. **Nukuhia te poraka, whakatikahia tōna roa** — I te tirohanga whakapae o te Whakatika, tōia te pokapū o te poraka G4 ki te taha matau mā te haurua taki kia tīmata i te taki 2.5. Tōia te tapa matau kia kotahi taki te roa o te nota. Pēhia te Ctrl+Z kia wetekina te huringa roa, kātahi ko te Ctrl+Y kia mahia anō.
6. **Tiakina tō whakatangihanga** — Kōwhiria te Kōnae → Tiaki hei…, tāurua te my-first-take.amm, ka tiaki. Kei roto tonu i te kōnae o tēnei tauira te taonga puoro. Kia tuwhera tonu te waiata kia oti rā anō te hītori whakatika te tiaki.
7. **Puritia tō hītori whakatika** — I taua kaupapa e tuwhera tonu ana, kōwhiria te Kōnae → Hītori · Tiaki…. Tiakina te hītori hei my-first-take.amr ki te taha o te waiata kātahi anō ka hangaia e koe. Kei te kōnae AMM te waiata, kei te kōnae AMR te hītori e taea ai te hoki whakamuri me te anga whakamua i waenga i ngā whakatikanga.
8. **Kaweake i ngā taki tuatahi e whā hei WAV** — Kōwhiria te Kōnae → Kaweake oro…. Kōwhiria te WAV, te tīwharawhara me te Tīpakonga, ka tāuru i te 0 mō te tīmatanga me te 4 mō te mutunga. Kōwhiria te Ranunga katoa, ka pāwhiri i te Kaweake… hei tiaki i te my-first-take.wav.

### Tīmatahia te tito me te whakarite puoro ki ngā pae e whā

`Kōnae → Waiata hou` · Studio Kit / Studio Piano

1. Kia tū te purei, pēhia te F8, ka whakatuwhera i te `Tito waiata`. Ki Studio Kit, wāwāhia tētahi pae kia 16 ngā pouaka. Whakatakotoria te C2 ki ngā pouaka 1, 5, 9 me te 13, ā, te D2 ki te 5 me te 13. Tāruatia taua pae kia toru anō ngā tārua.
2. Ki Studio Piano, tāurua ngā kōri C · G · Am · F, kia whā ngā taki mō ia kōri. Whakamātauria te whakatangi takitahi i ngā oro o ia kōri hei arpeggio. Ka taea hoki te tono whakaaro mō ngā kōri e hāngai ana ki te rangi.
3. Ka huri ngātahi ngā rerenga puoro kua honoa i te whakaritenga. Hei huri i te rerenga whakamutunga anake, puritia te Ctrl ka tō i te rerenga kia hangaia he tārua motuhake.
4. Honoa ngā topenga oro inaki mā te whakaheke haere i tētahi tangi me te whakapiki haere i tētahi. Ka taea te hopu wehe i ngā tāuru maha o te pūrere kotahi, ka kōwhiri i te hopunga pai mō ia tāuru.
5. Waihangatia he oro mā te whakahiato tairitenga, te FM, te ripanga ngaru rānei. Kōwhiria tētahi o ngā ānau tekau hei whakarite i te hurihanga o te momo tangi, o te kaha oro rānei.
6. Ki te hongere matua, tātarihia te kaha oro tōpū me te tihi tūturu, kātahi ka whakataurite ki te waiata taketake.

[Tito waiata](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#studio-1) · [Whakaritenga](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#studio-2) · [Pūrere hanga oro](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#studio-3)

### Taonga pūoro · Mixer

Whakatuwheratia he kōnae AMI, SF2, SF3 rānei mā te Kawemai taonga…, tohua ngā tatūkē e hiahiatia ana, ka pāwhiri i te Kua kōwhiria · Tāpiri. Ka taea hoki te tango tārua o ngā taonga puoro mai i ngā kōnae tracker i konei. Kōwhiria ngā oro nāu i hanga i te Kaweake kohinga…, ka tiaki hei huinga taonga puoro AMI.

Whakakāngia te kōpeke oro o te panguru, ka huri i te pūtake o te sidechain mai i te tohu o te panguru ake ki te hongere pahū waewae. Whakahekea te paepae kia paku heke ai te kaha o te panguru ina tangi ana te pahū waewae anake. Ki te ngoikore tonu te panguru i te taki e whai ake nei, whakapotoa te wā tuku.

### [Te tohu rere me te tīmatanga](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-1)

Ko te tohu tuatahi o te tātaki te taki kaha. Ka rangona tonutia ngā pāwhiri ahakoa kua mutu te purei. Ina reri te pūhopu, ka tīmata anō te tatau i te wā tonu e whakatangihia ai te nota tuatahi.

I «Whakatangi», kōwhiria te 4/4 ka whakakā i te tātaki. Tatauria kia whā ngā pāwhiri, kātahi ka huri ki te 6/8. I te 6/8, e rua ngā nota hauwhā whai ira i ia tapa. Tirohia mēnā ka hoki tahi mai te tohu tuatahi me te pāwhiri tangi teitei.

### [Ngā wāhanga me ngā topenga](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-2)

I te ripanga «Ora», he wāhanga ia haupae, he hongere ia tīwae. Ka tohu te pūtau ki tētahi wāhi o te waiata taketake. Ka huri ki tētahi wāhanga he pūtau wātea tōna, ka mutu te hongere o taua pūtau.

Whakamutua te purei i tētahi waiata he maha ōna tapa. I «Ora», tirohia ngā hua o «Tūtohu wāhanga», kātahi ka hoatu. Mā «Whakakī aunoa» e tautuhi te taki tīmata me te roa hei whakakī i te pūtau wātea. Tīmatahia te haupae tuatahi, ka whakarite kia tīmata te tuarua i te tapa whai muri. Ka nuku te tohu purei i te huringa o te tapa. Pēhia tētahi pūtau, ko tōna hongere anake ka huri.

### [Te tāpiri whakaaturanga ki te whakaritenga](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-3)

Ka hopu a «Hopu whakaaturanga» i ngā whakawhitinga i tū tūturu. Mā «Tāpiri ki te whakariterite» ka tāpirihia ngā nota me ngā mana mō te kaha oro me te taurite mauī, matau ki te mutunga o te waiata. Ka rerekē pea te oro paoro me ngā oro inaki.

Whakakāngia a «Hopu whakaaturanga», ka whakatangi raupapahia kia rua ngā wāhanga. Whakahekea te rēreti ka hiki anō. Pēhia «Whakamutua katoa», kātahi ko «Tāpiri ki te whakariterite». Whakarongo ki ngā tapa kua tāpirihia. Wetekina te tāpiritanga i te mahi kotahi, ka mahia anō. Ka ngaro te whakaaturanga kāore i tāpirihia ina katia te waiata.

### [Ngā whakawhitinga pūoro kēmu](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-5)

Ka uru, ka puta ngā hongere i runga i te kaha o te kēmu. Tautuhia te wāhanga whai muri me te maha o ngā tāruarua, ka whakakā i te herenga. I te mutunga o te wāhanga ka peka te ara i runga i te kaha.

Whakakāngia a «Tūnga kēmu», ka tautuhi i te paepae pahū ki te 0.7. Hikina te kaha mai i te 0.6 ki te 0.7. Kia 2 ngā taki o te whakawhitinga. Whakatauritea a Linear rāua ko Ease o ngā ānau tekau. Whakarongo ki te kaha oro i waenga o te whakawhitinga «Pūngao pūmau», ka tirohia te taumata teitei. Mā ✦ e whakatangi he rangi poto kia kotahi te wā i runga i te pūoro o muri. Ka rangona te whakaritenga taunoa i te pūpurei noa.

[Te whakahaere wā-tūturu i te pūkaha](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Te whakatika i te teitei o te reo waiata](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-6)

I «Reo waiata», kawemai he waiata takitahi, ka kōwhiri i «Tātari aunoa». Ka puta te rārangi o te teitei tūturu o te reo me ngā poraka o ngā nota ūnga. Ka hipa ngā nota kāore i āta kitea me ngā nota poto iho i te 50 ms.

Tīpakohia aunoatia te kī pūoro, ka pēhi i «Whakatika aunoa». Tōia ngā poraka ki runga, ki raro, ka whakarite i te kaha whakatika me te wā whakawhiti. Ki te 100% te vibrato, ka mau tonu te wiri taketake. Whakatauritea te oro taketake me te oro kua whakatikaina, ka tāpiri i te hua ki tētahi hongere hou. Mā «Huri hei tuhipuoro» ka whakatangihia ngā nota ūnga e te taonga pūoro kua tīpakohia mai i te taki o nāianei.

### [Te wehe i ngā ara](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-7)

Ka wehe a HPSS i ngā oro pao me ngā oro toitū. Kāore e wehea ko te reo waiata anake. Ka whakamahi a ACE-Step Base i te tauira kua tāutatia ki tō pūrere hei whakatau tata i te ara i tīpakohia.

Kawemai he waiata kia kaua e roa ake i te 10 meneti. Whakarongo takitahitia ki ngā hua o HPSS. Mēnā kei a koe te tauira, tīpakohia ngā pahū anake, wehea, ka whakataurite i taua wāhi tonu. Ki te ngoikore te hua, pānuitia te whakatūpato. Ka uru pea ētahi oro taketake, ka ngaro rānei ētahi nota. Tāpirihia ngā ara e hiahiatia ana anake ki ngā hongere hou. Ka mau tonu i te aratau taunoa te wā me te takotoranga tīwharawhara o te oro taketake. Ki te ngoikore rawa te tohu AI, ka whakaaturia motuhaketia ngā kōwhiringa HPSS mō ngā pahū me te panguru, nā te tātari tohu anake. Kōwhiria ko ACE-Step anake kia rongo i te putanga o te tauira.

### [Te whare pukapuka me te tiri](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-8)

Rēhitatia he kōpaki ki «Āku kōnae» kia taea te rapu kōnae AMI, AMM, AML kei te taumata tuatahi o taua kōpaki. Ka tikiake hoki te ratonga whaimana i ngā kōnae hono, ka taki i te rahi me te SHA-256.

I te rārangi GitHub, tirohia te pūtake o Disco Shark me ngā tikanga whakamahi, kātahi ka tikiake. Ka tikiake ngātahitia a ArcadeBand. Tiakina ki tētahi ingoa kē i mua i te whakatika. Puritia te kōnae hei tiri me ngā kōnae hono ki te kōpaki kotahi. Tirohia ō motika tohatoha tae atu ki ngā taonga pūoro me ngā kupu waiata, ka tuhi i te pūtake me ngā tikanga. Ka hanga noa a «Waihanga kōpaki tiri…» i ngā tārua ki tō pūrere. Kāore he tukunga ake.

<a name="ai"></a>

### Te tito waiata me ngā rerenga puoro mā te atamai waihanga

Ki te rorohiko, whakatuwheratia te `AI → Tāuta me te hono…`. Ko te āheinga tūhono anake kei te mōkihi. Ka taea tonu te hopu, te whakatika me te purei puoro ahakoa kāore he tauira, he utauta ā-waho rānei.

[ACE Music](https://acemusic.ai) V1 Flash — Hei tito puoro hou kāore he reo waiata, hei whakatika rānei i tētahi wāhanga, tāutahia te [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases). Pānuitia te upoko 5 me te āpitihanga A o te [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Ina whakaae koe ki ngā tikanga me te tikiake, pēhia te `Tāuta Flash ki tēnei pūrere`, kātahi ko te `Tīmata, hono rānei`.

**Lego** — Hei tāpiri rangi, hei whakakapi wāhanga rānei, tirohia ngā tikanga mō te [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) me te [tauira taketake](https://huggingface.co/ACE-Music/acestep-v15-base). Kōwhiria te pūrere tātai me te wāhi tāuta, whakaaetia ngā tikanga, kātahi ka tāuta. Ka taea hoki te hono atu ki tētahi taiao kua tāutatia mā te kōwhiri i tōna kōpaki.

Ka tikiake tō pūrere i ngā tauira mai i ō rātou puna tohatoha whai mana. Kāore te raihana MIT o Amigo e kapi i ngā utauta me ngā tauira ā-waho. [AI · MCP](../../docs/ai-integration.md)

### Te tiaki me te tiritiri

Whakamutua te purei, ka kōwhiri i te `Katoa · Waiata` me te `Ranunga katoa` i te `Kōnae → Kaweake oro…`. Ki te tiaki hei MP3, WAV, FLAC, Ogg rānei, ka taea te whakarongo ahakoa kāore he Amigo.

I te Pepa pūoro, kōwhiria he hongere taonga puoro hei arokite i ngā whārangi A4. Kōwhiria te Whakauru ki te whānui, ka pāwhiri i te Tiaki PDF… kia tiakina ngā whārangi katoa o te wāhanga i tīpakohia hei kōnae PDF whakairoiro pere (vector). Ka whakaaturia te tuhinga puoro ki te taki 4/4 i runga i te tukutuku nota 1/16.

[Pātuhi](../../docs/playing.md#pc-키보드-연주) · [Whakatika nota](../../docs/playing.md#타임라인-탐색) · [Kupu waiata](../../docs/playing.md#곡-정보와-가사) · [Mixer](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Ka pā koe ki te piana, ki ngā pahū, ki te kitā panguru, ki te whio rānei, ka tīaho te wāhi i pāngia, ka puta te ingoa o te nota ki runga ake. Ina hangaia he taonga puoro hou, tāngia ngā rohe pā ki tō ake whakaahua. Hei whakatika i a koe e whakatangi ana, pēhia tonutia te pene rākau i te kokonga.

![Ka puta te C2 ina patua te pahū](../../docs/screenshots/instrument-drums.png)

### Te hopu i ngā pahū mā te waea

1. Tūhonotia te rorohiko me te waea ki te whatunga kotahi. Whakakāngia a `Tāuru → Whakaae ki ngā hononga` i Musician, ka pā ki `Hono ki Musician` i te waea, ka kōwhiri i te rorohiko. Kia hono, ka puta te oro i te rorohiko.
2. Me ōrite rawa ngā tau whakaū o ngā pūrere e rua, kātahi anō ka pēhi i te `Hono · Āe` ki te rorohiko.
3. Kōwhiria te waea i te `Tāuru → Whakatika rohe…`. Tautuhia te `Ūnga` ki te hongere Studio Kit, ka pēhi i te `Hoatu`.
4. Whakatuwheratia te huinga pahū ki te waea, ka pēhi i te pātene hopu i te aratau `Whakatangi` o Musician. Ka tīmata te hopunga i te patunga tuatahi.

Ki te rorohiko, ka tuwhera te taupānga ki te pūtirotiro taunoa. Ka tiakina ngā taonga puoro nāu i hanga ki taua pūtirotiro.

### [Te whakatangi tahi mā te waea](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#learn-4)

Ahakoa kua whakaaetia te hononga ki te rorohiko, ka noho weto tonu ngā whakaaetanga papa i te tīmatanga. Ko te hongere tuatahi i tohaina ka tīpakohia aunoa. Mā te mana katoa ka taea hoki te huri wāhanga me te whakamutu i te katoa.

Honoa a Amigo Instrument ka tuku whakaaetanga mō te hongere kotahi anake. I te waea, huakina «Papa ora», pēhia he pūtau ka nuku i te rēreti. Tirohia i te rorohiko mēnā ko taua hongere anake i huri. Tirohia anō te tahora ina hono anō, ka tautuhi anō i ngā whakaaetanga mō ia pūrere hou.

[Taonga pūoro](../../docs/playing.md#터치-악기) · [Tāuru](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Tikiake i te [Parallax Postcard](../../samples/modules/parallax-postcard.amm), ka whakatuwhera mā te pātene kōpaki. Ka tīaho ngā nota ina whakawhiti i te rārangi waenga. I tua atu i te AMM, ka taea te whakarongo ki te MIDI, MOD, XM, S3M me te IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Mātakitaki i te ataata whakatangi · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Mātakitaki i te ataata whakatangi · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Whakatuwheratia te rārangipāpāho i te Amigo Player, ka tāpiri waiata. Tōia ngā haupae kia tika te raupapa, ka tiaki hei AML. Mēnā he ara whanaunga ngā ara i te rārangi, puritia te hanganga o ngā kōpaki, ka tuku tahi i te rārangi me ngā kōnae AMM me ngā huinga AMI kua honoa. Ki te hipa te purei aunoa i tētahi waiata, waiho te atatohu ki runga i te ata whakatūpato kia kitea ai te take.

Tāpirihia ngā waiata ki te rārangi mā te +, ka whakakā i te tukurua, i te purei matapōkere rānei. Ka taea te tiaki i te rārangi mai i te tahua. Ina whakatuwheratia he AML, ka whakakapia te rārangi o nāianei, ka tīmata te purei i te waiata tuatahi.

Ki te rorohiko, pāwhiritia te pātene matau o te kiore. Ki Android, pēhia tonutia te pātene whakatuwhera. → `Tiaki rārangi…`

Ki Android, ka haere tonu te puoro ahakoa kua maukati te mata. Whakahaerehia te purei i te mata maukati. Hei whakamutu, katia a Player i te rārangi taupānga kātahi nei ka whakamahia.

## Whakarongo ki ngā waiata tauira

Kei ia kōnae AMM ngā taonga puoro katoa. Kia kotahi noa te kōnae hei whakarongo mā Player, hei whakatika rānei mā Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — Ka tauutuutu te whakatangi o te banjo me ngā pahū maitai i tēnei waiata Kirihimete. Whāia ngā kupu i te reo Ingarihi me te reo Kōrea.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Haere mā runga motokā i te takutai i te pō, me te tangi o te panguru me ngā whakatangi hiko o tēnei waiata city pop.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — Ka waiata te karanete ki te manawataki o te wāra piana. Ka tīaho ngā kupu, kia kotahi te kūoro i ia wā.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Whakarongo ki te celesta me ngā aho ka tīkaria i tēnei kanikani nō The Nutcracker. Ka puta he whakamārama mō ia wāhanga.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — Ka whakatangi te oboe i te rangi matua, ko te hapa hei hoa. Tūhuratia ngā hongere 25 o te whakaaturanga tuarua.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — Ka whakautu te whakatangi hiko ki ngā taki kōaro o te panguru.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — Ka rangona te ōkana i waenga i ngā taki, i runga i te paparanga oro tīwharawhara.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Whakarongo takitahi ki ngā taonga puoro e 70. Ka kitea ngā ingoa i ngā kupu waiata.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — I te 0:58 ka paheke whakarunga te rangi matua.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — I te 1:31 ka mutu te pahū panguru, ka toe te panguru me te tira waiata.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — Ka tākaro tauutuutu te kitā me ngā pere i ngā pae tuatahi e waru.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Tiakina tēnei rārangipāpāho me ngā waiata e toru kei runga tata ake ki te kōpaki kotahi.

[Ngā pūtake me ngā tikanga whakamahi mō ia waiata](../../MUSIC.md)

## Ko ēhea kōnae hei pupuri māku?

| Kōnae | Whakamahinga         | Ngā mea hei pupuri tahi                                                                     |
|-------|----------------------|---------------------------------------------------------------------------------------------|
| AMM   | Waiata hei whakatika | Ki te hono koe i tētahi taonga puoro ā-waho, ka hiahiatia tōna kōnae AMI.                   |
| AMI   | Huinga taonga puoro  | Puritia ngā ara whanaunga o te waiata me te huinga taonga puoro.                            |
| AML   | Rārangipāpāho        | Ko ngā ara ki ngā waiata anake kei roto, nō reira me pupuri hoki ngā kōnae puoro.           |
| AMR   | Hītori whakatika     | Whakatakotoria ki te taha o te kōnae AMM he ōrite te ingoa kia whakahokia mai ai te hītori. |

> Ki te kore koe e hiahia ki te hītori whakatika, ka āhei koe ki te muku i te AMR anake. Ka taea tonu te purei me te whakatika i te waiata kua tiakina ki te AMM.

Hei tuku i te waiata me ngā taonga puoro ā-waho i roto i te kōnae kotahi, kōwhiria te `Kōnae → Tiaki tārua me ngā tīpako oro…`.

## Ina hiahia āwhina koe

- Ki te kore he tangi, pāwhiritia te wāhi kei waho o te āpure kuputuhi, ka whakatangi anō. Whakamātauria te tautuhinga Taunoa o te pūrere i te Oro → Huaputa. Tirohia ēnei i tēnei raupapa, ko te Kaha oro matua kei runga, ko te Whakangū katoa i te 00 Mana waiata, ko ngā pātene Whakangū·Takitahi o te hongere, kātahi ko te pūrere whakaputa oro o te pūnaha whakahaere.
- I te kaiwhakahaere kōnae, whakatuwheratia te kōnae AMM, kōwhiria rānei te Amigo Player hei taupānga hei tiritiri atu. Ki te kore te taupānga e kitea i te rārangi, whakamahia te pātene kōpaki o te pūpurei. Ki te puta he whakatūpato i te rārangipāpāho AML, pēhia tonutia taua rārangi, ka tuku whakaaetanga kia uru atu ki te kōpaki waiata mā te Hono kōpaki puoro…. Ka haere tonu te purei ina whakawetohia te mata. Ka taea te whakatā, te puta atu rānei mā te kāri pāpāho i ngā whakamōhiotanga. Tērā pea he rerekē ngā pātene i tēnā pūrere, i tēnā pūrere.
- Ki te hē tētahi whakatikanga, wetekina mā te Ctrl+Z, kōwhiria rānei te wāhi hei hokinga māu i te `Whakatika → Hītori`.
- Ki te kitea ko ngā mōhiohio anake mō te waiata, mō te ataata rānei ki GitHub, pēhia te pātene tikiake.

## Te ako mā te pūtirotiro

- [Pukapuka ārahi](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=mi) — Tūhuratia te mata whakatika i a koe e mātakitaki ana i te ataata whakatangi.
- [Akoranga](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=mi) — Whāia ngā hipanga 8 o te hākoritanga mai i te pēhi pātuhi ki te tiaki waiata.
- [Rapu taonga puoro](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Kimihia te momo tangi e hiahiatia ana, ka tikiake i te huinga taonga puoro AMI.

Hei tiro tuimotu, wetekina te [ZIP o te pātaka waehere katoa](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip), ka whakatuwhera i te `index.html`, te `tutorial.html` me te `instruments.html` mai i te kōpaki `docs/guide` ki tō pūtirotiro. Puritia te hanganga o ngā kōpaki kia pai ai te purei o ngā ataata me ngā waiata whakaharatau.

[Kaupapahere tūmataiti](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Te whakawhanake me te hanga](../../README.dev.md)
