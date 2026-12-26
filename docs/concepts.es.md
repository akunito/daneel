# Conceptos y tecnologías

> This Spanish page is behind the English one and may still describe things that are not built (waking a machine, among others). The English page is the reference.

<p><a href="../README.es.md">← README</a> · <a href="design.es.md">Diseño</a> · <a href="concepts.es.md">Conceptos</a> · <a href="roadmap.es.md">Hoja de ruta</a> · <a href="comparison.es.md">Comparado con</a> · <a href="concepts.md">English</a></p>


Esta sección explica las piezas que Daneel usa o piensa usar, para alguien que sabe lo básico de SSH y poco más. Se apilan en cinco capas: una **red privada** permite que tus equipos se vean; **SSH** va por encima y lleva cada byte; **tmux** en cada equipo guarda las sesiones; los **agentes de código** corren en paneles de tmux e informan de su estado; los **clientes** (un terminal de escritorio, Windows, un contenedor, un móvil) lo enseñan todo.

```
clients    any terminal · Windows Terminal (later) · container (later) · phone SSH app
             │  Daneel counts, host chips and pills in your own tmux bar
agents     Claude Code · OpenCode · Codex  ── hooks (or OSC 7501) put the state on their tmux pane
tmux       one server per machine → sessions → windows → panes; "views" = grouped sessions
SSH        OpenSSH with keys; one master connection per machine and role, many channels inside it
network    a tailnet (Tailscale or Headscale), or any VPN, or a LAN
```

## Las piezas propias de Daneel

Qué está construido hoy: [Estado y hoja de ruta](../README.es.md#estado-y-hoja-de-ruta).

- **`daneel-agent`** — una orden pequeña en cada equipo que aloja sesiones, que se ejecuta por SSH. Sus verbos son los que anuncia su línea `hello` (`CAPABILITIES` en `agent/daneel-agent`): `hello`, `snapshot`, `snapshot2` (los mismos paneles, cada uno con si está muerto y si su orden de arranque nombra un agente, como una marca), `snapshot3` (y si el shell que está delante es el del propio panel, lo que distingue el shell de un script envoltorio de un agente terminado), `snapshot4` (y el grupo de la pestaña del panel, para los grupos de otro equipo), `usage` (el uso de cada sesión de Claude de ese equipo, sumas ponderadas de las últimas 3 y 24 horas del archivo de estado de su propio servicio de Daneel: solo números e ids de conversación, así que la clave del sondeo también puede pedirlo), `view`, `history`, `new`, `new-check`, `dirs`, `close`, `seen`, `rename`, `unseen`, `retitle`, `unrename`, `look`, `peek` y `paste`, además de `forced`, que ejecuta una clave restringida, y `save-filter`, para tmux-resurrect; los pasos de mover llegan después. No guarda estado y nunca arranca un servidor tmux que no esté corriendo (ver [Persistencia](#persistencia)). Se puede instalar, o enviar como guion de shell POSIX por la conexión SSH para que el equipo no necesite nada instalado.
- **El servicio cliente de Daneel** (`daneel client run`; el módulo de Home Manager lo arranca como el servicio de usuario de systemd `daneel`) — en cada equipo desde el que miras: sondea cada equipo configurado, guarda la última foto en memoria, se la sirve al panel, a la paleta y a `daneel status` por un socket local (`daneel ls` toma la respuesta del servicio en marcha cuando la de cada equipo está al día, y si no pregunta a los equipos por sí mismo), y escribe recuentos, fichas y píldoras en tu barra de tmux solo cuando algo cambia. Es un servicio y no parte del panel porque la barra tiene que actualizarse con el panel cerrado.
- **`daneel panel`** — la propia interfaz de terminal de Daneel (solo biblioteca estándar), en un popup de tmux.
- **El protocolo** — líneas de texto por el canal SSH: un saludo que anuncia el equipo y sus capacidades, fotos completas, `DOWN` cuando el servidor tmux no corre, `ERR`. Fotos completas, sin diferencias: *medido* unos 160 bytes por panel. Las cadenas de formato de tmux que producen una foto se definen una sola vez y las comparten el agente de shell y el parser de Rust.
- **Un núcleo puro detrás de puertos** — el núcleo nunca lee el reloj, la red ni tmux directamente; recibe eventos y devuelve órdenes. Eso hace posibles el motor tmux falso y las reproducciones deterministas de [Desarrollo guiado por la verificación](design.es.md#desarrollo-guiado-por-la-verificación).

## Red privada

- **Tailscale** — una VPN en malla sobre WireGuard: cada dispositivo recibe una dirección privada en tu «tailnet» y habla directamente con los demás, cifrado de extremo a extremo. En Daneel: la red recomendada; con `tailscale.program`, Daneel lee además qué equipos dice que están en línea (abajo).
- **Headscale** — una implementación libre y autoalojada del servidor de coordinación de Tailscale; las apps normales de Tailscale se conectan a él. Funciona igual, para quien no quiere ninguna cuenta de terceros.
- **Atravesar NAT y relés DERP** — Tailscale abre conexiones directas entre dispositivos detrás de routers de casa o redes móviles; cuando no puede, manda los paquetes ya cifrados por un relé que solo ve texto cifrado. No hay nada que configurar; una pestaña remota por un relé solo se nota más lenta.
- **ACL de la tailnet** — el fichero de política dice qué dispositivo puede llegar a qué equipo y puerto. Uso previsto: un cliente solo llega al puerto de `sshd` de los equipos que alojan sesiones.
- **En línea / visto por última vez** — `tailscale status --json` lista cada nodo con un indicador `Online` (*medido* en unos 10 ms). Es una pista, no una prueba de vida: tras una suspensión brusca puede seguir en verdadero durante minutos (leído en el código de Headscale). Daneel lo lee solo con `tailscale.program` puesto, y solo después de que falle un sondeo por SSH de un equipo: cuando tailscale dice que ese nodo está desconectado, el equipo sale como dormido o apagado desde una hora, no como perdido ([configuration.md](configuration.md), `tailscale.program`; `crates/daneel-client/src/asleep.rs`). Sigue intentándolo por SSH, y un intento a un equipo apagado espera su plazo entero.
- **Nodos etiquetados y efímeros, red en espacio de usuario** — el cliente en contenedor previsto entra como nodo etiquetado y efímero (se borra un tiempo después de desconectarse) y conecta con `ssh -o ProxyCommand='tailscale nc %h %p'`, sin interfaz de red del kernel.
- **Tailscale SSH** — no se usa. OpenSSH con claves declaradas mantiene un solo camino de entrada que funciona en cualquier red, y la frontera sigue siendo una clave que añadiste a propósito.
- **Otras redes** — WireGuard a secas, otra VPN o la red de casa funcionan. Sin indicador de en línea, Daneel se apoya en plazos cortos y en sus reintentos escalonados.

| Opción | Qué es | Para Daneel |
|---|---|---|
| Tailscale | malla WireGuard con coordinación alojada | recomendada; su pista de en línea se lee con `tailscale.program` |
| Headscale | las mismas apps, coordinación autoalojada | igual que Tailscale, sin cuenta de terceros |
| WireGuard, otra VPN | túneles que configuras tú | funciona |
| Red de casa | equipos en una misma red | funciona solo en casa |
| `sshd` abierto a internet | cualquier escáner llega a tu `sshd` | no hace falta, no se recomienda |
| Relé o servicio de control remoto | la nube de un proveedor lleva tu sesión | se evita: el tráfico de tu terminal saldría de tu red |

## SSH

- **Claves y equipos conocidos** — las claves de equipo se declaran en la configuración (por ejemplo `programs.ssh.knownHosts` de NixOS), nunca se aceptan la primera vez: un servicio de fondo no puede contestar «¿seguro que quieres conectar?», y *medido*, `BatchMode=yes` hacia un equipo no declarado simplemente falla.
- **ControlMaster (multiplexación)** — una conexión SSH (la maestra) lleva muchos canales; un `ssh` nuevo al mismo equipo la reutiliza y se salta el saludo. Daneel usa una para los sondeos del servicio (`ControlMaster=auto`, `ControlPersist=60`, un socket con un nombre corto con hash, porque la ruta tiene que quedarse por debajo de 108 bytes); cada pestaña de otro equipo es una conexión SSH propia (`-S none`, `ControlMaster=no`: `crates/daneel-transport/src/ssh.rs`), así que una pestaña que termina no se lleva ninguna otra.
- **Una ruta de control por rol** — la ruta de control de OpenSSH (`%C`) no incluye la clave usada, así que una ruta compartida podría meter una llamada de una clave dentro de la maestra de otra. Los nombres de socket de Daneel incluyen el equipo, el rol (los sondeos del servicio, y las comprobaciones sueltas, que siempre abren una conexión nueva) y la clave (`ssh.identity`), y las vistas no usan ninguna maestra.
- **Keepalives** — `ServerAliveInterval` / `ServerAliveCountMax` hacen que el cliente compruebe la conexión y se rinda tras unas pocas respuestas perdidas, así un equipo que se suspendió se nota en segundos y su último estado se enseña atenuado.
- **Reenvío del agente** — siempre apagado. *Medido*: tmux copia `SSH_AUTH_SOCK` en una sesión cuando un cliente se conecta, así que los paneles abiertos en una vista heredarían el agente reenviado del visitante, y en equipos donde `sudo` confía en el agente SSH eso es sudo sin contraseña.
- **Tu configuración de ssh, con las opciones que importan puestas en la línea de órdenes** — el `ssh` de Daneel lee tu propia configuración de ssh salvo que `ssh.config` nombre otro fichero (`ssh -F`), y pone en su línea de órdenes las opciones que cambiarían lo que hace (`BatchMode`, `StrictHostKeyChecking`, sin reenvíos, sin `RemoteCommand` ni `LocalCommand`, sus keepalives y plazos: `crates/daneel-transport/src/ssh.rs`), así que casi nada de lo que pones para el uso a mano puede cambiarlo.
- **Ajustes de `sshd` que importan** — `ClientAliveInterval` / `ClientAliveCountMax` permiten al servidor soltar clientes que desaparecieron; sin ellos un móvil que perdió la cobertura puede quedarse mucho tiempo como «fantasma» y retener el tamaño de una ventana. Valores demasiado cortos cortan órdenes largas legítimas en una wifi inestable, así que elígelos por equipo.
- **mosh** — opcional, solo para móviles en malas redes; necesita puertos UDP, no reenvía un agente, y tmux ya te da historial y reconexión.

## tmux

tmux es el motor y lo sigue siendo. Estas son las partes en las que se apoya Daneel.

- **Servidor, sesión, ventana, panel, cliente** — un **servidor** tmux por usuario y socket lo guarda todo; una **sesión** es un conjunto con nombre de **ventanas** (las pestañas de tu barra); una ventana se divide en **paneles**; un **cliente** es un terminal conectado a una sesión. Cada pestaña remota que abres es un cliente más en el servidor del otro equipo.
- **El socket** — el agente siempre nombra el socket con una ruta absoluta, porque un inicio de sesión SSH no interactivo puede no llevar las variables que apuntan tmux a tu socket de siempre, y tmux hablaría en silencio con otro servidor vacío (*medido*).
- **Sesiones propias como «vistas»** — cada pestaña remota es una sesión propia de vida corta en el otro equipo (`_dnl_` y un número), a la que el agente enlaza la única ventana que elegiste (`link-window`), con la barra de estado apagada y sin tecla de prefijo; el hook `client-detached` de la propia sesión la termina cuando se va su cliente (`view` en `agent/daneel-agent`).
- **Tamaño de ventana y vistas** — con `window-size latest`, un cliente conectado con `-f ignore-size` queda fuera del cálculo del tamaño, pero solo mientras haya otro cliente **sin** `ignore-size` conectado (leído en `resize.c` de tmux y medido). Así una vista es un cliente que no cambia el tamaño de las ventanas del sobremesa mientras el propio terminal del sobremesa esté conectado (y puede escribir); si no hay nadie más conectado, gana el tamaño de la vista, y el sobremesa recupera su tamaño al volver a conectarse. «Tomar el control» es `refresh-client -f '!ignore-size'` (*medido*). Un Ojear es un cliente así también: en una máquina sin ningún terminal conectado, la ventana ojeada toma el tamaño del Ojear mientras está abierto y lo conserva después, hasta que un terminal se conecta allí; una vista del mismo panel abierta mientras el Ojear lo está se dibuja a ese tamaño (visto en una comprobación de la publicación, no fijado en un test).
- **Solo lectura no es una frontera** — `attach -r` evita teclas sueltas, pero el mismo usuario Unix puede quitar la marca (*medido*). Solo `server-access` separa usuarios Unix.
- **Un cliente de solo lectura y `send-keys`** — mientras hay abierta una pestaña de solo ver o un vistazo de un panel, el cliente de Daneel está conectado en solo lectura en esa máquina, y tmux rechaza allí `send-keys` sin `-c` ("client is read-only") siempre que toma ese cliente como el de la orden: el que tuvo actividad más reciente, que suele ser el nuestro, porque estás en tu propio escritorio (*medido* en 3.8a; tests/view.rs lo fija). Un vistazo a un panel de esta máquina hace lo mismo aquí, mientras está abierto. Un script de esa máquina que maneja un panel manda teclas con `send-keys -c <un cliente suyo>`, o texto con `set-buffer` y luego `paste-buffer -d -t <panel>`, que funciona sea cual sea el cliente conectado (un salto de línea en él es Intro; ambos *medidos* una vez, no fijados por una prueba). No dejes abierta una pestaña de solo ver ni un vistazo en un servidor cuyos paneles maneja algo con `send-keys`.
- **La sesión de una vista y las órdenes sin `-t`** — cada vista es una sesión propia en la otra máquina (`_dnl_N`), conectada, así que a menudo es allí la de actividad más reciente, y una orden de tmux lanzada fuera de tmux sin `-t` va a ella: `tmux new-window` creó su ventana en la sesión de la vista, y se fue con la vista (*medido* en 3.8a; tmux 3.8a no tiene forma de dejar una sesión fuera de esa elección). Los scripts de allí nombran su sesión o su panel con `-t`.
- **Una vista cuyo agente murió** — un agente matado de golpe en la otra máquina (SIGKILL, falta de memoria) no puede cerrar su vista: sus sumideros (`_dnl_N_25` … las sesiones que un Solo ver o un Ojear guarda para sus teclas) se quedan allí, y la sesión de la vista misma (`_dnl_N`) también salvo que tmux la cerrara al irse su cliente (ambos vistos), sin cliente, con la ventana enlazada, y salen en `tmux ls` y en choose-tree (*medido* en 3.8a). La siguiente vista allí las cierra: cada una guarda el pid de su agente, y la que tiene el agente muerto y ningún cliente se cierra como lo habría hecho su agente. La que dejó un agente anterior no guarda pid y se queda hasta que ese servidor termina.
- **`update-environment` y `attach -E`** — cuando un cliente se conecta, tmux copia variables como `SSH_AUTH_SOCK` del cliente a la sesión; `-E` se lo salta. Las vistas se crean con `-E`, así conectarse desde otro equipo nunca cambia el entorno de tus paneles (*medido*: un attach remoto normal dejó la sesión apuntando al visitante después de irse).
- **Opciones de usuario (`@nombre`)** — variables libres en un panel, ventana o sesión. Los hooks de los agentes escriben ahí su estado (`@claude`); una pestaña de vista toma el del otro equipo del título que escribe su vista, y marca su ventana con `@daneel_host`. Cualquier programa de un panel puede escribirlas también, así que se validan como texto no fiable.
- **Hooks y la cola de notificaciones** — los hooks son listas, así que Daneel usa sus propios índices y deja los tuyos en paz. Un `run-shell` sin `-b` en un hook de notificación para la única cola de notificaciones de tmux (*medido*: 1222 ms), así que los hooks de Daneel nunca bloquean.
- **`wait-for` es un cerrojo por paridad, no un contador** — `tmux wait-for -S <canal>` despierta a quien espera; si nadie espera, una señal se guarda para el siguiente, pero una **segunda** señal sin nadie esperando anula la primera (1 y 3 señales despiertan, 2 y 4 no; *medido*, igual en 3.8a y en master). Por eso no sirve como cerrojo fiable, y Daneel no lo usa así: la primera versión sondea, y el canal de empuje se elige más tarde midiendo (una FIFO no bloqueante, un cliente en modo control o suscripciones a formatos de OSC 7501 en la versión en desarrollo de tmux, prevista para 3.9). Un parche de una línea en upstream haría útil `wait-for`, y solo se propone si el empuje acaba necesitándolo.
- **Modo control (`tmux -C`)** — un protocolo de texto en el que tmux informa de eventos a un programa. Una pega, *medida*: un cliente de control dispara los hooks `client-attached` / `client-detached` como cualquier cliente, así que lo que cuelgue de ellos (restauraciones, guardados) tiene que filtrar por `#{client_control_mode}`.
- **Popups y paneles flotantes** — `display-popup` abre un recuadro sobre la ventana actual. Los paneles flotantes llegaron en tmux 3.7 (solo se movían y redimensionaban con el ratón) y pasaron a ser plenamente usables en 3.8; en la versión en desarrollo de tmux (prevista para 3.9) los propios popups pasan a ser paneles flotantes modales. El panel se abre en un popup; en 3.8 y posteriores, una ayuda fijada, como una traducción, puede vivir en un panel flotante.
- **Anidado** — una pestaña remota es un cliente tmux corriendo dentro de un panel de tu tmux local. La vista no tiene prefijo, así que tu tecla de prefijo va a tu tmux local.
- **OSC 7501** — el protocolo de estado de programas: un programa escribe su estado (`idle`, `working`, `done`, `blocked` con un tipo, `error`) como secuencia de escape. La versión en desarrollo de tmux (prevista para 3.9) lo interpreta y expone `#{pane_program_state}` (ausente en 3.8a, leído en su código); Daneel usa ese vocabulario desde el primer día y lee los hooks de los agentes en 3.7 y 3.8. El campo del mensaje es texto no fiable.
- **Fijar la versión y reinicios** — un servidor tmux conserva el binario con el que arrancó, así que cada actualización es un reinicio del servidor en cada equipo. tmux 3.8 lee los layouts de 3.7, pero 3.7 no lee los guardados por 3.8, así que volver atrás tras un guardado de 3.8 pierde los layouts. Fija una versión en todos y prueba antes una restauración completa en un servidor privado.

## Persistencia

- **tmux-resurrect y tmux-continuum** — resurrect guarda en un fichero sesiones, ventanas, paneles, layouts, carpetas y los programas elegidos, y los restaura; continuum guarda cada pocos minutos y restaura al arrancar el servidor tmux. Las sesiones que ves son las que estos restauran.
- **Sesiones de agente por panel** — un hook guarda en cada panel el identificador de su sesión de Claude Code; tras un reinicio la restauración ejecuta ahí `claude --resume <id>` en vez de un agente en blanco. Previsto en `integrations/claude-code/`; tu propio hook también sirve si escribe la misma opción del panel.
- **Nunca arrancar un servidor por mirar** — arrancar un servidor tmux lanza la restauración de continuum, que reanuda todos los agentes guardados. `snapshot` contesta `DOWN` en vez de arrancar tmux; solo una acción explícita lo arranca.
- **Dejar las vistas fuera de los guardados** — resurrect también guarda las sesiones agrupadas y las restaura como sesiones permanentes; incluso puede elegir una vista como «original» de un grupo (reproducido en los prototipos). Daneel incluye un filtro para el guardado de resurrect (`daneel-agent save-filter`, en su hook post-save-layout, antes del hook propio del usuario allí) que quita las filas de las vistas, así que un guardado con vistas abiertas es el mismo guardado sin esas filas. El mismo guardado escribe el registro propio de Daneel de las pestañas de vista, y un paso delante del hook post-restore-all de resurrect las devuelve tras una restauración. Close view termina de golpe el cliente de la vista allí, para que no se ejecute ningún hook del usuario; donde el agente de allí no puede (cuándo, en las vistas de la configuración), la vista termina por un cuelgue como antes, y un hook del usuario puede ejecutarse.

## Agentes de código

- **Sesiones de Claude Code** — cada conversación tiene un identificador de sesión (un UUID) y un fichero de transcript. `claude --resume <id>` la continúa; `--fork-session` continúa una copia con un identificador nuevo. El identificador de sesión reconoce a un agente entre equipos; los números de panel vuelven a empezar con el servidor tmux y no se usan para eso.
- **Hooks que informan del estado** — Claude Code ejecuta tus órdenes en ciertos eventos (prompt enviado, permiso pedido, turno terminado, sesión cerrada); un hook pequeño los convierte en el estado del panel; OpenCode hace lo mismo con un plugin. Daneel prevé incluir los dos, en `integrations/claude-code/` y `integrations/opencode/`, y puedes usar los tuyos siempre que escriban las mismas opciones del panel. Los agentes que hablan OSC 7501 lo informan directamente en la versión en desarrollo de tmux (prevista para 3.9).
- **Comprobación de pantalla** — un respaldo, previsto solo para paneles atascados en «trabajando» o «pregunta» varios minutos, para limpiar un estado que los hooks dejaron atrás.
- **Sesiones de OpenCode** — se guardan en una base de datos local que también tiene datos de la cuenta, así que nunca se copia; se enseñan sus estados, y mover sesiones de OpenCode se rechaza con un motivo claro.

## Sincronización de sesiones y mover

Mover una sesión de Claude Code necesita sus ficheros en los dos equipos y una regla para que solo un equipo los escriba.

- **Hub** — un equipo siempre encendido al que todos los demás llegan por SSH; guarda la última copia de los ficheros de cada sesión. Daneel puede usar una herramienta de sincronización con leases ya existente mediante un adaptador de órdenes, y prevé un hub integrado opcional. Con la sincronización en `none`, mover responde `feature_disabled`.
- **Lease** — un cerrojo por identificador de sesión, que en el hub tiene un solo equipo a la vez: solo quien lo tiene escribe ese transcript. Un lease tiene caducidad (TTL), así que el de un equipo que murió caduca solo.
- **Liberar al salir y al apagar** — cerrar el agente sube sus ficheros y luego libera el lease; un apagado limpio hace lo mismo.
- **Bifurcar cuando está abierta en otro sitio** — reanudar una sesión cuyo lease tiene otro equipo nunca escribe en ella: obtienes una copia con un identificador nuevo y un nombre visible. Así se cumple «nunca dos escritores».
- **Comprobado antes de escribirlo** — un identificador de sesión se comprueba contra el patrón de UUID antes de escribirlo en un shell remoto; cualquier otra cosa sería inyección de órdenes entre equipos.

| Viaja | No viaja |
|---|---|
| el transcript (la conversación entera) | los puntos de vuelta atrás, que se quedan en el origen |
| las llamadas a herramientas y sus resultados, tal como se registraron | el código sin commit y las ramas locales |
| el identificador de la sesión y su nombre | los servidores MCP configurados en un solo equipo y sus credenciales |
| | los permisos concedidos solo en esa sesión, un turno en marcha, las tareas en segundo plano |

## Escritorio y terminales

- **Terminales** — cualquier terminal que corra tmux. `TERM` dentro de tmux es el `default-terminal` de tmux, así que un equipo remoto nunca necesita la entrada terminfo de tu terminal; Daneel fija `TERM` de forma explícita en sus vistas.
- **Color verdadero y Shift+Enter** — el color de 24 bits pasa por tmux anidado cuando se declara; Shift+Enter como `ESC [13;2u` cruzó intacto dos servidores tmux anidados (*medido*).
- **Portapapeles OSC 52** — permite que un programa ponga algo en tu portapapeles local. tmux lo manda a todos los clientes que muestran el panel, así que copiar en una ventana compartida llena el portapapeles de todos los clientes que lo muestran. Una vista de Daneel de un panel de otro equipo no deja pasar ninguno: ni una escritura en el portapapeles ni un passthrough (`DCS tmux;`) de un programa de allí llega a tu tmux ni a tu terminal; no pasa ningún DCS del otro equipo, así que las imágenes sixel no se ven en una vista (*medido*: sin el filtro llegaban los dos, fuera cual fuera el `TERM` de la vista). Es una lista de lo que no pasa: la escritura en el portapapeles, todo DCS, APC, PM, SOS y la cadena de renombrar de screen se quedan fuera, y todo lo demás pasa, entre ellos los enlaces OSC 8, los títulos y el progreso (OSC 9;4). Una cadena que nunca termina se da por acabada 5 s después de empezar, como hace tmux (*medido*: antes, un `ESC P q` sin final del otro equipo dejaba la vista sin mostrar nada más, para siempre).
- **Eventos de foco** — un panel cuenta como enfocado si lo muestra cualquier cliente enfocado. Es uno de los motivos para guardar «visto» por servidor: el foco no se informa bien por cliente (los móviles y los clientes fantasma a menudo no informan nada).
- **Anchos de caracteres** — el ancho que cuenta es el de tmux, así que Daneel calibra sus tablas contra el servidor con `display -p '#{w:…}'` en vez de fiarse de la biblioteca de C.

## Energía y disponibilidad

- **Suspensión programada con despertar por RTC** — un temporizador del sistema suspende un equipo por la tarde y el reloj de tiempo real lo despierta; previsto con un inhibidor para que nunca se suspenda con un agente trabajando o un cliente conectado.
- **Wake-on-LAN** — un «paquete mágico» despierta un equipo dormido o apagado; normalmente necesita tarjeta de red por cable, y desde fuera de la red local algo dentro de ella tiene que enviarlo. La tecla <kbd>w</kbd>, donde funcione.

## Clientes móviles

- **Cliente fino** — el móvil no corre plugins ni aloja sesiones; mira y contesta por SSH dentro de tu red privada.
- **Claves en hardware** — el Android Keystore guarda la clave privada en hardware seguro; algunos móviles solo admiten ECDSA P-256 ahí. Se puede exigir la huella para usar la clave.
- **Avisos push** — [ntfy](https://ntfy.sh) es un servidor de avisos que puedes alojar tú; su app recibe mensajes con la app cerrada y sin el servicio push de Google. El texto del aviso (equipo, sesión, un mensaje corto) llega al servidor que configures.
- **Por qué no un servicio de control remoto en la nube** — las funciones de control remoto de los proveedores pasan tu sesión por sus servidores; Daneel mantiene el tráfico en tu propia red y funciona con cualquier programa de un panel de tmux.

## Empaquetado

- **Flake de Nix y módulo de Home Manager** — el flake compila Daneel; el módulo de Home Manager lo instala por usuario, escribe su configuración y arranca el servicio que vigila los equipos, y ofrece las teclas y las líneas de la barra para que las use tu configuración de tmux; no hace nada hasta que lo activas. Los nombres de equipo, las claves y los ajustes de cada equipo viven en tu propia configuración, nunca en este repositorio.
- **Configuración en TOML** — por capas (valores por defecto, `config.toml`, `config.d/*.toml`, una sección por equipo, `local.toml`); los secretos solo por referencia (un fichero, una variable de entorno o una orden), nunca escritos dentro. La primera versión lee JSON generado por el módulo de Home Manager con el mismo árbol de claves.
- **Los hooks conservan sus rutas** — un servidor tmux en marcha conserva las órdenes de hook que se le dieron; tras una actualización las nuevas se vuelven a aplicar al activar la configuración, así los cambios de la barra llegan a un servidor en marcha sin reiniciarlo.
