# StemRuner

Reproductor de práctica para músicos: importa una canción, marca un tramo A-B sobre la
forma de onda, lo repite en bucle y cambia la velocidad sin tocar el tono. Los tramos se
guardan con nombre como *fragmentos* de cada canción.

Fase 1 hecha: biblioteca (mp3/flac/wav/m4a/mp4/mov), forma de onda navegable con zoom, selección
A-B con bucle, velocidad 0.25×–2× con preservación de tono, fragmentos con nombre por canción
(dibujados sobre la onda) y metrónomo. Si la canción trae vídeo, sus imágenes se ven
sincronizadas, acopladas sobre las pistas o en una ventana flotante. Fase 2 (separación de
stems con python-audio-separator) aún no está.

## Uso

- **Añadir canciones…**: elige uno o varios mp3/flac/wav/m4a o un vídeo mp4/mov. La lista muestra el
  artista/carpeta, la duración, cuántos fragmentos tiene y cuándo se añadió.
- **YouTube**: pega la URL de una canción o de un vídeo y descárgala sin salir de la
  app. Usa el **yt-dlp** del `PATH` o, si no hay, la copia portátil de StemRuner. En
  **Ajustes → YT-DLP** puedes comprobarlo o pulsar **Instalar yt-dlp**: descarga el
  `yt-dlp.exe` oficial de la última versión en `%LOCALAPPDATA%\StemRuner\bin`, comprueba su
  SHA-256 contra la lista oficial y lo valida antes de usarlo, sin tocar el `PATH` ni el
  resto del sistema. Esa pestaña enlaza al repositorio de yt-dlp para más información. Elige
  **Solo audio** (**m4a**, **mp3** o **flac**, sin
  convertir ni ffmpeg) o **Vídeo MP4** (vídeo+audio; necesita **ffmpeg** en el `PATH`); la
  elección se recuerda. Guarda en `Descargas\StemRuner` (se puede cambiar en esa pestaña) y lo
  añade a la biblioteca al terminar. Solo una URL por descarga. El vídeo prefiere H.264/AAC
  (hasta 1080p); si la URL solo ofrece AV1/VP9, el panel puede no pintarlo sin el códec de
  Windows, y si no hay vídeo disponible se descarga solo el audio.
- **Vídeo**: si la canción trae imágenes, el botón **Vídeo** de la cabecera abre un panel 16:9 sobre
  las pistas (arrastra el tirador de debajo para cambiar su altura). Al pasar el ratón por encima
  aparecen **Desacoplar**, que lo lleva a una ventana flotante, y la ✕ para ocultarlo. Esa
  ventana se mueve por su barra, se redimensiona por la esquina, se **minimiza** a la barra y se
  **maximiza** sobre el taller; **Acoplar** la devuelve a su sitio. El vídeo sigue al audio: play,
  pausa, salto, velocidad y bucle A-B.
- **Arrastra archivos** mp3/flac/wav/m4a/mp4/mov desde el Explorador a cualquier punto de la ventana: la ventana
  se ilumina y, al soltar, se añaden a la biblioteca y se carga el último.
- **Buscar o filtrar…** busca por título o artista; los chips ordenan o filtran: **Todas**,
  **Con fragmentos**, **Artista** (por carpeta) y **Fecha** (lo último añadido arriba).
- Arrastra sobre la onda para marcar A-B; un clic corto mueve la posición. Después puedes
  agarrar cualquiera de los dos extremos (las asas de arriba y abajo, el cursor cambia a ↔
  encima de ellas) para mover solo A o solo B, o poner cada punto con los botones **A** y **B**
  del transporte, que lo marcan en el punto exacto del cursor de reproducción (los dos puntos se
  conservan; si el nuevo queda antes del otro, se ordenan solos).
- **Vista general**, encima de la onda: el mini-mapa de la canción entera con los fragmentos en
  su color y la ventana visible. Arrastra en él para moverte; `−`, el número del zoom y `+`
  acercan o alejan (un clic en el número vuelve a la canción entera).
- **Rueda** desplaza la canción, **Ctrl+rueda** acerca o aleja la onda en el puntero (también
  `Ctrl+ +` y `Ctrl+ −`), **Mayús+rueda** o la rueda lateral desplazan de lado y **arrastrar
  con el botón central** mueve la canción bajo la vista, como un mapa. Un clic en un fragmento
  de la onda acerca a su tramo. Puedes marcar A-B también **mientras suena**: al soltar, el
  bucle pasa al tramo nuevo y la reproducción sigue sin cortarse.
- **Transporte**: `⏮` vuelve al inicio del tramo, `-5s` / `+5s` saltan cinco segundos y el
  botón azul reproduce o pausa (al lado lleva el atajo real). **Bucle A-B** repite el tramo.
  `Espacio` reproduce o pausa, `←`/`→` mueven 2 s, `Esc` borra A-B.
- **Velocidad de práctica** (tono preservado): los chips 0.25 / 0.50 / 0.75 / 0.90 / 1.00 / 1.25× son
  atajos; `−` / `+` ajusta de 0.05 en 0.05 y **Restablecer 1.00×** vuelve al original. La velocidad es global:
  cambiar de canción o abrir un fragmento no la toca.
- **Guardar fragmento** añade el tramo actual a la tira de fragmentos, con las **etiquetas**
  que escribas separadas por comas (`intro, solo`). El `▶` de un fragmento lo carga y
  reproduce, `✎` lo trae a la selección con su nombre, etiquetas y velocidad para ajustar A-B
  y pulsar **Actualizar fragmento**, `✂` lo **corta** en el punto del cursor (las dos mitades
  pasan a ser *parte 1* y *parte 2*; una mitad cortada otra vez sigue con *parte 3*…), y la
  `×` lo borra.
- **Cortar** en el transporte hace lo mismo con el fragmento que contiene el cursor.
- **Bucle unido**: marca la casilla de varios fragmentos y pulsa **Bucle unido (N)**: la
  selección pasa a ir del principio del primero al final del último y se reproduce en bucle.
- Los chips de la cabecera de **Fragmentos** filtran por etiqueta (**Todas** quita el filtro).
- **Metrónomo**: clic que suena mientras reproduces, alineado al siguiente pulso de la canción.
- **Pausa del bucle**: `− N s +` en la fila del metrónomo deja ese silencio entre pasada y
  pasada del bucle A-B (0 s de fábrica). Se guarda con los atajos.
  `−`/`+` cambian el tempo (40–240 BPM, un clic en el número vuelve a 120). El chip
  **Auto** muestra el tempo y el compás detectados y los aplica solo; el botón de compás
  cicla 2, 3, 4, 5, 6 y 7 pulsos. Si eliges el compás a mano, se respeta hasta cambiar de
  canción, y el primer pulso de cada compás suena más agudo.
- **Atajos…** (abajo a la izquierda, o `Ctrl+K`) reasigna las teclas y las guarda.

La biblioteca y los fragmentos se guardan en `%APPDATA%\StemRuner\library.json`; los atajos,
la interfaz, el idioma, la carpeta de descargas y el resto de ajustes, en
`%APPDATA%\StemRuner\settings.json`.

**Ajustes** (`Ctrl+K`) tiene una pestaña por ámbito: **Interfaz**, **Atajos** y **YT-DLP**.
En **Interfaz** eliges el **Tema** (**Sistema**, **Claro** u **Oscuro**) y, con el tema oscuro, el
**Modo OLED**, que cambia los fondos y paneles por negro puro.

## Idiomas

La interfaz está en español e inglés. La primera vez toma el idioma del sistema y puedes
cambiarlo en **Ajustes…** (`Ctrl+K`) → **Interfaz** → **Idioma**: **Sistema**, **Español** o **English**, sin
reiniciar. Los textos viven en `locales/es.json` (el texto original) y `locales/en.json` (la
traducción), y se incrustan en el ejecutable al compilar.

```sh
$env:STEMRUNER_LANG='en'; cargo run   # fuerza un idioma sin tocar los ajustes
```

## Instalador (Windows)

`powershell -ExecutionPolicy Bypass -File package.ps1` compila en release y deja
`release\StemRuner.msix`, firmado con un certificado de desarrollo `devcert.pfx` (creado la
primera vez). Para instalarlo hay que confiar antes en ese certificado, una vez por máquina y
como administrador: `winapp cert install devcert.pfx`; después, doble clic en el `.msix` o
`Add-AppxPackage release\StemRuner.msix`. Ojo: dentro de un paquete MSIX, `%APPDATA%\StemRuner`
se redirige al almacén local del paquete (los datos siguen ahí, en `%LOCALAPPDATA%\Packages\...`).

## Desarrollo

```sh
rune dev        # ventana con recarga en caliente de src/
cargo test      # pruebas headless (Rune Runtime) + decodificación, voz y metrónomo
cargo run -- --scene demo --snap preview.png   # canción sintética, sin archivos ni altavoces
$env:STEMRUNER_OPEN='C:\ruta\cancion.flac'; cargo run   # abre esa canción al arrancar
$env:STEMRUNER_DECODE='C:\ruta\cancion.flac'; cargo run   # solo decodifica e informa (sin ventana)
```

Audio: Rune solo reproduce audio en Linux/macOS, así que la salida usa `cpal` (WASAPI en
Windows) y el *time-stretch* usa `signalsmith-stretch` (no cambia el tono). El metrónomo abre
su propio stream solo cuando lo enciendes.

## Rune pin

Pinned to Rune `dev` revision `dac9c282dd97`. Update `rune` and every `[patch.crates-io]`
entry together, then run `rune check --pins-only`.
