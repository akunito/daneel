<h1 align="center">Daneel</h1>

> This Spanish page is behind the English one and may still describe things that are not built (waking a machine, among others). The English page is the reference.

<p align="center">
  Mira y abre las sesiones tmux de todos tus equipos desde cualquiera de ellos. Construido sobre tmux y SSH normal dentro de tu propia red.<br>
  El estado de los agentes de cada equipo en tu propia barra de tmux, sesiones remotas como pestañas, sesiones nuevas en el equipo que elijas, sesiones que se mueven de un equipo a otro, plugins opcionales que priorizan lo local.<br>
  <sub>Se llama así por R. Daneel Olivaw, el robot de las novelas de Isaac Asimov que guía a la humanidad en silencio durante veinte mil años: agentes trabajando en todos tus equipos, y un supervisor que solo aconseja.</sub>
</p>

<p align="center">
  <img alt="Estado: en desarrollo, sin versión publicada" src="https://img.shields.io/badge/estado-en%20desarrollo-c7ae95?style=for-the-badge&labelColor=1c2023">
  <img alt="Linux, tmux 3.8a" src="https://img.shields.io/badge/Linux-tmux%203.8a-95aec7?style=for-the-badge&labelColor=1c2023">
  <img alt="Transporte: OpenSSH, sin relé, sin nube" src="https://img.shields.io/badge/transporte-solo%20OpenSSH-95c7ae?style=for-the-badge&labelColor=1c2023">
  <img alt="Rust, solo la biblioteca estándar" src="https://img.shields.io/badge/Rust-solo%20std-c79595?style=for-the-badge&labelColor=1c2023">
  <a href="LICENSE"><img alt="Licencia: GPL-3.0" src="https://img.shields.io/badge/licencia-GPL--3.0-ae95c7?style=for-the-badge&labelColor=1c2023"></a>
</p>

<p align="center"><a href="README.md">🇬🇧 English version</a> · <b>Español</b></p>

> **Se apoya en [tmux](https://github.com/tmux/tmux), [tmux-resurrect](https://github.com/tmux-plugins/tmux-resurrect) y [tmux-continuum](https://github.com/tmux-plugins/tmux-continuum), y toma ideas de [Herdr](https://github.com/herdrdev/herdr).** tmux es el motor y lo sigue siendo: este proyecto no lo sustituye, añade una capa para que un equipo vea y abra las sesiones de los demás. resurrect y continuum conservan las sesiones entre reinicios. Varias ideas del panel vienen de Herdr (Apache-2.0) — la lista está en [Funciones](#funciones); no se usa código de Herdr. Si hoy quieres un entorno completo para agentes de código, Herdr es el proyecto más completo: dale una estrella y apóyalo.

<p align="center">
  <img src="docs/img/main.png" width="880" alt="Una ventana de tmux en el equipo desk: Claude Code a la izquierda, el registro de un servidor de desarrollo a la derecha y abajo la barra de Daneel con los recuentos de agentes, píldoras locales, píldoras remotas con la ficha de su equipo y una fila con el estado de los equipos">
</p>

> **Estado: en desarrollo, sin ninguna versión publicada.** La parte de solo lectura funciona y pasa sus pruebas en el laboratorio: el estado de los agentes de cada equipo en una orden, en la barra de tmux y en un panel. Acaba de llegar a su primer escritorio real, y aún nada mueve una sesión entre equipos. [Qué funciona hoy](#estado-y-hoja-de-ruta) es la lista exacta; todo lo demás de este README está planificado.
>
> Todas las imágenes son maquetas de diseño o diagramas con datos inventados: los equipos (desk, laptop, server, tablet), proyectos, sesiones, identificadores y cifras son ficticios. Las cifras marcadas como *medido* salen de las pruebas, o de prototipos desechables hechos durante el diseño; todo lo demás es un objetivo o una estimación.

## Qué es

Daneel es una herramienta para quien trabaja en tmux en más de un equipo, normalmente con agentes de código como Claude Code, OpenCode o Codex en varias pestañas. Desde cualquiera de tus equipos ves en tu propia barra de tmux qué agentes preguntan algo, fallaron, terminaron o están trabajando en cada equipo; abres una sesión de otro equipo como una pestaña; arrancas una sesión nueva en el equipo que elijas; y mueves una sesión de Claude Code de un equipo a otro, por ejemplo para liberar memoria de un sobremesa o para seguir en un portátil después de apagar el sobremesa.

Empezó como el problema diario de una persona: agentes corriendo en un sobremesa y un portátil en casa, contestados desde el equipo que estuviera a mano, con SSH y `tmux attach` como únicas herramientas. El diseño conserva exactamente esas herramientas y añade una capa fina encima. Está escrito en **Rust usando solo la biblioteca estándar**, dejando todo lo pesado o delicado para la seguridad a los programas que ya lo hacen bien (`ssh`, `curl`, `tmux`, servidores de modelos), y está diseñado **con la verificación primero**: cada paso tiene una capa de pruebas capaz de detectar sus fallos antes de publicarse. Buena parte del código lo escribe un agente de programación con IA (Claude) bajo la dirección del dueño del proyecto, y lo revisan otros modelos de IA y el propio dueño; [Diseño](docs/design.es.md) explica exactamente cómo.

El modelo de seguridad en un párrafo: todo viaja por el OpenSSH que ya usas. Daneel no abre puertos, no usa relés ni servicios en la nube y no necesita cuenta. Sus conexiones nunca reenvían tu agente SSH. El servicio de fondo que vigila tus equipos entra con tus propias claves de ssh, salvo que le des una clave propia (`ssh.identity`), que cada equipo puede limitar a órdenes de solo lectura; hasta entonces puede hacer allí todo lo que puedes hacer tú. Daneel lee el estado de tus servidores tmux y ejecuta órdenes de tmux en ellos; no toca tus ficheros de configuración de tmux ni los de tus proyectos. Quien pueda abrir una sesión a través de él puede escribir en un shell de ese equipo, igual que con `ssh`: la frontera es quién tiene una clave. Los plugins son todos opcionales, vienen apagados, están pensados para correr aislados y dejan los datos en tus propios equipos salvo que subas ese límite para una tarea concreta.

Licencia: **GPL-3.0** (`LICENSE`). Puedes hacer un fork, modificarlo y redistribuirlo; los forks y las versiones modificadas tienen que seguir bajo la GPL-3.0, conservar los avisos de copyright que dan crédito al autor original y publicar su código.

## Descarga

Todavía no hay ninguna versión publicada. La primera será la fase **R1a**, la parte de solo lectura (ver [Estado y hoja de ruta](#estado-y-hoja-de-ruta)), empaquetada como flake de Nix con un módulo de Home Manager que no hace nada hasta que lo activas; una vez activado instala además el agente, arranca el servicio que vigila tus equipos y, en Linux, añade una entrada de escritorio (cada cosa se puede apagar). Hasta entonces puedes [compilarla desde el código](#compilar-desde-el-código). Cómo instalarlo hoy con Nix y Home Manager, qué funciona sin Nix, qué no está probado y cómo quitarlo otra vez: [docs/install.es.md](docs/install.es.md).

## Funciones

Este es el diseño completo; [lo que funciona hoy](#estado-y-hoja-de-ruta) es una parte pequeña. Las capturas son maquetas de diseño con datos inventados.

Inspirado en Herdr:

- **Catálogo de equipos con estado en vivo** — cada equipo aparece en línea, reconectando, dormido, apagado o con la autenticación fallida, y cada sesión con el estado de su agente. Cuando un equipo desaparece, su último árbol conocido sigue visible, atenuado, con la antigüedad de la última foto; los datos viejos nunca se muestran como vivos.
- **Vista estrecha** — a 64 columnas o menos la barra pasa a dos filas de estado con un selector, así la misma herramienta funciona en el cliente SSH de un móvil.
- **Reintentos escalonados** — de 0,5 s hasta 120 s entre intentos, que vuelven a empezar tras 60 s de conexión estable, y un reintento 2 s después de que el equipo despierte.
- **Estado «visto»** — un agente que terminó sigue marcado como nuevo hasta que lo ves: cuando a un cliente se le muestra su ventana (cambias a ella o a su sesión, te conectas, o el terminal recupera el foco), el panel activo de esa ventana queda visto; también lo marcan <kbd>x</kbd> en el panel, Mark seen en el menú de la pestaña y `daneel seen @WINDOW`. Abrir como vista el agente de otro equipo lo marca visto allí. En Daneel «visto» se guarda por servidor tmux, no por cliente: marcado una vez, queda visto en todos los clientes de ese servidor. Un agente que termina en la ventana que estás mirando sigue marcado hasta que esa ventana se vuelve a mostrar o lo marcas; un cliente en modo control no cuenta como mirar, ni, con `focus-events` de tmux activado, un terminal que ha perdido el foco, hasta que lo recupera o su cliente cambia de sesión.
- **Aviso con retraso y nueva comprobación** — antes de enviar un aviso se vuelve a comprobar el estado, así un agente que pregunta y recibe respuesta en segundos no te molesta.
- **Compatibilidad del protocolo por capacidades anunciadas**, no por número de versión exacto, y una foto nueva siempre que se pierden eventos.

Nuevo en este proyecto:

- **Tus sesiones de tmux de siempre** — sin multiplexor nuevo ni formato de sesión nuevo: las sesiones que ya tienes, restauradas por resurrect y continuum, son las que ves y abres.
- **Recuentos de agentes y fichas de equipo en tu barra** — un segmento cuenta los agentes que preguntan, fallaron, terminaron sin ver y trabajan en todos los equipos; una ficha por equipo dice si está en línea, reconectando, dormido o apagado. Una píldora muestra el estado del panel activo de su pestaña: pregunta, error, terminado (sin ver), trabajando o inactivo.
- **Pestañas remotas en tu propia barra** — una sesión de otro equipo se abre como pestaña de tu tmux, con la ficha del equipo en su píldora y el estado del agente remoto. La pestaña es un cliente que entra sin cambiar el tamaño de tus ventanas mientras el propio terminal del sobremesa esté conectado.
- **Estado del agente por panel** — pregunta (permiso, pregunta o autenticación), error, terminado, trabajando, inactivo, con el vocabulario del protocolo de estado de programas OSC 7501. Todavía ningún agente muestra un estado por sí mismo: tiene que ponerlo un hook tuyo ([qué opciones del panel](docs/configuration.md#on-each-host)); hay hooks previstos para Claude Code y OpenCode. La versión en desarrollo de tmux (prevista para 3.9) expone OSC 7501 como formato, y Daneel prevé leerlo, para que también aparezca un agente que lo emita (Codex, por ejemplo); hoy nada lo lee.
- **Una cola de atención entre equipos** — <kbd>prefijo</kbd> <kbd>a</kbd> salta al siguiente agente que te necesita, en cualquier equipo; al contestar uno te ofrece el siguiente.
- **Sesión nueva en el equipo que elijas** — eliges el equipo y la carpeta del proyecto; la sesión se abre allí y aparece en todas las barras.
- **Mover una sesión entre equipos** — la sesión de Claude Code se cierra en un equipo y se reanuda en el otro con el mismo identificador, con una tarjeta de traspaso: último prompt, última respuesta, rama y lo que se queda atrás.
- **Nunca dos escritores** — si una sesión ya está abierta en otro equipo puedes verla desde allí, quedártela (primero se cierra allí) o bifurcarla en una copia con el nombre que elijas. El mismo transcript nunca se escribe desde dos equipos.
- **Continuar después de un apagado** — las sesiones que un equipo liberó al apagarse se pueden continuar en otro con el mismo identificador. Despertar un equipo dormido no forma parte del diseño por ahora.
- **Exportar** — el historial de una sesión como texto plano, texto con colores, HTML, transcript en Markdown, grabación asciicast o paquete JSON, con la redacción de secretos activada por defecto.
- **Vista previa de enlaces (plugin)** — <kbd>Alt</kbd>+clic en una URL de cualquier panel para una vista previa rápida sin JavaScript, o clic derecho para *Abrir en mi navegador principal*, *Copiar URL* y *Enviar al móvil*. Una dirección `localhost` de otro equipo se abre por un túnel sobre la conexión SSH que ya existe, que se cierra con la vista previa.
- **Visor con formato (plugin)** — los ficheros se abren con el formato de su tipo (Markdown, código, JSON, TOML, YAML, CSV, diffs, HTML, SVG, PDF, transcripts de agentes) y <kbd>r</kbd> cambia al fichero en crudo, recordado por tipo. Lo pintan herramientas externas (bat, glow, delta, jq, chafa), con texto plano si no hay ninguna; <kbd>e</kbd> edita en tu `$EDITOR` en el equipo que tiene el fichero, <kbd>p</kbd> añade una vista previa de Markdown en vivo.

### Cada día

<table>
  <tr>
    <td width="50%"><img src="docs/img/panel.png" alt="El panel: primero lo que te necesita, luego cada equipo con sus sesiones, y una vista previa del agente elegido"><br><sub><b>Panel</b> — <kbd>prefijo</kbd> <kbd>g</kbd>: primero lo que te necesita, luego cada equipo, con vista previa en vivo</sub></td>
    <td width="50%"><img src="docs/img/menu.png" alt="Menú del clic derecho sobre una píldora remota con abrir, solo ver, mover a, bifurcar aquí, exportar y cerrar la vista"><br><sub><b>Clic derecho en una píldora</b> — el menú de la sesión; <kbd>prefijo</kbd> <kbd>u</kbd> lo abre desde el teclado</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/palette.png" alt="Paleta de órdenes buscando mo, y la lista de teclas de Daneel"><br><sub><b>Lista de teclas y paleta</b> — todas las teclas de Daneel en <kbd>?</kbd> en el panel, todas las acciones en <kbd>prefijo</kbd> <kbd>v</kbd></sub></td>
    <td width="50%"><img src="docs/img/export.png" alt="Diálogo de exportar con seis formatos, la redacción activada y una vista previa con una clave tapada"><br><sub><b>Exportar</b> — seis formatos, redacción activada por defecto, nunca sobrescribe</sub></td>
  </tr>
</table>

### Entre equipos

<table>
  <tr>
    <td width="50%"><img src="docs/img/move.png" alt="Un movimiento en el paso 5 de 9 con una tarjeta de traspaso, y otro rechazado porque el agente está ocupado"><br><sub><b>Mover</b> — nueve pasos visibles; se rechaza si el agente está ocupado o la caja de entrada no está vacía</sub></td>
    <td width="50%"><img src="docs/img/continue.png" alt="El panel en laptop mientras desk duerme: despertar desk, sesiones que se pueden continuar aquí, un lease retenido y una tarjeta de traspaso"><br><sub><b>Continuar aquí</b> — el sobremesa duerme; las sesiones que liberó siguen en el portátil</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/fork.png" alt="Diálogo para una sesión ya abierta en laptop: verla desde aquí, quedársela o abrir una copia con nombre"><br><sub><b>Ya abierta en otro sitio</b> — verla, quedártela o bifurcarla en una copia con nombre</sub></td>
    <td width="50%"></td>
  </tr>
</table>

### Plugins (opcionales)

<table>
  <tr>
    <td width="50%"><img src="docs/img/preview.png" alt="Vista previa abierta con Alt+clic sobre un fichero en una pestaña remota, con acciones de fichero, y un visor de imágenes flotante"><br><sub><b>Vista previa de rutas</b> — <kbd>Alt</kbd>+clic en una ruta de cualquier panel, aunque esté en otro equipo</sub></td>
    <td width="50%"><img src="docs/img/translate.png" alt="Un globo de traducción sobre una selección en polaco, y una ventana de redacción que mejora un borrador"><br><sub><b>Traducción y redacción</b> — primero un modelo local; la nube solo si la permites para esa tarea</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/links.png" alt="Alt+clic sobre un enlace de documentación abre una vista previa en texto sin JavaScript; clic derecho sobre un enlace localhost ofrece vista previa, abrir en mi navegador principal, copiar la URL, enviar al móvil y abrir por túnel"><br><sub><b>Vista previa de enlaces</b> — vista previa en texto, tu navegador principal o un túnel para un <code>localhost</code> remoto</sub></td>
    <td width="50%"><img src="docs/img/viewer.png" alt="El visor con un fichero Markdown con formato a la izquierda y en crudo con números de línea a la derecha, con teclas para crudo, números de línea, ajuste, buscar, editar, vista previa en vivo y copiar"><br><sub><b>Visor con formato</b> — <kbd>r</kbd> cambia entre formateado y crudo, por tipo de fichero</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/img/voice.png" alt="La capa de voz con tres órdenes habladas en español, inglés y polaco y una confirmación por teclado para mover"><br><sub><b>Voz</b> — el reconocimiento corre en tu equipo; lo peligroso necesita una tecla</sub></td>
    <td width="50%"><img src="docs/img/plugins.png" alt="Ajustes de plugins con ocho módulos y su riesgo, y una matriz de enrutado de tareas frente a proveedores"><br><sub><b>Plugins y enrutado</b> — cada módulo apagado hasta que lo enciendes; un techo de datos por tarea</sub></td>
  </tr>
</table>

### Móvil

<table>
  <tr>
    <td width="33%"><img src="docs/img/phone-inbox.png" width="260" alt="Bandeja del móvil con lo que te necesita primero y una barra de teclas extra"><br><sub><b>Bandeja</b> — lo más urgente primero, de cualquier equipo</sub></td>
    <td width="33%"><img src="docs/img/phone-session.png" width="260" alt="Móvil conectado a una sesión que pide permiso, con botones de respuesta rápida"><br><sub><b>Sesión</b> — respuestas rápidas, que solo se envían si la pantalla sigue igual</sub></td>
    <td width="33%"><img src="docs/img/phone-hosts.png" width="260" alt="Lista de equipos en el móvil con desk despertando, laptop en línea, server reconectando y tablet apagado"><br><sub><b>Equipos</b> — despertar un equipo dormido desde el móvil</sub></td>
  </tr>
</table>

## Requisitos

- Linux en cada equipo que aloje sesiones o corra el cliente (Windows por WSL y un cliente en contenedor llegan después). `scripts/check-darwin` lo compila para los dos Mac desde cualquier sistema; no se usa en un Mac.
- **tmux 3.8a** en cada equipo: Daneel soporta y prueba una sola versión de tmux a la vez ([por qué, y cómo se cambia](docs/tmux-versions.md#upgrading-tmux), en inglés). `daneel doctor` nombra el equipo cuyo servidor tmux corre otra.
- **OpenSSH**: el cliente en todos, `sshd` en los equipos que alojan sesiones, autenticación por clave, claves de equipo declaradas en vez de aceptadas la primera vez.
- Una red privada en la que los equipos lleguen al `sshd` de los demás: Tailscale, Headscale, WireGuard, cualquier VPN o una red local. Daneel no la proporciona.
- Opcional, para el estado de los agentes: un hook tuyo que ponga las opciones del panel; Daneel todavía no trae ninguno, y prevé hooks para Claude Code y OpenCode en `integrations/`, y leer OSC 7501 cuando tmux lo exponga (su versión en desarrollo, prevista para 3.9). Mover y continuar sesiones funciona solo con Claude Code, y necesita el proyecto en la misma ruta y el mismo commit en los dos equipos más una sincronización con leases de los ficheros de sesión.
- Opcional, para los plugins: bubblewrap y servidores de modelos locales (whisper.cpp, llama.cpp o parecidos).

## La interfaz

<p align="center">
  <img src="docs/img/legend.png" width="880" alt="Leyenda: estados de los agentes y sus símbolos, estados de los equipos, anatomía de una píldora, paleta de colores, teclas con prefijo, teclas del panel, acciones del ratón y teclas del móvil">
</p>

La forma lleva el estado y el color solo lo refuerza. El mismo vocabulario aparece en píldoras, fichas de equipo, el panel, la bandeja, el móvil y los plugins:

- **pregunta** — bloqueado por un permiso, una pregunta o una autenticación; la autenticación va por delante de las otras.
- **error** — el agente se paró por un fallo.
- **terminado, sin ver** — acabó y nadie lo ha mirado (etiqueta en negrita). Pasa a **visto** cuando a un cliente se le muestra su ventana (en este equipo, el panel activo de la ventana; los agentes de otro equipo pasan a visto al abrirlos como vista), o con <kbd>x</kbd> en el panel, Mark seen en el menú de la pestaña o `daneel seen @WINDOW` (el panel, su menú de fila, el menú de pestaña de una vista y Mark all done seen del menú de contadores lo hacen también con los agentes de otro equipo, por tu propio ssh); «visto» se guarda una sola vez por servidor tmux, así todos los clientes coinciden.
- **trabajando** — un turno en marcha. Símbolo fijo, sin animación por defecto.
- **ejecuta** — ningún agente, pero en el panel activo de la pestaña corre un programa que no es un shell (una compilación, un editor): un ▸ tenue. Un script que ejecuta un shell (`sh ./build.sh`) se lee como ese shell, porque tmux lo nombra así; Close… pregunta por él mientras ejecuta un programa (no mientras espera en el propio shell, en `read` o `wait`). ⧗ y «trabajando» son solo de un agente.
- **inactivo** — nada que decir; un agente terminado y visto cuenta como inactivo.

### Uso

Un clic en una píldora la elige. Al arrastrar una píldora se ve dónde quedará; soltada sobre otra píldora pregunta qué hacer (intercambiar, insertar detrás, dividir dentro, enlazar en una sesión), y soltada en el borde o el centro de un panel se une a esa ventana como división o intercambia su sitio con ella; Escape cancela. Un doble clic renombra una píldora en una línea sobre la barra, y un clic en un contador abre el panel solo con esos paneles. Si el terminal tiene menos de 24 columnas, Rename… del menú de la pestaña (<kbd>prefijo</kbd> <kbd>u</kbd> <kbd>r</kbd>) usa la línea de entrada propia de tmux; ahí un doble clic aún no hace nada. Close… y Restart… en el menú de una píldora y Close pane en el menú de un panel (en gris en el panel propio de una vista: lo cierra Close view del menú de la pestaña) preguntan antes si se perdería algo: un programa que no es un shell, un agente en cualquier estado, varios paneles. Un shell solo y en reposo, una vista o un panel muerto se van sin preguntar; si entró un panel en la pestaña mientras se preguntaba, no se hace nada, y lo dice. Un clic derecho en otro sitio de la barra abre su propio menú (el panel, la paleta de órdenes, nueva sesión, teclas y ayuda, ajustes); en un equipo que aún no vigila ningún otro tiene Add a host… (<kbd>+</kbd>), y el panel lo dice. Settings › Hosts también añade uno con <kbd>+</kbd>. Activar el módulo no asigna ninguna tecla ni clic en tmux: los clics de arriba, los menús del clic derecho y las teclas con <kbd>prefijo</kbd> de abajo son líneas de la barra que genera el flake (`programs.daneel.tmux.bar`, ver [Configuración](docs/configuration.md)), para que tu configuración de tmux las monte. Cada una de las cinco teclas con <kbd>prefijo</kbd> es una opción (`keys.prefix.panel`, `next`, `back`, `tab_menu`, `palette`: una tecla o `none`); la tabla da las de por defecto. Un cambio en `daneel settings keys` se asigna al momento, y lo que había en una tecla antes de que Daneel la tomara vuelve con el deshacer de la barra. Las teclas del panel sí son de Daneel: parten de un preajuste (`default`, o `vim`), y puedes cambiarlas, exportarlas (`daneel config export --section keys`), importarlas (`daneel config import`) y comprobarlas (`daneel keys check`).

| | |
|---|---|
| <kbd>prefijo</kbd> <kbd>g</kbd> | panel (por defecto; `keys.prefix.panel`) |
| <kbd>prefijo</kbd> <kbd>a</kbd> | siguiente agente que te necesita, en cualquier equipo (por defecto; `keys.prefix.next`) |
| <kbd>prefijo</kbd> <kbd>b</kbd> | volver al sitio anterior (por defecto; `keys.prefix.back`) |
| <kbd>prefijo</kbd> <kbd>u</kbd> | acciones de esta pestaña, el menú del clic derecho (por defecto; `keys.prefix.tab_menu`) |
| <kbd>prefijo</kbd> <kbd>v</kbd> | paleta de órdenes (por defecto; `keys.prefix.palette`) |
| <kbd>?</kbd> en el panel (<kbd>prefijo</kbd> <kbd>g</kbd> <kbd>?</kbd> por defecto) | todas las teclas de Daneel, las de prefijo tal como están asignadas ahora (<kbd>prefijo</kbd> <kbd>y</kbd> sigue siendo de tmux-yank) |
| Clic derecho en una píldora | menú de la pestaña: abrir aquí, renombrar, marcar visto, posponer, copiar el id de destino, exportar, intercambiar a izquierda o derecha, pestaña nueva detrás, sesión nueva, Restart…, Close… (en una pestaña de vista: Host ▸, y Close view, <kbd>X</kbd>); en una pestaña de vista, solo ver o escribir en ella; ojear, lo que muestra otra pestaña en una ventana emergente; mover a, bifurcar aquí e intercambiar con salen en gris: aún no construidos |
| Clic en los recuentos | abrir el panel |
| <kbd>Alt</kbd>+clic en una ruta o un enlace | vista previa de la ruta o del enlace (plugin, previsto) |
| En el panel: <kbd>Enter</kbd> | abrir: un panel de este equipo, o uno de otro equipo en una pestaña (de momento probado solo en el laboratorio) |
| En el panel: <kbd>n</kbd> / <kbd>r</kbd> / <kbd>e</kbd> / <kbd>Y</kbd> | sesión nueva en… / renombrar / exportar… / copiar su id |
| En el panel: <kbd>x</kbd> / <kbd>z</kbd> / <kbd>N</kbd> | marcar visto / posponer / avisos perdidos |
| En el panel: <kbd>/</kbd> / <kbd>!</kbd> / <kbd>.</kbd> / <kbd>?</kbd> | filtrar / por estado / menú de la fila / todas las teclas; <kbd>v</kbd> solo ver: el panel de otra máquina en una pestaña cuyas teclas no llegan allí, <kbd>i</kbd> en ella escribe en él; <kbd>Espacio</kbd> ojear: el panel en una ventana emergente, en vivo y de solo lectura, <kbd>Esc</kbd> la cierra, <kbd>Intro</kbd> lo abre, <kbd>v</kbd> solo ver (lo que aún no está construido sale tenue: <kbd>m</kbd> mover, <kbd>c</kbd> continuar, <kbd>f</kbd> bifurcar, <kbd>w</kbd> despertar) |
| En el móvil: <kbd>F1</kbd> / <kbd>F2</kbd> / <kbd>F3</kbd> | siguiente que te necesita / panel / atrás (previsto) |

Con nuestro tmux ([parche 0002](nix/tmux-patches/README.md)), al dejar el puntero sobre una píldora o el nombre de un grupo que se ha cortado para caber, se ve entero, encima de las píldoras de al lado, y nada más se mueve; al llevarlo a otra parte de la barra o a un panel se oculta (un puntero que sale del terminal desde la barra lo deja visible hasta el siguiente movimiento). Cada movimiento sobre la barra le cuesta entonces a tmux volver a dibujarla, unos 5 ms con 30 pestañas; `bar.hover = false` no asocia ningún movimiento. Un tmux de serie no puede asociar un movimiento del ratón: ahí la barra no asocia ninguno y muestra los nombres cortados. Las vistas previas previstas se abren con <kbd>Alt</kbd>+clic o con <kbd>o</kbd> en copy-mode. La interfaz está en inglés.

## Flujos de trabajo

De estos flujos hoy solo funciona el sondeo del primero; lo demás está **planificado**. Los diagramas son SVG animados que se repiten cada 8 a 10,5 segundos; con el movimiento reducido activado en tu sistema muestran un solo fotograma fijo. Los equipos, proyectos, identificadores de sesión y cifras son inventados. El texto de los diagramas está en inglés.

### Cómo encaja todo

<p align="center"><img src="docs/diagrams/architecture.svg" width="880" alt="laptop corre tmux, daneel-agent y el cliente de Daneel; desk y server corren tmux y daneel-agent; una conexión SSH por equipo; cada 2 s los cambios de estado llegan a las píldoras de la barra de laptop"></p>

Cada equipo que aloja sesiones corre tmux y `daneel-agent`, una orden pequeña que informa de sus paneles y abre vistas. El equipo en el que estás corre además el servicio cliente de Daneel, que mantiene una conexión SSH caliente por equipo en línea y, en la primera versión, **sondea** cada uno cada 2 segundos, en paralelo y con un plazo propio por equipo, así un equipo congelado nunca retrasa a los demás. Un canal de empuje vendrá después, solo si las mediciones dicen que el sondeo no basta. Sin relés, sin nube, sin puertos nuevos a la escucha, y las conexiones de Daneel van con `ForwardAgent=no`.

### Unirse a una sesión de otro equipo

<p align="center"><img src="docs/diagrams/join-session.svg" width="880" alt="Desde laptop, una sesión de desk se abre como pestaña con la ficha de desk; la ventana de desk conserva su ancho mientras laptop ve un recorte; cerrar la vista deja la sesión en desk"></p>

Eliges una sesión de otro equipo y se abre como pestaña de tu tmux, con la ficha de ese equipo en la píldora. La pestaña es una vista de la sesión del otro equipo: puedes escribir en ella, la sesión sigue corriendo allí y la pantalla de ese equipo sigue mostrando la ventana que tenía. Las vistas se conectan con `ignore-size`, así que entran sin cambiar el tamaño de tus ventanas mientras el propio terminal del otro equipo esté conectado; si tu terminal es más pequeño ves un recorte. *Cerrar la vista* (<kbd>X</kbd> en el menú de la píldora) cierra solo la vista; la sesión se queda donde estaba.

### Escribir en un equipo, ejecutar en otro

<p align="center"><img src="docs/diagrams/develop-remote.svg" width="880" alt="Escribes en laptop mientras el agente y la compilación corren en desk y usan su CPU y su RAM; luego al revés"></p>

Una pestaña remota es una pestaña interactiva completa: escribes en el portátil, y el agente, la compilación y las pruebas corren en el sobremesa y usan su CPU y su memoria; por la red solo pasan teclas y cambios de pantalla. O al revés, para dejar libre la memoria del sobremesa.

### Mover una sesión a otro equipo

<p align="center"><img src="docs/diagrams/move-session.svg" width="880" alt="Tres comprobaciones pasan, desk ejecuta /exit, la sincronización libera el lease y laptop reanuda la sesión con el mismo identificador en una pestaña nueva"></p>

Para sesiones de Claude Code. Antes de mover nada, Daneel comprueba que el agente está inactivo, que la caja de entrada está vacía, que el proyecto no tiene trabajo sin commit ni sin push, y que el destino tiene el proyecto en la misma ruta y el mismo commit. Después la sesión sale en el origen, una sincronización con leases de los ficheros de sesión la sube y libera su lease, y el destino la reanuda con el mismo identificador (`claude -r <id>`) en una pestaña nueva, tras enseñar una tarjeta de traspaso. El trabajo sin commit, las ramas locales, los servidores MCP de un solo equipo y un turno en marcha no viajan. Si el lease no se libera a tiempo, el destino bifurca la sesión en una copia con un nombre visible en vez de escribir dos veces: no se pierde nada.

### Apagar un equipo y seguir en otro

<p align="center"><img src="docs/diagrams/shutdown-continue.svg" width="880" alt="desk se apaga y sube sus tres sesiones; se vuelven a abrir como pestañas en laptop mientras las sesiones propias de laptop siguen corriendo"></p>

Cuando un equipo se apaga, sus sesiones de Claude Code se cierran y la sincronización las sube y libera sus leases. Tus otros equipos lo muestran dormido o apagado, con la hora de su última foto, y ofrecen *continuar aquí* para cada sesión liberada; las que eliges se abren como pestañas nuevas con los mismos identificadores. Una sesión cuyo lease sigue retenido (estaba trabajando al apagarse) no se toma: despiertas el equipo o la bifurcas en una copia con nombre.

### La misma sesión en dos equipos

<p align="center"><img src="docs/diagrams/already-open.svg" width="880" alt="Una sesión abierta en desk se abre desde laptop: verla desde aquí, traerla aquí o abrir una copia renombrada con su propio identificador"></p>

Daneel nunca deja que dos equipos escriban la misma sesión. Cuando abres una que ya está abierta en otro sitio eliges: **verla desde aquí** (una pestaña remota, no se copia nada), **quedártela** (solo con su agente inactivo: primero se cierra allí y se reanuda aquí con el mismo identificador) o **bifurcarla** en una copia con el nombre que elijas, que recibe su propio identificador sin tocar la original.

### Seguir desde el móvil

<p align="center"><img src="docs/diagrams/phone.svg" width="880" alt="Planificado: un agente en desk pregunta algo, un aviso push autoalojado llega al móvil, la huella desbloquea la clave SSH y se pulsa la respuesta"></p>

Cuando un agente pregunta algo, llega un aviso push a través de un servicio de avisos alojado por ti ([ntfy](https://ntfy.sh) es el candidato), también con la app cerrada. La clave SSH vive en el hardware seguro del móvil y necesita tu huella. La sesión se abre en la vista estrecha, sin cambiar el tamaño de tus ventanas. **Ojo:** eso solo se cumple mientras haya un cliente de escritorio conectado a ese servidor tmux; sin ninguno conectado, el tamaño más pequeño del móvil encoge las ventanas, y el sobremesa las recupera cuando vuelve a conectarse.

### Equipos que duermen, se desconectan y vuelven

<p align="center"><img src="docs/diagrams/offline-wake.svg" width="880" alt="desk duerme: sus pestañas en laptop aparecen atenuadas; el cliente reintenta con esperas crecientes hasta que desk vuelve a estar en línea"></p>

Un equipo que se duerme o se cae de la red no desaparece: sus últimas pestañas conocidas siguen en tu barra y en el panel, atenuadas, con la antigüedad de la última foto. El cliente sigue intentándolo con reintentos escalonados: 0,5 s al principio, hasta un máximo de 120 s, que vuelven a empezar tras 60 s de conexión estable, y un reintento 2 s después de que despierte el equipo en el que estás. Con `tailscale.program`, un equipo que dejó de contestar y que tailscale da por desconectado sale como dormido o apagado desde una hora en vez de perdido, y si tenía agentes trabajando o preguntando, un aviso en la barra y una notificación de escritorio lo dicen enseguida ([configuration.md](docs/configuration.md)); sin él, Daneel no distingue un equipo que duerme de uno que falló. No despierta equipos.

## Plugins

Todo lo de esta sección es opcional, viene **apagado por defecto** y llega después del núcleo. La regla: el núcleo se queda todo lo que concede acceso, mueve datos entre equipos o escribe en un panel; los plugins solo **ven** lo que el núcleo les pasa dentro de un permiso, y **proponen**; el núcleo **hace**. Los plugins están pensados para correr en otro proceso (JSON-RPC por la entrada y salida estándar) dentro de un aislamiento: bubblewrap sin red, sin directorio personal y sin acceso a los sockets de tmux ni de SSH, más Landlock, más límites de memoria y CPU.

Toda tarea que pueda llamar a un modelo pasa por una sola tabla de enrutado: primero *este equipo*, luego *una GPU de tu propia red local*, y una *API en la nube* solo si subes el techo de datos de esa tarea, con aviso. El techo global empieza en `local`. Los secretos se tapan antes de cualquier llamada (lo mejor posible, por eso lo predeterminado es local), y un registro de salida apunta qué salió, adónde y cuántos bytes, nunca el texto.

| Plugin | Qué ve | El riesgo en palabras llanas | Adónde pueden ir sus datos |
|---|---|---|---|
| Globo de traducción | solo lo que seleccionas | un secreto que selecciones podría salir de este equipo si permites la nube para esta tarea | local · red local · nube si la permites |
| Vista previa de rutas y acciones de fichero | los ficheros en los que haces Alt+clic, en cualquiera de tus equipos | lee ficheros; las imágenes y los PDF se procesan aislados aquí; las claves y credenciales nunca se muestran; pegar se niega en sitios que ejecutan código más tarde (`.git/`, `.claude/`, ficheros de arranque del shell, `~/.ssh/`) | sin modelo |
| Vista previa de enlaces | los enlaces en los que haces Alt+clic o clic derecho | abrir una URL desconocida es visitar una web hostil: la vista previa es un navegador de texto sin JavaScript o una ventana WebKit aislada con un perfil desechable; nada se abre solo; un `localhost` remoto se abre por un túnel que se cierra con la vista previa; las URL con credenciales se tapan en los registros | sin modelo |
| Visor con formato | los ficheros que abres en él | los renderizadores leen ficheros que pueden ser hostiles, así que corren en el aislamiento de la vista previa (sin red, solo lectura, con límite de tamaño y de tiempo); el Markdown con formato nunca carga imágenes ni enlaces remotos por sí solo | sin modelo |
| Redactar y revisar | lo que escribes en la ventana de redacción | podrías pegar un secreto; antes de enviar busca secretos | local · red local; nube con aviso |
| Acciones de texto, enviar a una sesión, portapapeles entre equipos | tu selección y su destino | escribir órdenes en shells; se quitan las secuencias de escape y un shell con salto de línea pide confirmación | sin modelo |
| Espejo traducido de la salida de los agentes | todo lo que imprimen los agentes | código, rutas y secretos que imprimen las herramientas | **solo local** |
| Autocompletado | cada tecla que pulsas y tu historial | contraseñas tecleadas en mal sitio; se saltan las líneas que empiezan por espacio | **solo local** |
| Voz | la sala mientras mantienes la tecla de hablar | órdenes mal entendidas; lo peligroso (mover, cerrar, lo que se escriba en un shell remoto) necesita una tecla, porque una tele puede decir «sí» | **solo local** |
| Palabra de activación | el micrófono, siempre | un micrófono siempre abierto; el audio nunca se guarda | **solo local** |
| Supervisor | desde estados y tiempos hasta los transcripts | lo puede manipular texto que leen los agentes; sugiere, nunca escribe; sus notas avisan de que pueden estar equivocadas | nivel `full` **solo local** |

Tareas que solo usan un modelo local (o una GPU de tu red local): el espejo traducido de la salida de los agentes, el autocompletado, el reconocimiento de voz, la intención de la voz, la palabra de activación, el supervisor en sus niveles altos, los mensajes de commit a partir de diffs y «explicar este fichero».

## La CLI pensada para IA

<p align="center">
  <img src="docs/img/cli.png" width="880" alt="daneel ls --json, daneel doctor con un punto que necesita a una persona y el código de salida 3, daneel capabilities y una prueba en seco de mover rechazada con agent_busy">
</p>

La línea de órdenes es el producto; el panel, los menús, la voz y los plugins llaman al mismo registro de acciones por su identificador (`daneel act <id>`). Está pensada para que la usen igual personas y agentes de IA (hoy: `--json`, los códigos de salida y `doctor`; todavía no `act`, `capabilities` ni `--skill`):

- **Toda lectura tiene `--json`** y ningún efecto secundario, envuelta en `{"v":1,"ok":…}`.
- **`--dry-run`** (también con `--json`) muestra lo que pasaría antes de que pase, para `config set`, `unset` e `import`, `snooze`, `unsnooze`, `new`, `group send` y `select send`; las demás órdenes que cambian algo lo rechazan, y un ensayo para cada cambio está previsto.
- **Códigos de salida**: 0 bien, 1 error, 2 uso, **3 una persona tiene que actuar**, 4 parcial. Los códigos de error son estables y solo se añaden.
- **Nada que conceda acceso se automatiza**: aceptar una clave de equipo, editar `authorized_keys`, las reglas de acceso de la VPN, sudo o PAM, abrir puertos. `daneel doctor` imprime el arreglo para una persona y sale con 3.
- **`daneel capabilities --json`** dice qué funciones están encendidas o apagadas y por qué, por ejemplo `feature_disabled` con la orden que la enciende.
- **`daneel --skill`** imprime un fichero de skill incluido en el binario que enseña a un agente a usar la CLI. No hay servidor MCP: la CLI es el canal de control.

Límite honesto: un agente de IA en tu terminal corre con tu usuario Unix, así que la lista de cosas «solo para personas» es fricción y guía, no una frontera de seguridad.

## Cómo está construido

- **Rust, solo la biblioteca estándar** — ningún crate de terceros en el binario publicado, `unsafe` solo en un crate pequeño, y todo lo pesado o delicado para la seguridad (`ssh`, `curl`, `tmux`, `git`, bubblewrap, servidores de modelos) corre como programa externo, así SSH, TLS y la criptografía se quedan en programas que tu distribución parchea. El binario `daneel` ocupa unos 4,6 MB (sin símbolos, x86_64 Linux, `nix build .#full`, medido el 2026-12-25; cambia un poco con cada cambio).
- **tmux: primero upstream, sin hacer un fork** — lo que tiene que cambiar dentro de tmux se guarda como parches pequeños en [`nix/tmux-patches/`](nix/tmux-patches/README.md), bajo la licencia ISC de tmux, que se podrían proponer upstream; no se ha enviado ninguno de los nuestros (otro más es una corrección del propio tmux, que llevamos hasta su versión). Daneel también funciona con un tmux sin ellos. Los parches se escriben con un agente de IA, y uno solo se envía después de que lo hayan revisado dos modelos de IA (uno Claude, otro DeepSeek) y luego el dueño.
- **La verificación primero** — pruebas por capas, desde comprobaciones estáticas hasta tmux real en sockets privados, varios equipos falsos en una sola máquina, VM de NixOS y equipos reales; las pruebas nunca tocan un servidor tmux vivo.

Los detalles, las capas de pruebas y la estructura de crates: [docs/design.es.md](docs/design.es.md).

## Estado y hoja de ruta

**Qué funciona hoy**, en el laboratorio: servidores tmux 3.8a reales, varios equipos falsos en una sola máquina y una máquina virtual de NixOS.

- **`daneel ls`** lista los paneles de tmux de cada equipo con el estado de sus agentes, para personas, para programas (`--json`) o para `fzf`. **`daneel doctor`** comprueba la configuración y cada equipo y dice qué tiene que arreglar una persona.
- **El servicio** (`daneel client run`) pregunta a cada equipo por SSH cada 2 segundos; uno congelado no retrasa a los demás. Su clave se puede limitar en cada equipo a leer la lista de paneles.
- **La barra**: el servicio empuja una línea a tu tmux (cuántos agentes esperan, fallaron, terminaron o trabajan, y qué equipos no contestan). *Medido* en loopback por `gate_d2_latency` en `tests/service.rs`, una medición que se ejecuta a mano (la ejecución de las pruebas la ignora, así que no forma parte de la puerta), que los imprime: un cambio aparece en 0,9 s (mediana) y en 1,8 s (percentil 95 de 60 eventos); falla cuando el percentil 95 pasa de 2,5 s. Preguntar a un equipo con 21 paneles ocupa el 0,44 % de uno de sus núcleos, sin contar `sshd` (`gate_cost_of_a_poll` en `tests/agent.rs`, también a mano).
- **El panel** (`daneel panel`): los paneles de todos los equipos en el terminal, primero los que esperan a alguien, con un filtro, tus propias teclas y las últimas líneas del elegido (de otro equipo por tu propio ssh, una vez cada vez que lo eliges). <kbd>Enter</kbd> va a un panel del equipo en el que estás, o abre uno de otro equipo en una pestaña (por ahora solo en el laboratorio); <kbd>x</kbd> marca uno como visto y Rename… del menú de fila renombra su pestaña, en este equipo o en otro por tu propio ssh. Cuánto se parece a las imágenes: [docs/design-fidelity.md](docs/design-fidelity.md).
- **`daneel snooze`** saca una pregunta de la cola durante 15 minutos, o `snooze.minutes` (<kbd>z</kbd> en el panel): se sigue viendo, con ◷ y la hora a la que vuelve, pero la barra no la cuenta y <kbd>prefijo</kbd> <kbd>a</kbd> se la salta; termina en cuanto ese panel deja de preguntar, o pregunta algo de otro tipo. `daneel ls` la sigue mostrando; los recuentos de `ls --json` la dejan fuera y la dan aparte (`snoozed`) cuando responde el servicio en marcha, y la cuentan como pregunta cuando `ls` tiene que preguntar él mismo a los equipos. Vive en el servicio cliente del equipo en el que estás, así que vale para los agentes de todos los equipos. Se guarda solo en memoria: al reiniciar el servicio (un despliegue lo hace) se olvidan todos; conservarlos tras un reinicio no está construido.
- **`daneel export`** guarda el historial de un panel, de este equipo o de otro por tu propio login de ssh, en un fichero tuyo (`daneel` en tu carpeta de descargas, 0700, nunca encima de otro), como texto o con sus colores, sin lo que parece un secreto: de buena fe, así que léelo antes de mandarlo fuera de casa; el texto de otro equipo se redacta aquí, al entrar en el fichero. El diálogo de las imágenes viene después.
- **Menús, la paleta y los ajustes**: un clic derecho en una pestaña, un panel (si su programa no toma el ratón), los recuentos, una ficha de equipo o el resto de la barra abre su menú; <kbd>prefijo</kbd> <kbd>v</kbd> encuentra una acción, o una pestaña por su nombre, su sesión o su carpeta; `daneel settings` cambia la configuración en una ventana emergente. Las pestañas y las sesiones vienen del servicio: con él parado la paleta solo lista sus acciones, y lo dice. Un menú o una pregunta cuyo panel o pestaña termina mientras está abierto sigue dibujado hasta <kbd>Esc</kbd>; lo que ofrece ya no actúa sobre nada. <kbd>prefijo</kbd> <kbd>a</kbd> va al siguiente agente que te necesita, en cualquier equipo, y <kbd>prefijo</kbd> <kbd>b</kbd> vuelve.
- **`daneel new --on HOST FOLDER PROGRAM`** arranca Claude Code, OpenCode, Codex o un shell en una carpeta de ese equipo. Un panel que empieza a preguntar o falla es un aviso en la línea de equipos y una notificación de escritorio (`notify.*`). **`daneel fix HOST`** dice qué hacer con un equipo que rechaza a Daneel: su clave de equipo, su login, su agente.
- **La configuración**, en TOML o JSON, cambiada a mano, con `daneel config` o con el módulo de Home Manager. Cómo prepararlo: [docs/configuration.md](docs/configuration.md) (en inglés).

**Qué no funciona todavía**: acaba de llegar a su primer escritorio real, y nadie lo ha usado un día entero. Continuar aquí (una sesión que terminó en otro equipo, retomada aquí) es nuevo y solo se ha probado en el laboratorio; nada mueve una sesión en marcha entre equipos, y no hay vistas previas de ficheros, plugins ni móvil. La bandeja, por la que un servidor que tú gestionas pasa textos a los agentes de tus equipos para que tú los pegues, está construida en parte y apagada por defecto (`inbox.url`): el servicio le informa, trae y guarda sus órdenes, y el panel las lista; todavía ninguna tecla pega una ([docs/inbox.md](docs/inbox.md)). Abrir un panel de otro equipo en una pestaña, y `daneel new`, de momento solo se han probado en el laboratorio. El estado de los agentes necesita por ahora tus propios hooks ([qué opciones del panel escriben](docs/configuration.md#on-each-host)).

Las fases:

- **R1a — ver, solo lectura**: construida, como se dice arriba; falta ponerla en escritorios reales.
- **R1b — unirse**: en marcha. Abrir un panel de otro equipo en una pestaña, y cerrarla, está hecho y pasa sus pruebas, y también su píldora: la ficha de ese equipo y el estado del agente de la vista, mientras el panel de la vista es el activo de la pestaña. Las vistas no entran en ningún guardado, y una restauración del tmux de este equipo devuelve las pestañas de vista a su sitio (con tmux-resurrect). Una vista cuyo panel ya no está, o cuyo tmux de allí se ha reiniciado, vuelve a encontrar su panel por la sesión de su agente o por el nombre de su ventana, o dice que no puede; una cuyo equipo dejó de responder lo vuelve a intentar sola cuando el servicio ve que ese equipo ha vuelto (nunca tras un login rechazado).
- **Después**: el panel completo, mover una sesión en marcha, el resto de los equipos que respetan el sueño (dormido o apagado, con `tailscale.program`, está construido), el móvil, los plugins, Windows y un cliente en contenedor, y un cliente independiente en un dispositivo dedicado.

Cada fase con lo que significa «hecha»: [docs/roadmap.es.md](docs/roadmap.es.md).

## Seguridad y privacidad

- **Sin reenvío del agente SSH.** Las conexiones de Daneel van con `ForwardAgent=no`: una sesión abierta desde otro equipo nunca recibe tus claves locales.
- **Una clave propia para el servicio de fondo, cuando se la das.** Por defecto el servicio que sondea tus equipos entra con tus propias claves de ssh, y puede hacer allí todo lo que puedes hacer tú. Dale una clave propia (`ssh.identity`) y limita esa clave en cada equipo a órdenes de solo lectura ([cómo](docs/install.es.md#la-clave-propia-del-servicio)); las vistas y los cambios usan tu propia conexión, desde tu propio panel.
- **Nada nuevo escucha en la red.** Entre tus equipos, todo el tráfico pasa por el `sshd` que ya usas; el único otro tráfico es la bandeja de abajo, si la enciendes. Sin relés, sin nube, sin cuenta, sin telemetría.
- **Lo que puede salir de tus equipos, y solo si lo enciendes**: con `inbox.url`, el servicio le dice a un servidor de bandeja que tú gestionas, con curl, el nombre de este equipo y qué sesiones de agentes corren en él y en qué estado (un id aleatorio por sesión, el agente, su estado, desde cuándo y, en una pregunta, su tipo; el nombre de la ventana solo con `inbox.report_window`; nunca una ruta, un título, la pantalla ni el texto de una pregunta); trae las órdenes que esperan allí y sus materiales, y envía sus reclamaciones y avisos sobre ellas (el id de una orden con su estado, o el motivo por el que se rechazó) ([docs/inbox.md](docs/inbox.md)). Planificado, sin construir: las llamadas de los plugins a los proveedores que configures (la nube solo por tarea, registrada sin el contenido); los avisos push, que enviarían el nombre del equipo, el de la sesión y un mensaje corto al servidor ntfy que configures; y los preajustes de teclas que bajes desde una URL que tú das (`daneel keys` hoy solo tiene `check`).
- **Lo que no es de fiar se queda en datos.** Los nombres de ventana, títulos, opciones de panel y mensajes de estado de los agentes pueden llevar cualquier texto que un programa ponga ahí; cada campo se valida y nunca se usa para construir órdenes de tmux.
- **Plugins aislados por diseño.** Sin aislamiento, un plugin con tu usuario podría abrir el socket de tmux y escribir en todos tus equipos; la fase de plugins solo se da por hecha cuando un plugin aislado no llega al socket de tmux, a `~/.ssh` ni a la red.
- Lo que no protege: un cliente desbloqueado con una sesión abierta equivale a un shell en ese equipo. Las vistas de solo lectura (`attach -r`) protegen de teclas sueltas, no de una persona con el mismo usuario Unix.

## Conceptos y tecnologías

Cada pieza que usa Daneel — redes privadas, multiplexación de SSH, vistas y tamaños de ventana de tmux, `wait-for`, OSC 7501, resurrect, leases, móviles — explicada para alguien que sabe lo básico de SSH: [docs/concepts.es.md](docs/concepts.es.md).

## Preguntas frecuentes

**¿Sustituye a tmux?**

No. tmux ejecuta tus sesiones exactamente igual que ahora; Daneel añade un segmento de la barra, un panel, un servicio que vigila tus otros equipos por SSH y una orden pequeña en cada equipo.

**¿Tengo que recrear mis sesiones o cambiar cómo las arranco?**

No. Funciona con las sesiones que ya tienes, incluidas las que restauran resurrect y continuum.

**¿Qué pasa si abro la misma sesión de Claude Code en dos equipos?**

Eliges en vez de tener dos escritores: verla donde corre, quedártela (primero se cierra en el otro equipo y se reanuda aquí con el mismo identificador) o bifurcarla en una copia con el nombre que elijas.

**¿Necesita Tailscale?**

No. Necesita equipos que lleguen al `sshd` de los demás por una red de confianza. No abras `sshd` a internet para esto.

**¿Puede el móvil encoger las ventanas de mi sobremesa?**

No mientras el propio terminal del sobremesa esté conectado a ese servidor tmux: el móvil entra sin cambiar el tamaño de tus ventanas y ve un recorte. Si no hay ningún cliente de escritorio conectado, gana el tamaño del móvil y las ventanas se encogen; el sobremesa las recupera cuando vuelve a conectarse.

**¿Necesito los plugins o alguna IA?**

No. El núcleo no tiene modelo ni llama a ningún servicio de IA; cada plugin viene apagado.

**¿Qué muestra para OpenCode y Codex?**

Ninguno por sí mismo todavía, igual que con Claude Code: tiene que ponerlo un hook tuyo ([qué opciones del panel](docs/configuration.md#on-each-host)). Un panel de OpenCode se lista como agente, sin estado hasta que un hook así se lo ponga; Codex mostrará su estado, según lo previsto, cuando tmux exponga OSC 7501 (previsto para 3.9) y Daneel lo lea. Las sesiones de OpenCode no se pueden mover a otro equipo; el panel lo dice.

## Compilar desde el código

Con [Nix](https://nixos.org), en un clon, en Linux (los paquetes y las comprobaciones del flake son solo para Linux x86_64 y aarch64; en un Mac con Apple Silicon solo da la shell de `nix develop`):

```sh
nix run . -- help           # la orden daneel
nix build .#full            # el binario con todo
nix build .#thin            # el cliente: hoy casi igual que full, porque las partes del equipo anfitrión siguen casi vacías
nix develop                 # Rust, tmux, OpenSSH y las herramientas de prueba, en versiones fijadas
nix flake check             # las pruebas: tmux real en sockets privados, varios equipos en una máquina
nix build .#vm-test         # la prueba en una máquina virtual de NixOS (necesita KVM)
```

El repositorio solo guarda código: ningún nombre de equipo, dirección, clave ni ajuste de un equipo concreto, en ningún commit. Estructura de crates y reglas para contribuir: [docs/design.es.md#estructura-del-repositorio](docs/design.es.md#estructura-del-repositorio).

## Comparado con

Herdr, Rex, Atuin Threads, agent-deck, muxflow, claude-squad, tmux-ide, ccmux, Agent of Empires y la vista de agentes de Claude Code, cada uno con su alcance y en qué se diferencia: [docs/comparison.es.md](docs/comparison.es.md).

## Créditos y licencia

- **[tmux](https://github.com/tmux/tmux)** — el motor: sesiones, sesiones agrupadas, hooks, formatos, popups.
- **[tmux-resurrect](https://github.com/tmux-plugins/tmux-resurrect)** y **[tmux-continuum](https://github.com/tmux-plugins/tmux-continuum)** — conservar las sesiones entre reinicios.
- **[Herdr](https://github.com/herdrdev/herdr)** (Apache-2.0) — ideas: el catálogo de equipos con estados en línea, reconectando y atención; el último árbol conocido atenuado mientras un equipo está desconectado; la vista estrecha a 64 columnas o menos; los reintentos escalonados; el estado visto / sin ver (aquí por servidor); el aviso con retraso y nueva comprobación; la compatibilidad del protocolo por capacidades; volver a una foto nueva cuando se perdieron eventos. No se copia código.
- **[OpenSSH](https://www.openssh.com)** — el único transporte.
- **[Claude Code](https://github.com/anthropics/claude-code)**, **[OpenCode](https://opencode.ai)** y **[Codex](https://github.com/openai/codex)** — los agentes cuyo estado se muestra.
- **[whisper.cpp](https://github.com/ggml-org/whisper.cpp)**, **[llama.cpp](https://github.com/ggml-org/llama.cpp)**, **[bubblewrap](https://github.com/containers/bubblewrap)** y **[ntfy](https://ntfy.sh)** — programas externos a los que llaman las partes opcionales.

Licencia: **GPL-3.0**, texto completo en [`LICENSE`](LICENSE). Copyright (C) 2026 akunito. Daneel no está afiliado al proyecto tmux, a Herdr, a Anthropic, a los autores de OpenCode ni a Tailscale; sus nombres son marcas de sus dueños. R. Daneel Olivaw es un personaje creado por Isaac Asimov; este proyecto no está afiliado a sus herederos.
