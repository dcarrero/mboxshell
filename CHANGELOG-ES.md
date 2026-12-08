# Changelog

Todos los cambios relevantes de mboxshell se documentan en este fichero.

El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto se ajusta a [Semantic Versioning](https://semver.org/lang/es/).

## v1.5.0

Fechas tal como las escribió el remitente, varios formatos de exportación en una pasada y las dependencias al día. 6 pruebas nuevas (377 en total). El formato del índice cambia (v8): los índices existentes se reconstruyen solos la primera vez que se abre cada buzón.

- Corrección: **las fechas se muestran en la zona horaria del remitente.** Al indexar, la fecha se pasaba a UTC y se perdía el desfase original, así que un mensaje enviado a las `10:00 +0100` salía como `09:00 +0000` en la TUI, en `search` y en las salidas HTML, texto, CSV y JSON. Ahora el índice guarda el desfase de la cabecera `Date:` y todas las vistas muestran la hora tal como viene en ella (#62). La ordenación y `date:`, `before:`, `after:` siguen comparando en UTC; los nombres de fichero que llevan la fecha (`dts`) no cambian.
- Novedad: **`export -f` admite varios formatos**, repitiendo la opción (`-f html -f csv`) o separándolos con comas (`-f html,csv,attachments`). El buzón se indexa, se abre y se filtra una sola vez, y todos los formatos se escriben en la misma carpeta `--output`, que en ese caso tiene que ser una carpeta (#61). Con `--dirname seq-no`, las páginas, la columna `File` del CSV y las carpetas de adjuntos comparten numeración, así que el flujo con pdf-toolkit queda en un solo comando.
- Novedad: **nuevo formato de exportación `attachments`**, igual que el comando `attachments` pero limitado a los mensajes que elija `--query`. El comando `attachments` se mantiene.
- Dependencias: sha2 0.11, hmac 0.13, getrandom 0.4, dirs 7, toml 1, html2text 0.17, clap_mangen 0.3 y actualizaciones compatibles. En Apple Silicon y Linux ARM, SHA-256 usa las extensiones criptográficas del procesador sin necesitar un compilador de C al compilar. mail-parser se queda en la 0.9 (la 1.0 pide Rust 1.98); Rust 1.88 sigue bastando para compilar.

## v1.4.2

La exportación CSV puede señalar los ficheros de las otras exportaciones, y las dependencias están al día. 1 prueba nueva (371 en total); el índice sigue en v7.

- Novedad: **`export -f csv --dirname seq-no|seq-no0` añade una columna `File`** (la última, así las demás no cambian de posición) con el nombre, sin extensión, que `export -f html|eml|txt` da al mismo mensaje con el mismo criterio: `0007` para `0007.html`, `0007.eml` y la carpeta de adjuntos `0007/`. Respeta `--seq-width`, y con `--query` la numeración sigue contando el buzón entero. Un script que procese una exportación puede unir cada fila con su fichero en vez de listar los `*.html` de la carpeta (#59). Con los nombres `dts` de siempre el CSV no cambia: cuando dos mensajes comparten fecha y asunto, el sufijo que los distingue solo se decide al escribir los ficheros.
- Dependencias: actualizaciones compatibles (clap 4.6, regex 1.13, rayon 1.12, chrono 0.4.45, encoding_rs 0.8.44, tempfile 3.27 y otras); sigue bastando Rust 1.88 para compilar. `cargo audit` no avisa de nada.

## v1.4.1

Actualización de seguridad de dos dependencias; el programa funciona igual y el índice sigue en v7.

- Seguridad: **`ammonia` 4.2.4 → 4.2.5** (RUSTSEC-2026-0533, XSS por mutación con SVG y MathML incrustados), la biblioteca que sanea el HTML de los mensajes en las exportaciones HTML y la vista externa (`H`).
- Seguridad: **`rustix` 1.1.3 → 1.1.6** (RUSTSEC-2026-0486). `cargo audit` vuelve a no avisar de nada.

## v1.4.0

Una revisión de seguridad, estabilidad y rendimiento de todo el programa. 40 tests nuevos (370 en total). Cambia el formato del índice (v7): los índices existentes se regeneran solos la primera vez que se abre cada buzón. Para compilar desde el código hace falta Rust 1.88.

- Seguridad: **un índice que llega junto a un buzón ya no se da por bueno.** El índice está al lado de su buzón, así que viaja con él en un archivo comprimido o una carpeta compartida, y solo se comprobaba contra el tamaño, la fecha y los primeros 4 KB del buzón: quien entregaba los dos ficheros decidía qué remitentes y asuntos mostraban la lista, `search`, `stats` y la exportación CSV, y podía dejar mensajes fuera. Cada índice va ahora firmado con una clave privada de tu cuenta de usuario (`index.key` en la carpeta de caché); el que no verifica se regenera a partir del buzón. Llevar un buzón a otro equipo o usuario regenera su índice una vez.
- Seguridad: **el índice solo lo puede leer su propietario** (antes lo podía leer cualquiera, aunque el buzón fuera privado), y un índice plantado que sea un enlace a `/dev/zero` o una tubería con nombre ya no agota la memoria ni deja el programa colgado.
- Seguridad: **el bloqueo de imágenes remotas del export HTML se podía saltar.** `<img src="h&#9;ttp://…">` no contiene `http:`, pero el navegador la descarga igual; también pasaban `/\host` y `\\host\share`. Sin `--allow-remote-images` ahora solo sobreviven las imágenes incrustadas del propio mensaje, y la página exportada (y la vista externa, `H`) lleva una Content-Security-Policy.
- Seguridad: **un solo mensaje hostil podía congelar una exportación o la TUI.** Un HTML anidado miles de niveles tardaba minutos en sanearse (17 s para 500 KB); pasados 5000 niveles se muestra el texto del mensaje. Una cabecera hecha de miles de palabras codificadas sin cerrar tardaba 24 s por megabyte en indexarse; ahora es instantáneo.
- Seguridad: **los nombres de fichero que vienen de los mensajes son más seguros**: se cortan también por bytes, así que los nombres largos en cirílico o CJK ya no fallan en Linux (se conserva la extensión); `COM¹`, `LPT²` y los que empiezan por `-` llevan un prefijo; las carpetas por mensaje y `cur`/`new`/`tmp` de Maildir no pasan a través de un enlace simbólico plantado; el nombre de un adjunto ya no puede escribir secuencias de escape en el log. La TUI quita los caracteres de control bidireccionales, que convertían `…fdp.exe` en `…exe.pdf`. `merge --source-header` renombra el `X-Mbox-Source` que ya trajera el mensaje.
- Arreglo: **`attachments` se saltaba los adjuntos que el índice no había marcado**, como un PDF enviado como mensaje entero (escáneres, pasarelas de fax) o una invitación de calendario: 1 de 7 en el buzón de prueba, sin ningún aviso. Ahora se revisan todos los mensajes, el índice marca también esos casos, y la orden termina con error si algún adjunto no se pudo escribir en vez de dejar un fichero vacío.
- Arreglo: **los buzones con una línea `From ` poco habitual se leían como un único mensaje**: hora sin segundos, remitente vacío o con espacios, año de dos cifras, nombres en minúsculas o la cola `remote from host`.
- Arreglo: **`export -f eml --qp` corrompía los mensajes con finales de línea mezclados**: se perdía el `Content-Transfer-Encoding` real y se escribía otro en medio del cuerpo.
- Arreglo: **dos fallos graves en la línea de órdenes.** Un nombre de fichero que no fuera UTF-8 hacía caer cualquier orden antes de empezar, y `search … | head` acababa con un pánico al cerrarse la tubería.
- Arreglo: **búsqueda.** `-date:`, `-size:`, `-after:` y `-before:` devolvían exactamente lo mismo que el filtro sin el guion; ahora se informan como no válidos. Un guion suelto (`factura - marzo`) ya no deja la búsqueda sin resultados. `export --query '-label:x'` funciona sin el `=`.
- Arreglo: **el final de un mensaje largo no se podía leer en la TUI.** Pasada la fila 65 535 la vista volvía al principio. Buscar dentro de un mensaje grande también es rápido ahora: teclear una letra en la búsqueda de un cuerpo de 4 MB congelaba la interfaz 10 segundos.
- Arreglo: **hilos.** Las conversaciones de más de 100 respuestas se partían en trozos, y ordenar en la vista de hilos dejaba la sangría antigua en filas que habían cambiado de sitio. Los hilos se construyen una vez en lugar de en cada búsqueda, filtro y ordenación (cerca de un segundo por tecla con 400.000 mensajes).
- Novedad: **exportar los mensajes marcados desde la TUI se hace en segundo plano**, con el progreso en la barra de estado y `Esc` para cancelar. Antes bloqueaba la interfaz, `Ctrl-C` incluido.
- Arreglo: **SIGTERM, SIGHUP y SIGINT dejaban el terminal en modo raw**; cerrar la ventana del terminal o un `kill` ahora lo restauran. La TUI ya no redibuja diez veces por segundo estando en reposo.
- Arreglo: otros menores en la TUI: la lista salía vacía tras una búsqueda hecha con la lista desplazada; una búsqueda en segundo plano ya abandonada sustituía la vista al terminar; «buscar dentro de resultados» se ignoraba al teclear en `/`; el popup de adjuntos no se desplazaba, y una selección más allá de la última fila visible se guardaba sin verla; la búsqueda en el cuerpo no hacía nada en la vista raw.
- Arreglo: `merge --no-dedup` contaba como mensaje cualquier línea que empezara por `From `; `--seq-width` se limita a 20 (70000 hacía caer el programa), igual que un `max_cached_messages` absurdo en el fichero de configuración; una exportación CSV fallida dejaba su fichero temporal.
- Rendimiento, con un buzón de 11,8 GB y 400.000 mensajes: **búsqueda en el texto 23,4 s → 3,5 s** (varios hilos; no se lee el cuerpo cuando el asunto o las direcciones ya deciden), **indexado 8,6 s → 6,7 s** con 140 MB menos de memoria, **`attachments` 75 s → 46 s**. `merge` con deduplicación es alrededor de un tercio más rápido en Apple Silicon y Linux ARM.
- Arreglo: **los binarios de Linux no arrancaban en Debian 12, Ubuntu 22.04 ni nada anterior** (`GLIBC_2.39 not found`): se enlazaban contra la glibc de la máquina que los compila. Ahora se compilan para glibc 2.17 (x86_64 y ARM64) y 2.31 (RISC-V), y la release falla si eso vuelve a subir. La v1.3.0 tenía el mismo problema.
- Compilación: **la versión mínima de Rust es la 1.88.** Seguía declarada la 1.85, pero las dependencias de la v1.3.0 ya necesitaban la 1.88; el CI lo comprueba ahora. En Apple Silicon y Linux ARM hace falta un compilador de C para compilar (SHA-256 por hardware). Dependencias nuevas: `hmac`, `getrandom`, `signal-hook`.

## v1.3.0

mboxshell ya se puede instalar con Homebrew, Scoop y Cargo, y el índice se quita su última dependencia sin mantenimiento. 5 tests nuevos (330 en total). Cambia el formato del índice (v6): los índices existentes se regeneran solos la primera vez que se abre cada buzón.

- Novedad: **nuevas formas de instalarlo.** `brew install dcarrero/tap/mboxshell` en macOS y Linux (con los completions de la shell y la página de manual), `scoop install dcarrero/mboxshell` en Windows tras `scoop bucket add dcarrero https://github.com/dcarrero/scoop-bucket`, y `cargo install mboxshell` o `cargo binstall mboxshell` desde crates.io. Los tres se actualizan solos con cada versión.
- Seguridad: **el índice deja de usar `bincode`**, que no tiene mantenimiento (RUSTSEC-2025-0141). Las entradas se guardan ahora con `postcard` y la cabecera de 128 bytes se escribe a mano con la misma disposición de antes, así que un índice antiguo se reconoce y se regenera en vez de fallar. Además ocupa menos: 25,3 MB en lugar de 39,4 MB para 100.000 mensajes, y carga igual de rápido. `cargo audit` ya no da ningún aviso.
- Arreglo: **un índice cuyo contenido no se podía leer impedía abrir el buzón.** Ahora se regenera, como cualquier otro índice que ya no corresponde a su fichero.
- Arreglo: **los remitentes con el mismo número de mensajes salían en distinto orden en cada ejecución** de `stats` y `stats --json`. Los empates se ordenan ahora por nombre.

## v1.2.2

Versión de mantenimiento tras una revisión de seguridad de las dependencias. 1 test nuevo (325 en total). Sin cambios en el formato del índice.

- Arreglo: **exportar a CSV desde la TUI pisaba el export anterior.** Todos se guardaban como `mboxshell_export.csv` en la carpeta de descargas y sustituían al último sin avisar. Ahora un segundo export va a `mboxshell_export_1.csv`, luego `_2`, etc., como ya pasaba con los adjuntos.
- Arreglo: **el log lo podían leer otros usuarios y crecía sin límite.** `mboxshell.log` es ahora solo del propietario (0600 en Unix, también el que ya existía), porque guarda los nombres de los buzones que abres. Al arrancar, si pasa de 5 MB se aparta a `mboxshell.log.old`.
- Seguridad: **`indicatif` sube a 0.18** y deja de usar `number_prefix` (RUSTSEC-2025-0119, sin mantenimiento). **`crossterm` sube a 0.29**, la misma que ya usa ratatui, así que desaparece la segunda copia y con ella `rustix 0.38` (de 387 a 374 crates). `cargo audit` no encuentra vulnerabilidades conocidas; el único aviso que queda es que `bincode` no tiene mantenimiento.
- Seguridad: **el código `unsafe` queda prohibido en mboxshell** (`unsafe_code = "forbid"`). No había ninguno; así seguirá.

## v1.2.1

El clip ya solo aparece cuando hay algo que abrir. 8 tests nuevos (324 en total). Cambia el formato del índice (v5): los índices existentes se regeneran solos la primera vez que se abre el buzón.

- Arreglo: **mensajes sin adjuntos salían como si los tuvieran** (#51). Todo mensaje cuyo tipo de primer nivel fuera `multipart/mixed` o `multipart/related` llevaba el clip, contaba en `stats` y coincidía con `has:attachment`, mientras que `a` decía «Sin adjuntos». Alpine, por ejemplo, envuelve los correos de solo texto en `multipart/mixed` con una única parte de texto. El indexador mira ahora las cabeceras de cada parte MIME mientras lee el fichero, sin lecturas extra: una parte cuenta como adjunto si tiene nombre de fichero, disposición `attachment` o un tipo que no sea texto (un PDF, una imagen, un mensaje reenviado…). La misma regla se aplica a los ficheros `.eml`.

## v1.2.0

Los exports HTML muestran ya las imágenes que el mensaje lleva integradas. 5 tests nuevos (316 en total). Sin cambios en el formato del índice.

- Novedad: **las imágenes integradas se incrustan en los exports HTML** (#49). Cada `<img src="cid:…">` se cambia por la parte correspondiente del mensaje como URI `data:`, así que la página muestra logos e imágenes sin ningún fichero al lado y sin descargar nada. Antes esas imágenes desaparecían. Solo se incrustan PNG, JPEG, GIF y WebP, reconocidos por sus primeros bytes y no por el tipo que declara el remitente, de modo que un SVG (que puede llevar scripts) o una parte HTML etiquetada `image/png` nunca se incrusta. Activo por defecto en `export -f html` y en el export HTML de la TUI; `--no-inline-images` las deja fuera, y `--raw-html` deja las referencias `cid:` como estaban.
- Arreglo: **un `theme` desconocido en el fichero de configuración se ignoraba sin avisar**: caía a `dark` en silencio, al arrancar y en `config show`. Ahora recibe el mismo aviso que cualquier otro valor no válido, y ese aviso sale traducido (antes, siempre en inglés).

## v1.1.0

La sintaxis de búsqueda ya se puede consultar sin salir del programa (#48). 3 tests nuevos (311 en total). Sin cambios en el formato del índice.

- Novedad: **la ayuda (`?`) enumera todos los operadores de búsqueda**, con el formato de fecha y un enlace al README y al manual. Antes mostraba una línea con 8 de los 15 operadores: faltaban `cc:`, `filename:`, `id:`, `before:`/`after:`, los rangos de fecha, las unidades de `size:`, `OR` y `-`. Las descripciones se ajustan a la ventana en vez de cortarse.
- Novedad: **`F1` abre la ayuda en la sintaxis de búsqueda**, también desde la barra de búsqueda, donde `?` forma parte de la consulta. `Esc` vuelve a la consulta tal como estaba. El aviso de la barra empieza ahora por `F1 todos los operadores`, así que se ve incluso a 80 columnas.
- Novedad: **`search --help` y `export --help` terminan con la misma lista de operadores**, en inglés o en español.
- Seguridad: **`ammonia`, la biblioteca que sanea los exports HTML, pasa a 4.2.4**, por RUSTSEC-2026-0373, RUSTSEC-2021-0157 y RUSTSEC-2021-0158 (un `url()` de CSS en atributos `style` y las etiquetas de animación SVG podían colarse por el saneador). Afecta a v1.0.0 y anteriores; los exports con `--raw-html` nunca se sanearon.

## v1.0.0

La primera versión estable: el fichero de configuración por fin hace lo que dice, y `mboxshell config` muestra dónde está y qué contiene. A partir de aquí, la línea de órdenes y el fichero de configuración siguen Semantic Versioning, así que un cambio incompatible implica una versión mayor nueva. 7 tests nuevos (308 en total). Sin cambios en el formato del índice.

- Novedad: **`mboxshell config [path|show|defaults]`** (#40) muestra dónde está el fichero de configuración (y avisa si aún no existe), muestra el fichero (`show`, alias `cat`) avisando de cada valor que se ignora, o muestra todos los valores por defecto como un fichero comentado. Solo escribe en stdout: `mboxshell config defaults > "$(mboxshell config path)"` sirve para empezar.
- Arreglo: **la mayoría de opciones del config no hacían nada.** Solo se leían `log_level`, `theme` y las dos opciones de adjuntos. Ahora funcionan `default_sort`, `sort_order`, `date_format` (la columna de fecha se ensancha para que quepa), `layout`, `show_sidebar`, `max_cached_messages`, `csv_separator` (los campos que lo contienen van entre comillas) y `cache_dir` (ahora también para los índices de respaldo). Desaparecen `[columns]`, `[performance]`, `message_text_width`, `default_format` y `default_output_dir`; un fichero antiguo que las tenga sigue cargando.
- Arreglo: **un valor erróneo se ignoraba en silencio, y un `date_format` erróneo cerraba la TUI.** Cada valor no válido vuelve a su valor por defecto con un aviso por stderr. Los avisos sobre el fichero de configuración se perdían, porque se emitían antes de arrancar el log.
- Docs: **en macOS el fichero de configuración es `~/Library/Application Support/mboxshell/config.toml`**, no `~/.config/mboxshell/config.toml` como decía el README.

## v0.9.0

Los mensajes exportados ya se pueden emparejar con su carpeta de adjuntos, y se arregla la exportación de buzones que empiezan por una marca de orden de bytes. 7 tests nuevos (301 en total). Sin cambios en el formato del índice.

- Novedad: **`export` admite `--dirname dts|seq-no|seq-no0` y `--seq-width N`, como `attachments`** (#39), con los mismos valores por defecto `attachment_dirname` / `attachment_seq_width` de `[export]`. Con `seq-no`/`seq-no0`, cada fichero EML, TXT y HTML se llama como la carpeta de adjuntos de su mensaje (`0007.html` va con `0007/`); con `dts`, el valor por defecto, los nombres no cambian. Las exportaciones TXT y HTML indican además esa carpeta bajo la lista de adjuntos. Los números se rellenan según el buzón entero aunque `--query` seleccione solo algunos mensajes, así que los dos comandos siempre coinciden.
- Arreglo: **en un buzón que empieza por un BOM UTF-8, el primer mensaje se exportaba mal.** Su `.eml` y su fichero Maildir conservaban la línea de sobre `From ` como si fuera una cabecera, así que se perdía el asunto y el fichero se llamaba `unknown_unknown`; `export --format mbox` lo tomaba por un EML y escribía delante un segundo separador `From MAILER-DAEMON`. Ahora el BOM se descarta al leer los mensajes del buzón, y todas las exportaciones ven el primer mensaje como cualquier otro.

## v0.8.2

Arreglo de un cierre inesperado al exportar. Sin funciones nuevas y sin cambios en el formato del índice.

- Arreglo: **exportar podía abortar con un mensaje cuyo asunto o remitente lleva una letra acentuada cerca del principio** (#37), con el error `end byte index 3 is not a char boundary`. La comprobación de nombres de fichero reservados en Windows (`CON`, `COM1`…) que se añadió en v0.8.0 cortaba el nombre en el byte 3, que puede caer en mitad de un carácter de varios bytes como `é`. Afectaba a las exportaciones HTML, EML y de texto y a `attachments` en todas las plataformas, no solo en Windows. Ahora el nombre solo se corta en un límite de carácter.

## v0.8.1

Arreglo para los buzones exportados desde el webmail de Aruba y tres funciones pequeñas pedidas en GitHub. 4 tests nuevos (294 en total). Sin cambios en el formato del índice.

- Arreglo: **los buzones exportados desde el webmail de Aruba se abrían como un único mensaje** (#35), con el aviso de «mensaje demasiado grande» en los grandes. Aruba escribe la línea separadora con una fecha RFC 2822 (`From MBOX_EXPORT Sun, 27 Sep 2026 17:09:11 +0000 (GMT)`) en lugar de la asctime clásica, y la comprobación de separadores que se añadió con el #16 solo aceptaba esta última. Ahora se aceptan también las fechas RFC 2822, con la zona horaria obligatoria y, detrás, como mucho un comentario entre paréntesis, así que un texto del cuerpo que cite una fecha sigue sin partir el mensaje.
- Novedad: **`stats` cuenta los mensajes sin Message-ID** (#33), también como `without_message_id` en `--json`. Si sale 0 y no hay duplicados, el Message-ID sirve como clave única de ese buzón.
- Novedad: **`attachments --dirname seq-no|seq-no0`** (#32) nombra la carpeta de cada mensaje con su posición en el buzón (desde 1, o desde 0) en vez de con su fecha y asunto, que por zonas horarias y recortes costaba emparejar. Los números se rellenan con ceros hasta los dígitos que pida el número de mensajes, o hasta `--seq-width N`. La posición coincide con el campo `index` de `search --json`. `dts` (fecha y asunto) sigue siendo el valor por defecto; `attachment_dirname` y `attachment_seq_width` en `[export]` lo cambian.
- Novedad: **cada export HTML empieza con un `<h1>` oculto a la vista** (`Email 0023 — fecha — asunto`) **y un marcador invisible `__EMAIL_START_0023__`** (#36), numerados como `seq-no`. Al pasar las páginas a PDF con wkhtmltopdf y unirlas, cada mensaje tiene su marcador en el PDF y el separador indica dónde volver a partirlo (comprobado con wkhtmltopdf 0.12.6.1). Los lectores de pantalla reciben el encabezado como encabezado principal de la página.

## v0.8.0

Versión de seguridad, accesibilidad y usabilidad fruto de una revisión completa, con exportación a Maildir y tema claro. Incluye además el endurecimiento de v0.7.4 (más abajo), que nunca llegó a publicarse por separado. 29 tests nuevos (290 en total). Sin cambios en el formato del índice.

**Seguridad y protección de datos**

- Corrección: **el saneado HTML tenía dos XSS conocidos.** ammonia 4.1.2 → 4.2.0 (RUSTSEC-2026-0193, mXSS vía MathML; RUSTSEC-2026-0213, `animate`/`set` de SVG). Es lo único que separa un correo hostil del navegador en los exports HTML y en la vista `H`. También se actualizan anyhow, lru y crossbeam-epoch por sus avisos, y la CI ejecuta ahora `cargo audit`.
- Corrección: **el tope de memoria por línea del indexador no limitaba nada.** `read_until` cargaba la línea física entera antes de truncarla, así que un buzón de 800 MB sin saltos de línea usaba 816 MB de RAM para indexarse; ahora usa unos 20 MB, sea cual sea el fichero.
- Corrección: **una cadena de respuestas muy profunda tumbaba la vista de hilos.** Aplanar un hilo recursaba una vez por nivel, y un buzón cuyos `References` encadenan miles de mensajes desbordaba la pila: un abort que dejaba el terminal en modo raw. Ahora es iterativo.
- Corrección: **el índice `.mboxshell.idx`, el export CSV y los temporales de merge/export se abrían a través de lo que hubiera en su ruta.** Un buzón que viniera con un enlace `.nombre.mboxshell.idx -> ~/.zshrc` plantado hacía que ese fichero se sobrescribiera al abrirlo. Ahora se escriben en un temporal nuevo con nombre único (`create_new`) y se renombran, lo que sustituye el enlace en vez de escribir a través de él.
- Corrección: **`stats` imprimía los remitentes tal cual**, así que un `From:` codificado podía mandar secuencias de escape al terminal (cambiar el título, escribir el portapapeles vía OSC 52). Se sanean como el resto de la salida.
- Cambio: **las imágenes remotas se bloquean en los exports HTML y en la vista `H`.** Abrir la página las descargaría, y un píxel de rastreo le dice al remitente cuándo y desde dónde se leyó el archivo. Una nota al principio de la página dice cuántas se bloquearon; `export --allow-remote-images` las conserva.
- Corrección: los nombres de fichero exportados o extraídos que son dispositivos reservados en Windows (`CON`, `NUL`, `COM1`…) llevan un prefijo `_`; un mensaje con más de 999 adjuntos del mismo nombre ya no los sobrescribe en un único fichero `_dup`; el temporal del visor HTML se crea con permisos `0600`.
- Cambio: **`merge` une las entradas con la línea en blanco que necesita un mbox, y solo donde falta.** v0.7.4 añadía un único salto de línea, que seguía dejando la línea `From ` siguiente justo después de una línea no vacía. Las entradas bien formadas se siguen concatenando byte a byte.
- CI: todas las Actions de GitHub van ancladas a un SHA de commit, y el job `build` del release, que ejecuta build scripts de terceros, es de solo lectura; solo el job que publica puede escribir.

**Robustez de entrada**

- Corrección: **un filtro de búsqueda que no se podía leer se descartaba sin avisar.** `after:2099-13-45`, `date:foo`, `size:big` o `has:xyz` devolvían *todo*, y `export --query` exportaba entonces el buzón entero. La búsqueda falla ahora con un mensaje claro (código de salida 1 en la CLI, barra de estado en la TUI).
- Corrección: **un fichero que no es un buzón se aceptaba como «0 mensajes» con éxito** y dejaba un índice oculto. Un fichero no vacío sin ningún separador `From ` se rechaza ahora como «no es un buzón MBOX».
- Corrección: **seleccionar un mensaje enorme lo reservaba entero en memoria.** Mostrar o buscar en un mensaje lee como mucho 256 MB, con un aviso al principio; las exportaciones siguen copiando todos los bytes.
- Corrección: los avisos del log salían en color por stderr aunque estuviera redirigido, y encima de la pantalla de la TUI; ahora solo llevan color en un terminal y, con la TUI abierta, solo van al fichero de log.

**Accesibilidad**

- Novedad: **el ajuste `theme` funciona** (#30). `light` es nuevo, con su propio fondo claro para verse igual en un terminal oscuro, y todos los colores de texto a WCAG AA (4,5:1) o más; `terminal` no usa ningún color y sigue la paleta del propio terminal. `NO_COLOR` fuerza `terminal`, y `MBOXSHELL_THEME` tiene prioridad sobre el fichero de configuración. `dark` sigue por defecto, con sus textos atenuados subidos a 4,5:1.
- Novedad: **el mensaje seleccionado lleva `>`** y el filtro activo de la barra lateral `•`, así que ninguno depende del color.
- Novedad: **el cursor real del terminal sigue al foco** —la fila seleccionada, el texto que se escribe, la opción activa de cada popup— para que lectores de pantalla, líneas braille y lupas puedan seguirlo.
- Corrección: **Ctrl-C sale desde cualquier sitio**; dentro de una búsqueda escribía una `c`. Los campos de texto ignoran los atajos Ctrl/Alt (AltGr sigue escribiendo) y Ctrl-U los borra.
- Corrección: la ayuda se desplaza (en 80x24 salía cortada), la barra de estado nunca pierde `?` ni `q`, y los errores y resultados de exportación se quedan hasta la siguiente tecla en vez de desaparecer a los 5 segundos.
- Corrección: abrir la TUI sin terminal (una tubería, `TERM=dumb`) ahora lo dice y sugiere `stats` / `search --json`.
- Corrección: la ayuda hacía pánico en español en terminales de 21 a 38 columnas (cortaba «página» a mitad de carácter).

**Novedades y pulido**

- Novedad: **`export --format maildir`** (#29) escribe un Maildir estándar (`cur/`, `new/`, `tmp/`), funciona con `--query` y convierte `Status:`/`X-Status:` —y las etiquetas `Opened`/`Starred` de Gmail— en flags de Maildir.
- Cambio: `--format` se valida antes de indexar y `--help` lista sus valores; `--help` está entero en español; ejecutar sin argumentos sale con código 2, y `merge` necesita al menos dos entradas.
- Corrección: los errores de E/S están traducidos y ya no imprimen su causa dos veces; se traduce el inglés que quedaba escrito a mano en la TUI; los manuales ya no dicen que se puedan abrir ficheros `.eml` o carpetas.

## v0.7.4

Nunca se publicó por separado: estos cambios salieron en v0.8.0, que afina dos de ellos (la fusión une ahora las entradas con una línea en blanco, y los temporales tienen nombre único en vez de `.mbox.tmp`).

Endurecimiento de seguridad y correctitud en la fusión, la exportación, el CSV y los hilos. 20 tests nuevos (261 en total).

- Corrección: **la deduplicación de la fusión se podía envenenar para hacer desaparecer un mensaje legítimo.** Dos mensajes eran duplicados en cuanto compartían Message-ID, así que un mensaje colocado en una entrada anterior con el Message-ID de uno legítimo eliminaba en silencio el legítimo del buzón combinado. Ahora un mensaje solo es duplicado cuando coinciden el Message-ID **y** un SHA-256 de su contenido con los de uno anterior; el hash deja fuera la línea sobre `From ` (registra la entrega en *ese* buzón, así que el mismo correo exportado dos veces difiere ahí legítimamente) y los saltos de línea finales. Los mensajes sin Message-ID siguen sin deduplicarse nunca. Consecuencia: dos copias de un mismo correo cuyas cabeceras difieran (por ejemplo, distintas `X-Gmail-Labels` en dos exportaciones de Takeout) se conservan ahora las dos.
- Corrección: **`merge --no-dedup` perdía el primer mensaje de una entrada cuando la anterior no terminaba en salto de línea.** Su última línea se tragaba la línea `From ` siguiente, así que la fusión informaba de N mensajes y la salida se reindexaba con menos. Ahora se inserta un salto de línea entre las entradas en ese caso (y la vía con deduplicación/cabecera de origen separa las entradas igual).
- Corrección: **`merge --no-dedup` leía cada entrada entera en memoria**, lo que con los buzones de varios GB a los que apunta esta herramienta suponía varios GB de RAM. Ahora las entradas se procesan en bloques de 1 MiB, contando las líneas `From ` a principio de línea con el estado arrastrado entre bloques. `memchr`, que ya estaba en el árbol de dependencias a través de `serde_json`, pasa a ser dependencia directa.
- Corrección: **`export --format mbox` y `merge` se niegan a escribir encima de uno de sus propios buzones de origen** (que el destino, o su `.mbox.tmp`, sea el mismo fichero que una entrada: mismo dispositivo e inodo en Unix, con lo que se detectan enlaces simbólicos y duros; misma ruta canónica en el resto). Antes, el renombrado final sustituía el buzón de origen por la exportación. Nuevo `MboxStore::path()`.
- Corrección: **una exportación o fusión fallida ya no deja atrás su `.mbox.tmp`.**
- Corrección: **exportación CSV: las celdas que contienen `;` se entrecomillan**, porque las hojas de cálculo de los idiomas que usan la coma como separador decimal (Excel en es-ES, de-DE, fr-FR…) separan los campos por `;`. Las columnas To, CC y Labels protegen contra fórmulas cada elemento antes de unirlos con `; `, así que ningún fragmento tras un `;` puede empezar por `=`, `+`, `-` o `@`; la protección mira además más allá de los espacios iniciales.
- Corrección: **hilos: un Message-ID fabricado podía ocultar un mensaje de la vista de conversaciones.** Las claves que se inventan para los mensajes sin Message-ID (`__synth_N__`) y para la segunda copia de uno repetido (`__dup_N__`) eran Message-IDs válidos que un mensaje podía llevar. Ahora empiezan por NUL, que se elimina de todo id real.
- Corrección: **los adjuntos nunca llevaban su `Content-ID`** (`AttachmentMeta.content_id` era siempre `None`), así que nada construido sobre la lista de adjuntos podía resolver las imágenes inline `cid:`. Ahora se lee de la cabecera `Content-ID` de la parte, sin los `< >`.

## v0.7.3

La app de Mac ha cambiado de dominio.

- Documentación: **el sitio de mboxViewer es ahora `mboxviewerpro.com`.** Los dos READMEs y los dos manuales apuntaban a `mboxviewer.net`, que era el dominio anterior de la app nativa de macOS. La página del proyecto (el sitio enlazado desde el propio repositorio) apunta también al nuevo dominio.

## v0.7.2

Exportar una selección como buzón nuevo. 7 tests nuevos (241 en total).

- Función: **`export --format mbox` escribe los mensajes seleccionados en un único buzón MBOX nuevo.** Hasta ahora una selección se podía exportar a `.eml` / CSV / texto / HTML —una carpeta de ficheros— pero nunca de vuelta como buzón, así que no había forma de entregar *una parte* de un archivo en el mismo formato en que llegó. Junto con `--query` este es el flujo de entrega: filtrar una exportación grande (un volcado de Google Vault, un archivo de Takeout) hasta quedarse con los mensajes que de verdad procede entregar —una petición legal, una solicitud de registros, un buzón que tiene que leer otra persona— y producir un buzón que contenga solo esos. Un mensaje leído de un MBOX se copia byte a byte, conservando su propia línea sobre `From ` y el escapado que trajera el origen, porque reescribir el sobre solo podría corromper un archivo que ya era válido; a un mensaje sin línea sobre (uno que venía de un EML) se le sintetiza una —`asctime` de C en UTC, con el día alineado a dos columnas e independiente del locale— más el escapado con `>` de las líneas del cuerpo que empiezan por `From `, sin el cual el resultado no es un buzón legible. Cada registro termina en salto de línea. La salida se confirma con fichero temporal y renombrado, igual que la fusión, de modo que un fallo a media exportación nunca deja un buzón a medio escribir con el nombre que pidió el usuario; el fichero de origen no se toca nunca. Nuevos `export::mbox::export_mbox` y `export::mbox::mbox_record`.

## v0.7.1

Semántica de búsqueda: `OR` gana precedencia y los filtros de fecha y tamaño repetidos dejan de pisarse entre sí. 23 tests nuevos (234 en total).

- Corregido: **`OR` no tenía precedencia — un solo `OR` convertía en alternativa todos los términos de la consulta.** `from:ana OR from:luis subject:factura` no significaba «de cualquiera de los dos, sobre facturas»: devolvía todo lo de ana, todo lo de luis *y* todo lo que llevara «factura» en el asunto, viniera de quien viniera. En un buzón de 6.787 mensajes, eso es la diferencia entre 49 resultados y 2.102. Una consulta es ahora una lista de grupos unidos por AND, cada grupo una lista de términos unidos por OR, y `OR` es lo que mete dos términos en el mismo grupo — `a OR b c` se lee como `(a OR b) AND c`. Sigue sin haber paréntesis, que es lo que la sintaxis siempre dio a entender. `SearchQuery.terms`/`is_or` dejan paso a `groups` (con `all_terms()` para quien solo necesite saber qué se ha parseado), y la pasada de texto completo sigue la misma forma: difiere grupos enteros y resuelve cada uno tras leer el cuerpo, así que `body:x OR subject:y` se comporta. Los términos de metadatos dentro de un grupo diferido los juzga el comparador de metadatos en vez de contar como coincidencia automática.
- Corregido: **`after:X before:Y` era imposible de expresar.** La consulta parseada guardaba un único filtro de fecha opcional, así que el segundo sustituía al primero sin avisar y solo sobrevivía `before:` — la mitad de lo que el usuario escribía se descartaba en silencio. Los filtros de fecha y de tamaño se acumulan ahora con AND, lo que además convierte `size:>1mb size:<5mb` en una banda de verdad en vez de en una sustitución.
- Cambio: **`after:` incluye ya su propio día**; `before:` sigue excluyendo el suyo. Así que `after:2024-01-01 before:2025-01-01` es exactamente el año 2024 — la lectura semiabierta que usan los operadores de Gmail, y coherente con el `date:A..B`, que ya era inclusivo. Un `after:2024-06-15` a secas devuelve ahora también los mensajes del día 15.
- Documentación: los dos manuales y los dos READMEs explican la regla de precedencia, los límites de fecha y que repetir un filtro acota en vez de sustituir.

## v0.7.0

Soporte de los buzones de Google Groups que un archivo de Takeout incluye junto a la exportación de Gmail. 13 tests nuevos (215 en total). **El formato del índice cambia, así que todos los `.mboxshell.idx` existentes se reconstruyen en la primera apertura.**

- Nuevo: **los buzones de Google Groups de Google Takeout se tratan ya como buzones de primera clase.** Un archivo de Takeout contiene dos tipos distintos de mbox, no uno: además de la exportación de Gmail, cada grupo del que la cuenta es propietaria se exporta como `Grupos/googlegroups.com/<grupo>@googlegroups.com/temas.mbox`. En el archivo con el que se ha desarrollado esto, ese era el fichero más grande de toda la exportación — 636 MB / 6.787 mensajes, frente a los 292 MB del mbox de Gmail. Se contemplan cuatro detalles propios de Groups: el formato de la fecha del sobre, la ausencia de etiquetas, el nombre de fichero que no dice nada y el identificador de conversación explícito. En [`docs/GOOGLE-GROUPS.md`](docs/GOOGLE-GROUPS.md) están la estructura, la cobertura de cabeceras medida y las reglas exactas (en inglés).
- Corregido: **la fecha del sobre `From ` de un mensaje de Groups ya no se resuelve como una fecha inventada.** Google Groups escribe el desplazamiento horario *antes* del año (`Thu Apr 16 09:53:04 +0000 2015`), cosa que asctime no admite, así que no encajaba ninguno de los formatos conocidos y un mensaje sin `Date:` legible acababa en un último recurso que devolvía un `2000-09-16` verosímil pero falso — sin error ninguno, solo con el orden y los filtros por fecha corrompidos. El formato se reconoce ahora, después del asctime normal, al que no ensombrece.
- Nuevo: **el grupo aparece como etiqueta virtual**, de modo que la barra lateral sirve para todo el archivo de Takeout y no solo para su mitad de Gmail. Se toma de `X-Google-Groups`, con `X-BeenThere` de reserva y restringido a `googlegroups.com` (es una cabecera genérica de listas de correo que Mailman también escribe). Se *añade* a `X-Gmail-Labels` en lugar de sustituirla: en un buzón de Groups esa cabecera guarda el estado del tema traducido (`El tema se ha fijado`, `Las respuestas del tema están bloqueadas`), que merece la pena conservar.
- Corregido: **un buzón de Groups ya no se muestra como `temas`.** El fichero se llama siempre `temas.mbox` — `topics.mbox` y equivalentes en el resto de idiomas — y quien lo identifica es el directorio padre `<grupo>@googlegroups.com`. `presentation_path` lo resuelve ahora igual que ya resolvía el paquete `Inbox.mbox/mbox` de Apple Mail, así que el nombre del grupo es lo que muestra la TUI y lo que graba `merge --source-header`.
- Corregido: **la barra de título de la TUI mostraba el nombre de fichero en crudo.** Llamaba a `file_name()` directamente en vez de resolver el nombre del buzón, así que enseñaba el `temas.mbox` traducido en una exportación de Groups y un `mbox` pelado en un almacén de Apple Mail.
- Nuevo: **las conversaciones se agrupan por `X-GM-THRID` cuando el buzón lo trae.** Las exportaciones de Gmail y de Groups llevan un identificador de conversación asignado por el servidor. El árbol de referencias JWZ no cambia; el identificador solo sustituye a la heurística del asunto en el paso final que fusiona contenedores raíz, donde agrupar por asunto normalizado fusiona de más (toda conversación titulada «Hola» acaba en un mismo hilo) y de menos (una respuesta con el asunto editado se separa). En el buzón de referencia: 1.927 → 1.958 hilos, y el hilo mayor soltó 7 mensajes que no le correspondían (73 → 66).
- Corregido: **un mensaje con el `Message-ID` repetido ya no desaparece de la vista de hilos.** La segunda copia se quedaba con el contenedor que había reclamado la primera, cuyo índice dejaba de estar referenciado por nada — el buzón de referencia mostraba 6.785 de sus 6.787 mensajes en modo hilos. La segunda copia recibe ahora un identificador propio y sigue llegando a su conversación a través de sus referencias.
- Corregido: **`-f` estaba reclamado por dos opciones a la vez.** `--force` estaba declarado como global con la forma corta `-f`, que `export` usaba también para `--format`. Las compilaciones en debug entraban en pánico al arrancar `export` (`cargo run -- export …` era inservible) y las de release daban `-f` a `--format` sin avisar. `force` se declara ahora en cada subcomando, así que `-f` sigue significando `--force` en todas partes menos en `export`, donde significa `--format` y `--force` se escribe entero. Las dos posiciones siguen valiendo: `mboxshell -f index x.mbox` y `mboxshell index x.mbox -f`.
- Cambio: **versión del formato de índice 3 → 4; los índices existentes se reconstruyen solos en la primera apertura.** `MailEntry` ha ganado el campo `thread_id`. Como esa reindexación es forzosa de todos modos, esta versión incluye también el cambio de mtime del buzón que estaba aplazado a propósito hasta un cambio de formato intencionado: el índice guarda ahora la fecha de modificación del origen en nanosegundos en vez de en segundos, lo que cierra la ventana de menos de un segundo en la que un buzón reescrito dentro del mismo segundo que su índice parecía intacto y se servía el índice caducado.

## v0.6.2

Corrige la cabecera de buzón de origen en las exportaciones de Apple Mail, y documenta el flag que en v0.6.1 salió sin documentar. 7 tests nuevos (202 en total).

- Corregido: **`merge --source-header` ahora escribe el nombre de buzón que conoce el usuario, no `mbox`.** Apple Mail exporta un buzón como una *carpeta* `Inbox.mbox` que contiene un fichero llamado literalmente `mbox`, que es la ruta que se lee de verdad — así que `X-Mbox-Source` quedaba grabada como `mbox` en todos los mensajes de todos esos buzones, dejando el archivo combinado sin trazabilidad, que es justo para lo que existe la cabecera. La etiqueta se toma ahora del paquete `.mbox` contenedor (`Inbox.mbox`), mientras que un fichero llamado `mbox` que *no* esté dentro de un paquete conserva su propio nombre. Los buzones que compartirían etiqueta se desambiguan entre sí anteponiendo directorios padre (`Trabajo/Inbox.mbox` frente a `Personal/Inbox.mbox`), hasta 4 niveles, y el proceso se detiene cuando un nombre ya no puede crecer, de modo que dos entradas idénticas terminan en vez de trepar hasta la raíz del sistema de ficheros. El mismo nombre se pasa al callback de progreso. Nuevo módulo `mailbox_naming` (`presentation_path` / `display_name` / `unique_display_names`); la etiqueta se sigue saneando antes de llegar a la cabecera.
- Corregido: **la documentación describía un flag `merge --dedup` que no existe.** La deduplicación está activada por defecto y el flag real es `--no-dedup`; los dos READMEs y los dos manuales decían lo contrario, así que quien copiaba el comando documentado se llevaba un error. `--source-header` salió en v0.6.1 sin documentación ninguna — ahora está cubierto en READMEs y manuales, con la regla de nombres de Apple Mail explicada.
- Corregido: la línea de resumen del merge `Tagged with source` estaba escrita en inglés a pelo, mientras el resto pasaba por el catálogo de idiomas — ahora está traducida (`Etiquetados con origen`).
- Mantenimiento: recuperado un `cargo fmt --check` y un `cargo clippy -D warnings` limpios con la toolchain estable actual, cuyo estilo y lints (`clippy::question_mark`) habían empezado a rechazar código que ya estaba en `main`.

## v0.6.1

La fusión (merge) gana una cabecera opcional de buzón de origen. 6 tests nuevos.

- Función: **`merge --source-header` inyecta una cabecera `X-Mbox-Source: <nombre del fichero de origen>` en cada mensaje fusionado**, de modo que un archivo combinado sigue siendo trazable al buzón del que provino cada correo. La cabecera se inserta justo después de la línea sobre `From ` (pasa a ser la primera cabecera real del mensaje), reutiliza el terminador de línea del propio mensaje (CRLF o LF), preserva un BOM UTF-8 inicial y se antepone cuando el mensaje no tiene línea sobre. El nombre del fichero de origen se sanea (se eliminan los caracteres de control, incluidos CR/LF) para que un nombre malicioso no pueda inyectar cabeceras adicionales. Activarla fuerza la ruta de fusión por mensaje (necesita las fronteras de cada mensaje) en vez de la copia rápida de bloque; una fusión normal no cambia. `merge_mbox_files` recibe un nuevo parámetro `add_source_header` y `MergeStats` reporta `source_header_added`.

## v0.6.0

Versión de rendimiento interactivo para buzones grandes (los ficheros de 50 GB / ~500k mensajes que este proyecto busca soportar). No cambia lo que muestra la TUI, solo cuánto trabajo hace por pulsación y por fotograma. 6 tests nuevos.

- Rendimiento: **la vista de mensaje ya no reconstruye ni reajusta todo el cuerpo en cada fotograma.** Renderizar un mensaje volvía a sanear y estilar cada línea y a reajustar (word-wrap) todo el cuerpo dos veces por fotograma —miles de asignaciones para un correo HTML grande— y redibujaba ~10 veces por segundo incluso en reposo. Las líneas ya estilizadas se cachean y se reutilizan hasta que cambia algo que las afecta (el mensaje seleccionado, el ancho del panel, las vistas raw / cabeceras completas o el estado de la búsqueda intra-mensaje), de modo que los fotogramas en reposo y el desplazamiento se saltan la reconstrucción y uno de los dos reajustes.
- Rendimiento: **la búsqueda incremental ahora tiene rebote (debounce) y hace una sola pasada.** Cada tecla en la barra de búsqueda escaneaba todos los mensajes dos veces (más un conjunto hash) de forma síncrona, así que escribir se ralentizaba en buzones grandes. Ahora hace una sola pasada y solo cuando dejas de teclear (~150 ms), de modo que una ráfaga de teclas se funde en una única búsqueda en vez de una por tecla. Pulsar Enter sigue lanzando de inmediato la búsqueda completa (incluido el cuerpo).
- Rendimiento: **seleccionar un mensaje ya no copia en profundidad su cuerpo decodificado.** Mover el cursor clonaba el mensaje decodificado completo —texto, HTML, cabeceras y adjuntos, potencialmente varios MB— fuera de la caché en cada pulsación de flecha. Ahora los cuerpos se comparten por referencia, así que seleccionar es un incremento de contador barato.

## v0.5.3

- Corregido: **el atajo "marcar todos" (`*`) ahora conmuta las filas visibles, no un recuento global.** Comparaba `marked.len()` con el número de filas visibles, así que con un filtro activo — cuando el número de mensajes marcados globalmente coincidía con el de visibles — podía limpiarlo todo (o marcar el conjunto equivocado). Ahora marca las filas visibles, las desmarca si ya están todas marcadas, y nunca toca las marcas fuera de la vista actual.
- Corregido: **un mensaje sin línea en blanco antes del siguiente separador `From ` ya no se descarta silenciosamente del índice.** Ese mensaje (mal formado) nunca finalizaba sus cabeceras, así que el indexador lo saltaba; ahora se emite desde el búfer acumulado.
- Corregido: **la separación cabecera/cuerpo se detecta correctamente en mensajes con finales de línea mixtos.** Un mensaje con cabeceras CRLF pero una línea en blanco solo-LF al principio del cuerpo podía arrastrar texto del cuerpo a la vista de cabeceras en bruto (y viceversa); el límite se toma ahora como el primero de `\n\n` y `\r\n\r\n`.
- Corregido: **la normalización de asuntos para el threading ahora es lineal en vez de O(n²)** — antes convertía a minúsculas todo el asunto por cada prefijo `Re:`/`Fwd:` eliminado — y ya no corre riesgo de panic con un asunto no ASCII.
- Corregido: el hash de contenido de 4 KB del índice ahora se lee de forma determinista (un `read` corto podía hashear una longitud de prefijo distinta entre construcción y carga y provocar una reconstrucción espuria), y el `read_message_at` interno usa una conversión de longitud comprobada en vez de un cast que podía truncar en objetivos de 32 bits.

## v0.5.2

- Seguridad: **las tablas de la CLI de `search` y `stats` ahora sanean los campos de cabecera de los mensajes antes de imprimirlos.** Un asunto o remitente hostil podía llevar secuencias de escape ESC/OSC del terminal (y los encoded-words RFC 2047 se decodifican a bytes de control reales), que se escribían directamente al terminal — la misma clase de inyección de terminal contra la que la TUI ya se protegía. La CLI pasa ahora esos campos por el mismo saneador; la salida `--json` ya era segura.
- Seguridad: **el re-codificador quoted-printable (`export --qp`) ahora está limitado en profundidad.** Un mensaje `multipart/*` profundamente anidado podía recursar sin límite y desbordar la pila; a partir de 32 niveles de anidamiento se emite la parte interna sin cambios.
- Seguridad: **un fichero adjunto `.mboxshell.idx` inverosímilmente grande para su buzón ahora se rechaza antes de leerse en memoria**, así que un índice manipulado no puede forzar una asignación enorme antes de la validación.
- Dependencias: **actualizadas ratatui 0.29 → 0.30 y lru 0.16 → 0.18.** Esto elimina la `lru 0.12.5` vulnerable que ratatui arrastraba de forma transitiva (GHSA-rhfx-m35p-ff5j, un problema de baja severidad de Stacked Borrows en `IterMut`); el árbol de dependencias ahora resuelve una única `lru 0.18`.

## v0.5.1

- Corregido: **al exportar con varios mensajes marcados ahora se escribe cada mensaje marcado en HTML y TXT, no solo el actual.** La exportación a EML y CSV ya respetaba el conjunto marcado, pero HTML y TXT solo escribían el mensaje enfocado, así que exportar una selección marcada producía un único fichero. Ahora ambos escriben un fichero por mensaje marcado, todos a la vez. Gracias a @nekromoff (#20).
- Corregido: **los mensajes sin cabecera `Date:` parseable ahora usan como respaldo la fecha del separador `From ` en vez de 1970.** Los chats de Google Takeout, los borradores y muchos mensajes automáticos no llevan cabecera `Date:`; se marcaban todos con `1970-01-01` y se agrupaban en un extremo de cualquier orden por fecha. Ahora se usa la fecha asctime de la línea `From_` del mbox como respaldo documentado.
- Corregido: **las zonas horarias con nombre CET, CEST y JST ya no se leen como UTC.** El parser RFC 2822 de chrono solo reconoce las obs-zones norteamericanas (EST/EDT/…/PST/PDT) y trataba el resto de zonas alfabéticas como `-0000`, así que el correo europeo/asiático quedaba desviado 1–9 horas — suficiente para cambiar el día del calendario cerca de la medianoche. Ahora las zonas con nombre se sustituyen por su offset numérico antes de parsear, y la tabla de sustitución está ordenada para que `CEST` ya no lo capture la regla de `EST`.
- Docs: eliminada la afirmación de los README sobre entrada `.eml` y de directorio de EML (hoy solo se soporta MBOX), corregida una referencia en CONTRIBUTING a un wrapper `memmap2` con `unsafe` ya eliminado (el código no contiene `unsafe`), y actualizados el banner de versión de los manuales de usuario y la lista de campos de `stats` (recuento de `Message-ID` duplicados).

## v0.5.0

Versión de robustez surgida de una auditoría completa de seguridad y estabilidad de todo el código. Sin cambios funcionales en el uso normal; 13 nuevos tests de regresión.

- Seguridad: **el visor HTML externo ya no recibe el HTML del mensaje sin sanear.** Abrir la parte HTML de un mensaje en el visor configurado con `MBOXSHELL_HTML_VIEWER` escribía el HTML del correo en bruto a un fichero temporal — con un navegador real configurado como visor, el marcado hostil `<script>` / `javascript:` de un correo podía ejecutarse. Ahora el HTML pasa por el mismo saneador `ammonia` que usa la exportación a HTML antes de escribirse, y el fichero temporal se crea con semántica de creación exclusiva, de modo que no puede seguir un enlace simbólico colocado de antemano en un `/tmp` compartido.
- Seguridad: **el indexador en streaming ya no puede quedarse sin memoria por un buzón manipulado o corrupto.** La acumulación por línea y por cabecera durante el indexado está ahora acotada: los bytes retenidos se limitan mientras se sigue consumiendo el recuento real de bytes, así que los offsets de los mensajes se mantienen exactos. Un mensaje con una línea de varios gigabytes sin saltos, o sin línea en blanco antes del siguiente separador `From `, se trunca en memoria en lugar de acumularse sin límite.
- Corregido: **varias entradas que antes provocaban un panic ahora se gestionan de forma segura.** Exportar un mensaje cuyo asunto es una cadena larga no ASCII (CJK, acentos, emoji) cortaba el nombre de fichero generado en mitad de un carácter UTF-8 y provocaba un crash; una etiqueta de Gmail más ancha que la barra lateral hacía lo mismo en cada frame de renderizado. Los nombres de fichero y las etiquetas se truncan ahora en fronteras de carácter. Un filtro de búsqueda `size:` con un valor desmesurado (p. ej. `size:>99999999999gb`) desbordaba y provocaba panic en debug / envolvía a un umbral erróneo en release; ahora cancela el filtro. Un terminal estrecho podía desbordar por abajo la aritmética del relleno de la barra de cabecera. Y un panic hook restaura ahora el terminal (sale del modo raw y de la pantalla alternativa) antes de propagar el panic, así que un crash ya no deja la shell inutilizable.
- Corregido: **los adjuntos se extraen por su posición en el mensaje, no por coincidencia de nombre de fichero.** Un mensaje con varias partes que comparten un nombre de fichero (p. ej. tres `image.png` en línea) exportaba antes los bytes de la *primera* parte para todas — corrupción silenciosa de datos al "guardar todos los adjuntos" — y un adjunto sin nombre de fichero no se podía extraer en absoluto. Ahora cada parte registra su índice y se localiza por él.
- Corregido: **la fusión byte-exacta de MBOX ya no corrompe su salida, y `--no-dedup` es accesible.** La ruta de fusión sin deduplicación leía la entrada como líneas UTF-8, lo que abortaba ante cualquier byte de 8 bits (habitual en correo real) y reescribía CRLF a LF; ahora copia los bytes en bruto tal cual. La fusión escribe en un fichero temporal y lo renombra al terminar con éxito, así que un error a mitad de la fusión nunca deja una salida a medio escribir. `mboxshell merge` incorpora una opción `--no-dedup` — la ruta byte-exacta era antes inalcanzable porque el antiguo booleano `--dedup` tenía por defecto `true` y no se podía desactivar. Las exportaciones de un solo mensaje a EML / HTML / TXT ya no se sobrescriben silenciosamente entre sí ante una colisión de nombre; el segundo fichero recibe un sufijo `_1`, igual que el exportador de adjuntos.

## v0.4.7

- Corregido: **artefactos residuales en pantalla en la TUI causados por caracteres de control en el texto de los mensajes.** Los caracteres de control en bruto de un mensaje (los tabuladores eran el culpable típico, en cuerpos e incluso cabeceras) se escribían al terminal tal cual; el terminal movía el cursor por su cuenta, desincronizando el diffing de celdas de ratatui respecto a lo que había realmente en pantalla, así que fragmentos de mensajes vistos antes sobrevivían en zonas que la interfaz creía vacías. Todo el texto renderizado — cuerpo, vista raw, cabeceras y columnas de la lista — se sanea ahora antes de dibujar: los tabuladores se expanden a tab stops de 8 columnas y el resto de caracteres de control se muestran como un `�` visible. Los offsets de la búsqueda dentro del cuerpo se ajustaron en consecuencia, así que el resaltado de coincidencias sigue alineado. Gracias a @jpetrina por el reporte y por verificar el fix (#17).

## v0.4.6

- Corregido: **los correos citados verbatim dentro del cuerpo de un mensaje ya no parten el mensaje que los contiene.** Una línea que empieza por `From ` ahora solo separa mensajes cuando es estructuralmente un separador mbox real — `From <remitente> <fecha asctime>` terminando justo después de la fecha (con zona horaria opcional), o una línea `From ` desnuda sin nada detrás (como las escribe Thunderbird al exportar una cuenta de Gmail). Los correos de `git format-patch` citados — cuyo pseudo-separador lleva la fecha mágica fija de git `Mon Sep 17 00:00:00 2001` — se tratan como contenido dentro de un buzón normal, mientras que un fichero que *empieza* por uno (una serie de parches, que es mbox válido en sí misma) sigue separándose en cada parche. Se ha subido la versión del formato de índice, así que los índices existentes se reconstruyen automáticamente con los límites corregidos. Gracias a @jpetrina por el reporte, la depuración al momento y el fix de los separadores desnudos (#16).
- Cambiado: **la búsqueda por metadatos y la ordenación por columnas reservan mucha menos memoria.** La comparación sin distinción de mayúsculas ya no pasa a minúsculas cada campo de cada entrada por término de búsqueda (los campos ASCII se comparan in situ; los no-ASCII conservan el folding Unicode completo), y ordenar por Remitente/Asunto calcula la clave de cada fila una sola vez en lugar de dos veces por comparación — ambas cosas se notan en buzones con cientos de miles de mensajes.

## v0.4.5

- Seguridad: **un fichero de índice corrupto o manipulado ya no puede provocar una reserva de memoria gigante.** Al cargar un `.mboxshell.idx`, ahora se valida que el `offset + length` de cada entrada (con aritmética segura frente a desbordamientos) cae dentro del tamaño real del MBOX; un índice con entradas fuera de rango se trata como inválido y se reconstruye, igual que cualquier otro índice obsoleto. Las longitudes de mensaje también se convierten con una conversión comprobada en el store, en vez de un cast silencioso que podía truncar en sistemas de 32 bits.
- Seguridad: **las exportaciones a CSV ahora protegen contra la inyección de fórmulas de hoja de cálculo.** Los valores que empiezan por `=`, `+`, `-`, `@`, tabulador o CR reciben un `'` inicial para que Excel/LibreOffice los muestren como texto en vez de evaluarlos como fórmulas — un asunto tipo `=cmd|...` en un mensaje de spam era el vector típico al abrir el CSV exportado en una hoja de cálculo.
- Cambiado: **los binarios de release ahora son más pequeños y algo más rápidos** — compilados con LTO thin, una sola unidad de codegen y símbolos eliminados mediante una nueva sección `[profile.release]`.
- Cambiado: mantenimiento de CI/build — caché de cargo en CI con cancelación automática de runs supersedidos, fmt/clippy se ejecutan una sola vez en Linux en vez de en cada SO, token del workflow restringido a solo lectura, `cross` se instala como binario precompilado y pinneado en vez de compilarse desde el HEAD de git, builds con `--locked`, y eliminadas las dependencias sin uso `memmap2` y `byteorder`.

## v0.4.4

- Corregido: **las líneas de cabecera que caen justo en el límite del búfer de lectura de 1 MB ya no se parten**, algo que antes truncaba las cabeceras de un mensaje y descartaba todo lo que venía después del punto de corte (`Subject`, `Date`, …). Los mensajes afectados aparecían con fecha `1970-01-01` y asunto `unknown`, e inflaban el recuento de mensajes. El lector de líneas ahora acumula una línea física completa a través de las recargas del búfer en vez de tratar un fragmento parcial como una línea completa. Gracias a @jpetrina por el diagnóstico preciso y la propuesta de corrección (#15).

## v0.4.3

- Añadido: el comando `stats` ahora muestra una **línea `Duplicados`** que cuenta los mensajes que repiten un `Message-ID` ya visto, junto al número de IDs distintos — p. ej. `Duplicados  185 (42 IDs únicos)`. Los mensajes sin `Message-ID` no se cuentan como duplicados. Las mismas cifras `duplicates` / `unique_ids` se incluyen en `stats --json`. Gracias a @jpetrina (#14).
- Cambiado: el **cuerpo del mensaje y los valores de las cabeceras ahora se muestran en un casi-blanco más brillante** (`rgb(235,235,245)` en vez de `rgb(220,220,230)`), para mejor contraste sobre fondos negros — especialmente en terminales translúcidos donde el tono anterior podía verse apagado (#13).

## v0.4.2

- Corregido: la búsqueda en el cuerpo con `n` / `N` ahora **desplaza de forma fiable la coincidencia enfocada hasta la vista**. El auto-scroll medía la posición en líneas *sin envolver*, mientras que el cuerpo se desplaza sobre filas *envueltas*, así que en mensajes con líneas largas la coincidencia podía quedar fuera de pantalla y `n`/`N` parecían no hacer nada. Ahora el desplazamiento tiene en cuenta el ajuste de línea (usa el propio word-wrap de ratatui para mapear una coincidencia a su fila en pantalla), lo que además permite desplazar el cuerpo limpiamente hasta el final (#12).
- Cambiado: el prompt de búsqueda en el cuerpo ahora aparece en la **parte superior del panel del mensaje**, justo al lado del cuerpo que se busca, en vez de en la barra inferior global (#12).
- Añadido: **navegación vertical con teclado en el popup de Filtros de búsqueda.** `↑` / `↓` se mueven entre campos (junto a `Tab` / `Shift-Tab`) y `RePág` / `AvPág` (o `Inicio` / `Fin`) saltan al primer / último campo. Los selectores de Tamaño y Etiqueta ahora cambian su valor con `←` / `→` (manteniendo `j` / `k` como alias), ya que las flechas ahora se usan para moverse entre campos (#13).

## v0.4.1

- Añadido: **búsqueda interactiva dentro del cuerpo del mensaje abierto**, al estilo less/vim. Con el panel de mensaje enfocado, `/` abre un prompt que resalta todas las coincidencias en vivo según escribes; `Enter` confirma y las mantiene navegables; `n` / `N` saltan a la coincidencia siguiente/anterior con auto-scroll que la centra en pantalla; un contador `[ actual/total ]` aparece en el borde del cuerpo junto al indicador de scroll; `Esc` primero limpia las coincidencias y luego vuelve a la lista. La búsqueda no distingue mayúsculas y es compatible con Unicode. La búsqueda global con `/` no cambia en el resto de paneles (#12).

## v0.4.0

- Añadido: la vista previa del mensaje ahora muestra un **indicador de posición de scroll** en la esquina inferior derecha de su borde, para saber de un vistazo si el cuerpo se puede desplazar y por dónde vas — `[ Todo ]` cuando cabe entero, `[ ↓ Inicio ]` al principio, `[ ↕ NN% ]` en medio y `[ ↑ Fin ]` al final (#10).
- Corregido: **«buscar dentro de resultados previos» ahora funciona de forma fiable en todo el flujo.** El interruptor se reiniciaba en silencio cada vez que se reabría el popup de filtros, así que refinar un conjunto de resultados con un segundo campo (p. ej. una búsqueda de Texto/cuerpo tras una de Asunto) volvía a escanear el índice completo. Ahora es un modo de ámbito persistente respetado por todos los puntos de búsqueda, y solo se descarta cuando el ámbito se reinicia de verdad — al cambiar el filtro de etiqueta o salir de la búsqueda con `Esc` (#11).
- Añadido: `build_index_cancelable()` — variante cancelable de la construcción del índice que consulta un callback `should_cancel` por cada mensaje y aborta sin escribir un índice parcial, para integraciones que necesitan interrumpir un indexado largo (p. ej. la app de macOS). `build_index()` no cambia y es totalmente retrocompatible.

## v0.3.8

- Añadido: `Shift+↑` / `Shift+↓` (y `Shift+RePág` / `Shift+AvPág`) ahora hacen scroll del cuerpo del mensaje seleccionado en el panel de previsualización sin salir de la lista de mensajes, de modo que puedes leer un correo largo manteniendo la navegación de la lista con las flechas normales (#8).
- Cambiado: los atajos sueltos de la barra de estado ahora son consistentemente en minúscula — `F:Filtros` → `f` y `L:Etiquetas` → `l`. Las teclas `F`/`L` en mayúscula siguen funcionando como alias ocultos, así que la memoria muscular existente se mantiene (#9). Los atajos emparejados con Shift (`s`/`S`, `h`/`H`, `n`/`N`, `a`/`A`, `g`/`G`) no cambian.

## v0.3.7

- Corregido: las búsquedas lanzadas desde la barra de búsqueda ahora respetan el filtro de etiqueta activo en la barra lateral. Cuando había una etiqueta seleccionada, escribir una consulta y pulsar `Enter` perdía el scope y buscaba contra todos los mensajes del índice; la barra ahora deriva un conjunto de restricción a partir de la etiqueta activa e intersecta los resultados con él (#7). El camino de consulta vacía honra el mismo scope, así que limpiar la consulta ya no escapa de la etiqueta.

## v0.3.6

- Corregido: las búsquedas de texto libre y `body:`/`filename:` ya no congelan la interfaz. v0.3.5 hizo que el campo `Texto` escaneara el cuerpo de los mensajes, pero ese escaneo se ejecutaba de forma síncrona en el hilo de la UI, así que en un buzón grande la app entera se bloqueaba hasta terminar, sin progreso ni forma de cancelar (#6). El escaneo del cuerpo ahora corre en un **hilo en segundo plano**: la interfaz sigue respondiendo, muestra el progreso en vivo (`Buscando en los cuerpos N/M`) y se puede cancelar con **Esc**. Las búsquedas solo de metadatos (`from:`, `subject:`, …) siguen resolviéndose al instante en línea.
- Cambio: un valor de varias palabras en el campo `Texto` ahora coincide con los mensajes que contienen **todas** las palabras (AND), buscadas en asunto/remitente/destinatario **y** en el cuerpo, en vez de buscar esa frase contigua exacta. Los valores por campo (`subject:`, `from:`, …) se siguen tratando como frases entrecomilladas.

## v0.3.5

- Corregido: el campo `Texto` del popup de Filtros de Búsqueda (y cualquier búsqueda de texto libre / palabra suelta) ahora busca también en el **cuerpo del mensaje**, además de en asunto/remitente/destinatario. Antes solo miraba los metadatos de las cabeceras, así que una palabra que solo estaba en el cuerpo no devolvía resultados — lo que hacía que combinar `Texto` + `Asunto` "no siempre encontrara la coincidencia" (#4, #6) y que `Buscar en los resultados anteriores` pareciera roto, porque su búsqueda base no devolvía nada (#5). El filtrado mientras escribes sigue siendo solo de metadatos e instantáneo; el escaneo del cuerpo se ejecuta al pulsar `Enter`, con el mismo coste que una consulta `body:` explícita. Las consultas OR y los términos por campo no cambian.

## v0.3.4

- Nuevo: casilla `Buscar en los resultados anteriores` en el popup de Filtros de Búsqueda (`F`). Al activarla, la nueva consulta se intersecta con lo que estuviera visible al abrir el popup, permitiendo refinar progresivamente un conjunto de resultados (#5).

## v0.3.3

- Fix: el popup de Filtros de Búsqueda (`F`) ahora entrecomilla los valores con espacios al construir la query interna, de modo que combinar `Text` + `Subject` (o cualquier par de filtros cuando uno contiene espacios) ya no rompe la consulta partiéndola en términos AND independientes (#4).
- Fix: las frases entrecomilladas en la búsqueda por metadatos ahora usan coincidencia por substring en vez de igualdad estricta, igual que ya hacía la búsqueda fulltext y como cabe esperar de queries como `subject:"informe mensual"` (#4).
- Nuevo: pista `F: Filtros` en el pie de la lista de mensajes para que el popup visual de filtros sea descubrible sin abrir la ayuda (#3).

## v0.3.2

- Renderizado HTML: la vista interna del mensaje ahora usa el crate `html2text`, por lo que tablas, listas, encabezados y enlaces se ven correctamente (#1).
- Nuevo atajo `H`: abre el cuerpo HTML del mensaje actual en un visor externo (configurable con `MBOXSHELL_HTML_VIEWER`, por defecto `w3m`; funciona con `chawan`, `lynx -dump`, `pandoc`, etc.). La TUI suspende la pantalla alternativa mientras corre el visor y la restaura al salir (#1).
- Nuevo formato de exportación `html`: `mbox-tui export ... --format html` y una nueva opción HTML en el popup de exportación. Produce una página HTML autocontenida con los headers en una tabla y el cuerpo HTML original (o texto envuelto en `<pre>`). **Los cuerpos HTML se sanitizan por defecto** (scripts, manejadores `on*`, iframes y URLs `javascript:` se eliminan vía el crate `ammonia`); usa `--raw-html` para conservar el markup original (solo recomendado para archivado local) (#1).
- La barra de búsqueda ahora muestra una chuleta de sintaxis en línea (`from: to: subject: body: date:` …) cuando está vacía, para que el lenguaje de búsqueda sea descubrible sin leer la documentación (#1).
- Nuevo flag `--qp` en `export ... --format eml`: re-codifica los cuerpos de texto de 8 bits como quoted-printable, de modo que el EML resultante es ASCII puro de 7 bits. Ayuda a herramientas estrictas con UTF-8 como `eml-extractor` y `emlAnalyzer`. **Funciona tanto para mensajes single-part como multipart** — el árbol MIME se recorre recursivamente y cada hoja text/* se re-codifica en su sitio (#1).
- CI: bump de `actions/checkout`, `actions/upload-artifact` y `actions/download-artifact` a v5 (Node 24 nativo) antes del fin de Node 20 en GitHub (sep 2026).

## v0.3.1

- Fix: la barra de búsqueda registraba dos veces cada tecla y cada carácter pegado en Windows Terminal y en terminales con el protocolo kitty (#2). Ahora los eventos se filtran por `KeyEventKind::Press`.
- Fix: en el layout pantalla completa (`1`), pulsar `Tab`/`Enter` sobre un mensaje ahora muestra la vista del mensaje a pantalla completa y `Tab`/`Esc` vuelve a la lista (#1). Antes el foco cambiaba pero no se veía nada nuevo.
- Fix: la exportación a `.eml` ahora revierte el escapado mboxrd `>From ` y recorta el salto de línea separador del MBOX, produciendo ficheros conformes a RFC 5322 que aceptan los parsers estándar (#1).

## v0.3.0

- Popup de filtros de búsqueda (`F`): formulario visual para construir queries sin recordar la sintaxis (from, to, subject, rango de fechas, tamaño, adjuntos, etiqueta).
- Contador de resultados en la barra de búsqueda: muestra `(N / total)` mientras escribes.
- Historial de búsqueda: las teclas Arriba/Abajo en la barra de búsqueda navegan por consultas anteriores, con indicador `[history]`.
- Nuevas entradas en la ayuda para el atajo `F` e historial de búsqueda.
- Internacionalización completa EN/ES: todos los textos de la TUI y CLI (~150 claves de traducción), detección automática del idioma del sistema o selección manual con `--lang en|es`.

## v0.2.0

- Búsqueda incremental: la lista de mensajes se filtra mientras escribes (solo campos de metadatos; búsqueda full-text se ejecuta al pulsar Enter).
- Título dinámico en la vista de mensaje muestra el modo actual: `[RAW]` o `[HEADERS]`.
- Scroll proporcional con PageDown/Up en la vista de mensaje (se adapta a la altura real del viewport).
- Indentación mejorada en vista de hilos con conectores verticales (`│└`) y profundidad limitada a 4 niveles.
- Referencia completa de comandos CLI añadida a la documentación.

## v0.1.2

- Borde del panel activo resaltado en cyan para indicar claramente el foco.
- Barra de estado contextual: los atajos cambian según el panel enfocado.
- Número de versión visible en la esquina inferior derecha.
- Popup de ayuda reorganizado en columnas múltiples (se adapta al ancho del terminal).
- Popup de ayuda muestra nombre de la app, versión, licencia y autor.

## v0.1.0

- Versión inicial.
- Parser MBOX streaming (maneja archivos de 50 GB+ sin cargar en memoria).
- Índice binario persistente para re-aperturas instantáneas.
- Interfaz de terminal completa con navegación estilo vi y tres modos de layout.
- Soporte de etiquetas Gmail (X-Gmail-Labels) con filtrado en panel lateral.
- Búsqueda avanzada: `from:`, `to:`, `subject:`, `body:`, `date:`, `size:`, `has:attachment`, `label:`.
- Agrupación en conversaciones (algoritmo JWZ).
- Exportación a EML, TXT, CSV con extracción de adjuntos.
- Interfaz bilingüe (Inglés / Español).
