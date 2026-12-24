# Suite Amigo · 0.3.0

[한국어](../../README.md) · [English](../../README.en.md) · [Todos los idiomas](../../docs/readme/README.md) · **Español**

Toca la batería en el teléfono y añade una melodía con el teclado del ordenador. Puedes crear tu primera canción aunque no tengas instrumentos.

Usa la versión 0.2.0 o posterior para abrir archivos AMI y AMM en los que varios instrumentos comparten las mismas muestras de sonido. Algunas capturas de pantalla son de la versión 0.1.4.

[Descargar instaladores](https://github.com/Baram-InfoTech/Amigo_Musician/releases) · [Grabar tu primera interpretación](#first-take) · [Interpretación y edición](../../docs/playing.md) · [Capturas por plataforma](../../docs/screenshots/README.md)

[Guía de uso](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=es) · [Buscar instrumentos](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) · [Política de privacidad](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en)

[Licencia del código](../../LICENSE) · [Condiciones de uso de la música y los instrumentos](../../MUSIC.md) · [Avisos sobre las fuentes tipográficas](../../assets/Korean-font-LICENSE.txt)

## ¿Qué aplicación abro?

- [Amigo Musician](#musician) — Crea instrumentos y añade un acompañamiento a tu melodía.
- [Amigo Instrument](#instrument) — Toca el piano o la batería en el teléfono.
- [Amigo Player](#player) — Escucha canciones y crea listas de reproducción.

## Instalación

El paquete de escritorio reúne las tres aplicaciones. En Android, Instrument y Player aparecen por separado.

- **Windows 10/11** — Instala el paquete MSI de 64 bits e inicia las aplicaciones desde el menú Inicio. Si usas la versión portátil, extrae todo el contenido del ZIP antes de ejecutarla.
- **Linux** — En Ubuntu, usa el PPA o el paquete DEB. Abre el paquete Flatpak con el gestor de software.
- **Android 8+** — Abre el APK en la carpeta de descargas para instalarlo.

### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)

[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — El PPA oficial permite instalar las tres aplicaciones a la vez. También ofrece versiones alfa.

```sh
sudo add-apt-repository ppa:baram-infotech/amigo
sudo apt update
sudo apt install amigo-suite
```

Si no dispones del comando `add-apt-repository`, ejecuta primero `sudo apt update` y luego `sudo apt install software-properties-common`.

Inicia las aplicaciones desde el menú de aplicaciones. En adelante, usa el actualizador de software de Ubuntu y consulta la versión instalada y la candidata con `apt policy amigo-suite`.

### Usar una sola aplicación en Linux · AppImage x86_64

Guarda la AppImage de la aplicación que quieras, dale permiso de ejecución y haz doble clic en ella. Para añadirla al menú de aplicaciones y a la lista «Abrir con» del gestor de archivos, ajusta el nombre del archivo y ejecuta estos comandos en la carpeta de descargas.

```sh
chmod +x Amigo-Player-0.3.0-x86_64.AppImage
./Amigo-Player-0.3.0-x86_64.AppImage --desktop-integration
```

Puedes quitar esas entradas con el mismo comando. Si no aparece el cuadro de diálogo, usa `--integrate` para añadirlas y `--unintegrate` para quitarlas. Si mueves o sustituyes el archivo, vuelve a registrarlo. [Ejecutar sin FUSE](../../README.dev.md#linux-appimage)

## Cambiar el idioma de la interfaz

Al principio se usa el idioma del sistema. El cambio se aplica de inmediato a cada aplicación y se conserva al volver a abrirla. La primera opción restablece la selección automática.

- **Amigo Musician** — `Ajustes → Idioma / Language`
- **Amigo Player** — En el ordenador, haz clic derecho. En Android, mantén pulsado el botón de abrir. → `Idioma / Language`
- **Amigo Instrument** — Elige el idioma en la parte superior de la biblioteca de instrumentos.

Los títulos de las canciones, las letras y los nombres que des a los instrumentos no cambian. Algunos mensajes aparecen en inglés o coreano. La traducción al quenya es experimental.

<a name="musician"></a>

## Amigo Musician

**Linux · Windows**

Graba una palmada y toca ese sonido con el teclado. Si grabas el piano y la batería en canales separados, podrás volver a tocar la batería o cambiar su volumen sin alterar el piano.

[ACE Music](https://acemusic.ai) · [Crear canciones y frases con IA](#ai)

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#demo-musician">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Timeline.svg">
    <img src="../../docs/guide/videos/Timeline-preview.webp" width="840" alt="Ver el vídeo de la interpretación · Jingle Bells (1:03)">
  </picture>
</a>

[Ver el vídeo de la interpretación · Jingle Bells (1:03)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#demo-musician) · [MP4 · 8.2 MiB](../../docs/guide/videos/AmigoTimeline.mp4)

<a name="first-take"></a>

### Grabar tu primera interpretación

[First Light · AMM](../../examples/first-light.amm) · [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=es)

1. **Abre la canción de práctica** — Descarga la versión de First Light con el instrumento incluido en el enlace de arriba. En Archivo → Abrir canción…, elige first-light.amm para cargar el canal Melody y el instrumento Bell keys.
2. **Escucha tres notas musicales** — En Instrumento, selecciona Bell keys y comprueba la asignación Q=C4. Pulsa y suelta Q, E y T en orden. Observa el cursor de reproducción en la forma de onda y comprueba C4, E4 y G4 en el teclado.
3. **Añade un canal de grabación** — En Tocar, pulsa + Canal en la lista de canales. Selecciona el nuevo canal y comprueba que el campo del instrumento muestre Bell keys. Ambos canales usan el mismo timbre y el nuevo canal aún no tiene notas.
4. **Graba desde la primera nota** — Selecciona el nuevo canal, fija el pulso inicial en 0 y activa Cuantizar al grabar. Pulsa ● Grabar para esperar la primera nota. Toca Q, E y T a intervalos de un pulso y pulsa ■ Parar. Quedan tres bloques.
5. **Arrastra y redimensiona una nota** — En la vista horizontal de Editar, arrastra el centro del bloque G4 medio pulso hacia la derecha para que empiece en el pulso 2.5. Arrastra el borde derecho hasta que la nota dure un pulso. Pulsa Ctrl+Z y luego Ctrl+Y para deshacer y rehacer el cambio de duración.
6. **Guarda tu toma** — Elige Archivo → Guardar como…, escribe my-first-take.amm y guarda la canción. Este ejemplo incluye el instrumento en el archivo. Mantén la canción abierta hasta que guardes el historial de edición.
7. **Conserva una rama del historial de edición** — Con el mismo proyecto aún abierto, elige Archivo → Guardar historial de edición…. Guarda el historial como my-first-take.amr junto a la canción que acabas de crear. El archivo AMM contiene la canción y el archivo AMR guarda el historial para pasar de una versión a otra.
8. **Exporta los cuatro primeros pulsos a WAV** — Elige Archivo → Exportar audio…. Selecciona WAV, estéreo y Selección, e introduce 0 como inicio y 4 como fin. Elige Mezcla completa y pulsa Exportar… para guardar my-first-take.wav.

### Componer y arreglar a partir de cuatro compases

`Archivo → Nueva canción` · Studio Kit / Studio Piano

1. Con la reproducción detenida, pulsa F8 y abre `Componer`. En Studio Kit, divide un compás en 16 pasos. Coloca C2 en los pasos 1, 5, 9 y 13, y D2 en el 5 y el 13. Copia el compás tres veces más.
2. En Studio Piano, introduce C · G · Am · F con cuatro tiempos por acorde y prueba a tocarlos como arpegios. También puedes pedir sugerencias de acordes que encajen con la melodía.
3. En el arreglo, las frases vinculadas cambian a la vez. Para modificar solo la última, arrástrala con Ctrl pulsada y crearás una copia independiente.
4. Une los clips de audio que se solapen con un fundido cruzado. Puedes grabar por separado varias entradas de un dispositivo y elegir la toma que prefieras para cada una.
5. Crea sonidos mediante síntesis analógica, FM o por tabla de ondas. Elige entre diez curvas para dar forma a los cambios de timbre o volumen.
6. En el canal maestro, analiza la sonoridad integrada y el pico real de toda la canción y compara los resultados con los del original.

[Componer](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#studio-1) · [Arreglo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#studio-2) · [Sintetizador](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#studio-3)

### Instrumento · Mezclador

Abre un archivo AMI, SF2 o SF3 con Importar instrumentos…, marca los preajustes que quieras y pulsa Selección · Añadir. Aquí también puedes extraer instrumentos de archivos de tracker. Selecciona los sonidos que hayas creado en Exportar banco… y guárdalos como banco AMI.

Activa el compresor del bajo y cambia la fuente de la cadena lateral de su propia señal al canal del bombo. Baja el umbral hasta que el volumen del bajo disminuya ligeramente solo cuando suene el bombo. Si el volumen sigue bajo en el siguiente pulso, acorta el tiempo de liberación.

### [Compás y punto de inicio](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-1)

La primera marca del metrónomo señala el tiempo fuerte. El clic sigue sonando aunque la reproducción esté detenida. Si la grabación está en espera, la cuenta se reinicia al tocar la primera nota.

En «Tocar», elige 4/4 y activa el metrónomo. Cuenta cuatro clics y cambia a 6/8. En 6/8, dos negras con puntillo forman un compás. Comprueba que la primera marca y el clic agudo vuelvan a coincidir.

### [Escenas y clips](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-2)

En la cuadrícula de «En vivo», cada fila es una escena y cada columna, un canal. Las celdas remiten a pasajes de la pieza original. Una celda vacía detiene ese canal al cambiar de escena.

Detén una pieza de varios compases. En «En vivo», pulsa «Sugerir escenas», revisa el resultado y pulsa «Aplicar sugerencia». Para llenar una celda vacía, usa «Autocompletar» y ajusta el pulso inicial y la duración. Lanza la primera fila y programa la segunda para el compás siguiente. El indicador de reproducción cambia de fila al empezar el compás. Si pulsas una sola celda, solo cambia ese canal.

### [De la actuación al arreglo](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-3)

«Grabar actuación» registra las transiciones que llegan a ejecutarse. «Añadir al arreglo» añade notas y controles de volumen y panorámica al final de la pieza. La reverberación y los sonidos superpuestos pueden variar.

Activa «Grabar actuación» y toca dos escenas seguidas. Baja y sube el fader. Pulsa «Detener todo» y luego «Añadir al arreglo». Escucha los compases añadidos, deshaz la operación en un solo paso y vuelve a hacerla con «Rehacer». Al cerrar la pieza se pierden las actuaciones que no hayas añadido.

### [Transiciones en la música de juegos](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-5)

Los canales entran y salen según la intensidad. Si eliges la escena siguiente, fijas las repeticiones y activas la condición, la intensidad determina qué camino seguir al final de la escena.

Activa «Estado del juego» y fija el umbral de la batería en 0.7. Sube la intensidad de 0.6 a 0.7. Ajusta la transición a 2 pulsos y compara Linear y Ease entre las diez curvas disponibles. Escucha el volumen a mitad de la transición con «Potencia constante» y comprueba los picos. Pulsa ✦ para tocar una frase breve una sola vez sobre la música de fondo. En el reproductor normal se oye el arreglo predeterminado.

[Control en tiempo real desde el motor](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-9) · [Godot · Unity · Unreal](../../engines/README.md)

### [Afinación de la voz](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-6)

En «Voz», importa una voz solista y pulsa «Analizar automáticamente» para ver la curva de afinación real y los bloques de las notas de destino. Se omiten las notas de menos de 50 ms y las de detección dudosa.

Selecciona la tonalidad automáticamente y pulsa «Corregir automáticamente». Arrastra los bloques hacia arriba o abajo y ajusta la intensidad de corrección y el tiempo de transición. El vibrato al 100% conserva la oscilación original. Compara la voz original con la corregida y añade la versión corregida a un canal nuevo. Con «Convertir en notas», el instrumento elegido toca las notas de destino desde el pulso actual.

### [Separación de partes](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-7)

HPSS separa los sonidos percusivos de los sostenidos. No aísla la voz. ACE-Step Base usa el modelo instalado en el equipo para estimar la parte elegida.

Importa una pieza de hasta 10 minutos y escucha por separado los resultados de HPSS. Si tienes el modelo, separa solo la batería y compara el mismo pasaje. Si el resultado es débil, revisa el aviso. Pueden quedar restos de la mezcla original o faltar notas. Añade solo las partes que necesites a canales nuevos. El modo predeterminado conserva el tiempo y la imagen estéreo originales. Si la señal de la IA es muy débil, la batería y el bajo se proponen por separado como estimaciones HPSS basadas solo en el análisis de la señal. Para oír solo el resultado del modelo, pulsa el botón «ACE-Step».

### [Biblioteca y uso compartido](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-8)

Registra una carpeta en «Mis archivos» para buscar archivos AMI, AMM y AML directamente en ella. Las descargas oficiales incluyen los archivos vinculados y verifican el tamaño y el hash SHA-256.

En la lista de GitHub, consulta la procedencia y las condiciones de uso de Disco Shark y descárgalo. ArcadeBand también se descarga. Usa «Guardar como» para editar una copia con otro nombre. Pon los archivos que vayas a compartir y los vinculados en la misma carpeta. Comprueba que tengas permiso para distribuir también los instrumentos y las letras, e indica la procedencia y las condiciones. «Crear carpeta compartida…» solo crea copias locales. No sube nada a la red.

<a name="ai"></a>

### Crear canciones y frases con IA

En el ordenador, abre `AI → Instalación y conexión…`. Solo se incluyen las funciones de integración. Puedes grabar, editar y reproducir sin modelos ni herramientas externas.

[ACE Music](https://acemusic.ai) V1 Flash — Instala la interfaz de línea de comandos [CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases) para crear una pieza instrumental o editar partes. Lee el artículo 5 y el apéndice A de la [Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE). Acepta las condiciones y la descarga, y pulsa primero `Instalar Flash localmente` y después `Iniciar o conectar`.

**Lego** — Para añadir una melodía o modificar un pasaje, consulta las condiciones de [ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5) y del [modelo base](https://huggingface.co/ACE-Music/acestep-v15-base). Elige el dispositivo de cálculo y la ubicación de instalación, acepta las condiciones e inicia la instalación. Puedes vincular un entorno existente seleccionando su carpeta.

Los modelos se descargan directamente en tu dispositivo desde las fuentes oficiales. La licencia MIT de Amigo no se aplica a las herramientas externas ni a los modelos. [AI · MCP](../../docs/ai-integration.md)

### Guardar y compartir

Detén la reproducción y elige `Canción completa` y `Mezcla completa` en `Archivo → Exportar audio…`. Guarda la canción en MP3, WAV, FLAC u Ogg para escucharla sin Amigo.

En Partitura, elige un canal de instrumento para ver las páginas A4. Elige Ajustar al ancho y pulsa Guardar PDF… para guardar todas las páginas de la parte seleccionada en un PDF vectorial. La partitura se muestra en compás de 4/4 con una cuadrícula de semicorcheas (1/16).

[Teclas](../../docs/playing.md#pc-키보드-연주) · [Editor de notas](../../docs/playing.md#타임라인-탐색) · [Letra](../../docs/playing.md#곡-정보와-가사) · [Mezclador](../../docs/playing.md#믹서와-곡선-편집)

<a name="instrument"></a>

## Amigo Instrument

**Android · Linux · Windows**

Al tocar el piano, la batería, el bajo o la flauta, la zona que tocas se ilumina y el nombre de la nota aparece arriba. Al crear un instrumento, dibuja zonas táctiles sobre una foto tuya. Mientras tocas, mantén pulsado el lápiz de la esquina para editar.

![Indicación de C2 al tocar la batería](../../docs/screenshots/instrument-drums.png)

### Grabar la batería con el teléfono

1. Conecta el ordenador y el teléfono a la misma red. Activa `Entradas → Aceptar conexiones` en Musician, pulsa `Conectar a Musician` en el teléfono y elige el ordenador. Una vez conectados, el sonido sale por el ordenador.
2. Pulsa `Aceptar conexión` en el ordenador solo si los números de confirmación de ambos dispositivos coinciden.
3. Elige el teléfono en `Entradas → Zona · Editar…`. En `Destino`, selecciona el canal Studio Kit y pulsa `Aplicar`.
4. Abre la batería en el teléfono y pulsa el botón de grabación en el modo `Tocar` de Musician. La grabación comienza con el primer golpe.

En el ordenador, Instrument se abre en el navegador predeterminado. Los instrumentos que crees se guardan en ese navegador.

### [Tocar en grupo con el móvil](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#learn-4)

Aunque aceptes la conexión en el PC, el control de los pads está desactivado de forma predeterminada. La selección automática usa el primer canal asignado. El acceso total también permite cambiar de escena y detener todos los canales.

Conecta Amigo Instrument y da acceso a un solo canal. En el móvil, abre «Pads en vivo», pulsa una celda y mueve el fader. Comprueba en el PC que solo cambie ese canal. Revisa la distribución al reconectar y vuelve a asignar permisos a cada dispositivo nuevo.

[Instrumento](../../docs/playing.md#터치-악기) · [Entradas](../../docs/playing.md#여러-장치로-합주하기)

<a name="player"></a>

## Amigo Player

**Android · Linux · Windows**

Descarga [Parallax Postcard](../../samples/modules/parallax-postcard.amm) y abre la canción con el botón de la carpeta. Las notas se iluminan al cruzar la línea central. Además de AMM, puedes escuchar archivos MIDI, MOD, XM, S3M e IT.

<a href="https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#demo-player">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="../../docs/guide/videos/Player.svg">
    <img src="../../docs/guide/videos/Player-preview.webp" width="610" alt="Ver el vídeo de la interpretación · Bayshore, 22:00 (3:39)">
  </picture>
</a>

[Ver el vídeo de la interpretación · Bayshore, 22:00 (3:39)](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es#demo-player) · [MP4 · 25.5 MiB](../../docs/guide/videos/AmigoPlayer.mp4)

Abre la lista de reproducción en Amigo Player y añade canciones. Arrastra las filas para ordenarlas y guarda la lista como AML. Si la lista usa rutas relativas, conserva la estructura de carpetas y envíala junto con los archivos AMM y los bancos AMI vinculados. Si la reproducción automática omite una canción, pasa el cursor sobre el icono de advertencia para ver por qué.

Añade canciones a la lista con + y activa la repetición o la reproducción aleatoria. Puedes guardar la lista desde el menú. Al abrir un archivo AML, se sustituye la lista actual y comienza la reproducción desde la primera canción.

En el ordenador, haz clic derecho. En Android, mantén pulsado el botón de abrir. → `Guardar lista…`

En Android, la música sigue sonando al bloquear la pantalla. Controla la reproducción desde la pantalla de bloqueo y cierra Player en las aplicaciones recientes para salir.

## Escucha las canciones de ejemplo

Cada AMM incluye sus instrumentos. Descarga un solo archivo para escucharlo en Player o editarlo en Musician.

- [Jingle Bells](../../samples/modules/jingle-bells-banjo-steel.amm) (6.2 MB) — El banjo y los tambores metálicos se alternan en este villancico. Sigue la letra en inglés y coreano a la vez.
- [Bayshore, 22:00](../../samples/modules/bayshore-2200.amm) (7.5 MB) — Recorre la costa de noche al ritmo del bajo y los sintetizadores de este tema de city pop.
- [Hymn of Death](../../samples/modules/saui-chanmi.amm) (9.6 MB) — El clarinete canta sobre un vals de piano. La letra cambia de color sílaba a sílaba.
- [Dance of the Sugar Plum Fairy](../../samples/modules/sugar-plum-fairy.amm) (56.7 MB) — Sigue los comentarios a medida que suenan la celesta y las cuerdas en pizzicato del ballet El cascanueces.
- [Swan Lake · Scene from Act II](../../samples/modules/swan-lake-scene.amm) (89.2 MB) — El oboe presenta el tema sobre el arpa. Explora las 25 pistas de la escena del segundo acto.
- [Switchyard at Dawn](../../samples/modules/switchyard-at-dawn.amm) (0.7 MB) — El sintetizador responde a un bajo sincopado.
- [Parallax Postcard](../../samples/modules/parallax-postcard.amm) (0.8 MB) — El órgano toca a contratiempo sobre un colchón estéreo.
- [Tracker Three · Solo Demo](../../samples/modules/tracker-three-solo.amm) (1.5 MB) — Escucha 70 instrumentos uno a uno. Sus nombres aparecen en la letra.
- [Night Relay](../../samples/modules/night-relay.amm) (0.5 MB) — En 0:58 la melodía sube con un deslizamiento.
- [Glass Orbit](../../samples/modules/glass-orbit.amm) (0.5 MB) — En 1:31 el bombo se detiene y quedan el bajo y el coro.
- [Letters on the Wind](../../samples/modules/letters-on-the-wind.amm) (0.2 MB) — La guitarra y las campanas se alternan en los primeros ocho compases.
- [Light Routes · AML](../../samples/modules/light-routes.aml) (113 B) — Guarda esta lista y las tres pistas justo encima en la misma carpeta.

[Fuentes y condiciones de uso de cada pieza](../../MUSIC.md)

## ¿Qué archivos debo conservar?

| Archivo | Uso                   | Qué guardar con él                                                                           |
|---------|-----------------------|----------------------------------------------------------------------------------------------|
| AMM     | Canción editable      | Si has vinculado instrumentos externos, necesitas el archivo AMI correspondiente.            |
| AMI     | Banco de instrumentos | Mantén las rutas relativas entre la canción y el banco de instrumentos.                      |
| AML     | Lista de reproducción | La lista solo contiene las rutas de las canciones. También necesitas los archivos de música. |
| AMR     | Historial de edición  | Coloca este archivo junto al AMM del mismo nombre para restaurar el historial.               |

> Si ya no necesitas el historial de edición, puedes borrar solo el AMR. Podrás seguir escuchando y editando la canción guardada en el AMM.

Para enviar la canción con los instrumentos externos en un solo archivo, selecciona `Archivo → Guardar copia con muestras…`.

## Ayuda

- Si no oyes nada, haz clic fuera del campo de texto y vuelve a tocar. Prueba a aplicar Predeterminado del dispositivo en Audio → Salida. Comprueba por orden Volumen general en la parte superior, Silenciar todo en 00 Comandos de canción, los botones Silenciar·Solo del canal y el dispositivo de salida de audio del sistema operativo.
- En el gestor de archivos, abre el archivo AMM o elige compartirlo con Amigo Player. Si la aplicación no aparece en la lista, usa el botón de la carpeta de Player. Si una lista de reproducción AML muestra una advertencia, mantenla pulsada y concede acceso a la carpeta de canciones mediante Vincular carpeta de música…. La reproducción continúa cuando cierras la pantalla. Puedes pausar la reproducción o salir desde la tarjeta multimedia de las notificaciones. Los botones disponibles pueden variar según el dispositivo.
- Si te equivocas al editar, deshaz el cambio con Ctrl+Z o elige en `Editar → Historial` el punto al que quieres volver.
- Si GitHub solo muestra la información de la canción o del vídeo, pulsa el botón de descarga.

## Aprender en el navegador

- [Guía de uso](https://baram-infotech.github.io/Amigo_Musician/index.html?lang=es) — Explora el editor mientras ves los vídeos de las interpretaciones.
- [Tutorial](https://baram-infotech.github.io/Amigo_Musician/tutorial.html?lang=es) — Sigue los 8 pasos de la animación, desde la primera pulsación del teclado hasta guardar la canción.
- [Buscar instrumentos](https://baram-infotech.github.io/Amigo_Musician/instruments.html?lang=en) — Busca el timbre que quieras y descarga el banco de instrumentos AMI.

Para consultar el material sin conexión, descomprime el archivo [Repositorio completo en ZIP](https://github.com/Baram-InfoTech/Amigo_Musician/archive/refs/heads/main.zip) y abre `index.html`, `tutorial.html` y `instruments.html` de la carpeta `docs/guide` en el navegador. Conserva la estructura de carpetas para que funcionen los vídeos y las piezas de práctica.

[Política de privacidad](https://baram-infotech.github.io/Amigo_Musician/privacy.html?lang=en#en) · [Desarrollo y compilación](../../README.dev.md)
