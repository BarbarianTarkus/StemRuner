# StemRuner

Reproductor de práctica para músicos: importa una canción, marca un tramo A-B sobre la
forma de onda, lo repite en bucle y cambia la velocidad sin tocar el tono. Los tramos se
guardan con nombre como *fragmentos* de cada canción.

Fase 1 hecha: biblioteca (mp3/flac/wav), forma de onda navegable con zoom, selección A-B con
bucle, velocidad 0.25×–2× con preservación de tono, fragmentos con nombre por canción
(dibujados sobre la onda) y metrónomo. Fase 2 (separación de stems con python-audio-separator)
aún no está.

## Uso

- **Añadir canciones…**: elige uno o varios mp3/flac/wav. La lista muestra el artista/carpeta,
  la duración, cuántos fragmentos tiene y cuándo se añadió.
- **Arrastra archivos** mp3/flac/wav desde el Explorador a cualquier punto de la ventana: la ventana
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
- **Rueda** aleja la onda (hacia arriba) y la acerca (hacia abajo); **Mayús+rueda**, la
  rueda lateral del ratón o el trackpad la desplazan de lado, y **arrastrar con el botón
  central** mueve la canción bajo la vista, como un mapa. Un clic en un fragmento de la onda
  acerca a su tramo.
- **Transporte**: `⏮` vuelve al inicio del tramo, `-5s` / `+5s` saltan cinco segundos y el
  botón azul reproduce o pausa (al lado lleva el atajo real). **Bucle A-B** repite el tramo.
  `Espacio` reproduce o pausa, `←`/`→` mueven 2 s, `Esc` borra A-B.
- **Velocidad de práctica** (tono preservado): los chips 0.25 / 0.50 / 0.75 / 0.90 / 1.00 / 1.25× son
  atajos; `−` / `+` ajusta de 0.05 en 0.05 y **Restablecer 1.00×** vuelve al original.
- **Guardar fragmento** añade el tramo actual (con su velocidad) a la tira de fragmentos;
  el `▶` de un fragmento lo carga y reproduce, `✎` lo trae a la selección con su nombre y
  su velocidad para ajustar A-B y pulsar **Actualizar fragmento**, y la `×` lo borra.
- **Metrónomo**: clic que suena mientras reproduces, alineado al siguiente pulso de la canción.
  `−`/`+` cambian el tempo (40–240 BPM, un clic en el número vuelve a 120), el compás cicla
  2, 3, 4 y 6 pulsos, y el primer pulso de cada compás suena más agudo.
- **Atajos…** (abajo a la izquierda) reasigna las teclas y las guarda.

La biblioteca y los fragmentos se guardan en `%APPDATA%\StemRuner\library.json`; los atajos,
en `%APPDATA%\StemRuner\settings.json`.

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

Pinned to Rune `dev` revision `8a40d595204b`. Update `rune` and every `[patch.crates-io]`
entry together, then run `rune check --pins-only`.
