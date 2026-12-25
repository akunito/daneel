# Instalación

<p><a href="../README.es.md">← README</a> · <a href="configuration.md">Configuración (en inglés)</a> · <a href="tmux-versions.md">Versiones de tmux (en inglés)</a> · <a href="install.md">English</a></p>

Todavía no hay ninguna versión publicada: esto instala lo que hay en `main`, que cambia cada día, y nadie lo ha usado todavía un día entero. Lo *comprobado* aquí dice cuándo y cómo; lo que no está probado lo dice.

## Qué necesita

- **Linux, x86_64 o aarch64.** Los paquetes del flake se hacen solo para esos dos sistemas (`systems` en `flake.nix`). macOS: el código compila para los dos Mac (`scripts/check-darwin`, una comprobación de compilación hecha aquí), nadie lo usa allí, el flake solo da a un Mac la shell de `nix develop` y no hay archivo de launchd: el servicio del módulo es un servicio de usuario de systemd.
- **tmux 3.8a en cada equipo**, la única versión soportada y probada. Si tu distribución trae 3.8, actualízala a 3.8a: en 3.8, un panel que termina mientras está abierto un menú abierto para él puede terminar el servidor de tmux y todas sus sesiones (23 de 25 en servidores privados, 21 de 25 con el propio menú del clic derecho de tmux; 3.8a 0 de 75: [tmux-versions.md](tmux-versions.md), punto 69), y Daneel abre esos menús con un clic derecho. Ninguna otra versión está probada; `daneel doctor` nombra el equipo cuyo servidor de tmux corre otra, y en 3.8 dice esto. No distingue un 3.8a sin los parches de este proyecto de uno con ellos: sin el parche 0006, el propio `respawn-window -k` de tmux en una ventana de dos paneles o más que un cliente está mirando termina el servidor (el Reiniciar… de Daneel en el menú de la pestaña lo evita: `nix/tmux/bar.nix`) ([nix/tmux-patches](../nix/tmux-patches/README.md)). Con Nix, el flake da el 3.8a con el que se prueba (abajo).
- OpenSSH, inicio de sesión con clave, las claves de host ya en `known_hosts` y una red privada entre los equipos: [Requisitos](../README.es.md#requisitos).
- **Una Nerd Font** en el terminal para los extremos redondos de las píldoras (U+E0B6 y U+E0B4); sin ella salen como cajas o huecos. `bar.pill.style = "bare"` dibuja las píldoras de las pestañas sin extremos, pero la píldora de los recuentos, la etiqueta de host de la pestaña de una vista y una pestaña que se arrastra siguen usando esos dos glifos. La línea de estado de una sola línea (abajo) no usa ninguno.
- **Los estados de los agentes vienen de hooks tuyos.** Ningún agente muestra un estado hasta que un hook suyo pone la opción de panel `@claude` ([sus valores](configuration.md#on-each-host)); Daneel todavía no trae hooks, ni para Claude Code ni para ningún otro agente. Sin uno, un panel cuyo programa es `claude` u `opencode` se lista sin estado.

## Linux, con Nix y Home Manager

Los flakes tienen que estar activados: `experimental-features = nix-command flakes` en `nix.conf` (en NixOS: `nix.settings.experimental-features = [ "nix-command" "flakes" ];`).

En tu flake, la entrada, e `inputs` pasado a los módulos de Home Manager:

```nix
{
  inputs = {
    # … tus nixpkgs y home-manager …
    daneel.url = "github:akunito/daneel";
  };
  outputs = { nixpkgs, home-manager, ... }@inputs: {
    homeConfigurations.me = home-manager.lib.homeManagerConfiguration {
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      extraSpecialArgs = { inherit inputs; };
      modules = [ ./home.nix ];
    };
  };
}
```

Con Home Manager como módulo de NixOS, lo mismo es `home-manager.extraSpecialArgs = { inherit inputs; };`. No añadas `inputs.daneel.inputs.nixpkgs.follows`: Daneel se compilaría entonces con un nixpkgs con el que nadie lo ha probado.

`home.nix`, el uso completo más pequeño:

```nix
{ config, pkgs, inputs, ... }:
let
  t = inputs.daneel.lib.tmux;
in
{
  # tu propio home, como lo pide Home Manager
  home = { username = "user-a"; homeDirectory = "/h/user-a"; stateVersion = "26.05"; };  # los tres tuyos
  imports = [ inputs.daneel.homeModules.default ];
  programs.daneel = {
    enable = true;
    settings = {
      self.name = "host-a";
      hosts.host-b.ssh = "host-b";   # un alias de tu ~/.ssh/config, o usuario@host
      tmux.push = true;              # apagado por defecto: sin él no llega nada a la barra
    };
  };
  programs.tmux = {
    enable = true;
    # el tmux con el que se prueba Daneel: 3.8a con los parches de nix/tmux-patches
    package = pkgs.tmux.overrideAttrs (old: {
      inherit (t) version;
      src = pkgs.fetchFromGitHub { owner = "tmux"; repo = "tmux"; rev = t.version; inherit (t) hash; };
      patches = (old.patches or [ ]) ++ t.patches;
    });
    extraConfig = ''
      set -g status-right-length 100
      set -g status-right '${config.programs.daneel.statusFormat}'
    '';
  };
}
```

*Comprobado* el 2026-12-25: este `home.nix` se evalúa a una generación de Home Manager con el nixpkgs y el Home Manager del propio flake, y ese `package` es exactamente la derivación que prueba la puerta (el mismo `.drv`). Con tu nixpkgs son el mismo código y los mismos parches, compilados con la receta de tmux de tu nixpkgs; una receta cuyos propios parches ya no se apliquen a 3.8a hace fallar la compilación. Un tmux nuevo vale desde el siguiente arranque del servidor de tmux, nunca en uno que ya corre. Sin `programs.tmux.enable`, pon las dos líneas de `status-right` de [la barra de estado](configuration.md#in-the-tmux-status-bar) en tu propia configuración de tmux.

Con `enable`, el módulo instala `daneel` y `daneel-agent`, escribe `~/.config/daneel/config.json` (comprobado al compilar), arranca el servicio de usuario `daneel` (`daneel client run`) y, en Linux, añade una entrada de escritorio "Daneel". Cada cosa se puede apagar: `service.enable = false`, `window.launcher = false`, `agent.package = null` (`nix/home-manager.nix`).

### La clave propia del servicio

Sin `ssh.identity`, el servicio entra en los otros equipos con tus propias claves de ssh y puede hacer allí todo lo que puedes hacer tú (`daneel doctor` lo advierte). Además corre bajo systemd, normalmente sin ssh-agent, así que una clave con frase de paso no le sirve. Dale una clave propia, sin frase de paso, a la que cada host solo deje leer la lista de paneles:

```sh
ssh-keygen -t ed25519 -N '' -C daneel-poller -f ~/.ssh/daneel_poller
```

En cada uno de los otros hosts, pon `~/.ssh/daneel_poller.pub` en el `authorized_keys` de ese usuario como la línea `restrict,command="daneel-agent forced",from="ADDRESS"` de [On each host](configuration.md#on-each-host), y añade a `settings`:

```nix
ssh.identity = "${config.home.homeDirectory}/.ssh/daneel_poller";  # una cadena, nunca una ruta: una ruta copia la clave al store
```

Con `ssh.identity`, a ssh se le da esa clave primero y ningún agente (`IdentitiesOnly=yes`, `IdentityAgent=none`: `crates/daneel-transport/src/ssh.rs`). Un archivo que no existe para cada llamada antes de que arranque ssh (`cannot use KEY`): no se intenta ningún host. Una clave que existe pero que un host rechaza (un `from=` que no coincide, por ejemplo) no es el final: una clave que tu propia configuración de ssh nombra para ese host se prueba después y entra, con todo lo que pueda hacer. `daneel doctor` lo advierte (`warn  ssh: HOST: ssh may log in there with … too`), y la fila `ssh.identity` de [Configuration](configuration.md) dice cómo dejar esas claves para tus propios inicios de sesión. Con `ssh.identity` puesto y un host que lo rechaza, `daneel fix host-b` imprime la línea de `authorized_keys` que hay que añadir allí; antes dice que ssh entra con tus propias claves.

### Los otros equipos

Cada uno de los otros equipos necesita tmux 3.8a y `daneel-agent`, un programa de `sh` POSIX que necesita tmux y las herramientas habituales del sistema (`awk`, `ps`, `id`, `od`, `mktemp`; `tar` y `gzip` para el filtro de tmux-resurrect) (`agent/daneel-agent`; el módulo lo instala en los equipos que lo usan). Tiene que encontrarse en el `PATH` de un inicio de sesión no interactivo, que suele ser más corto que el de una shell interactiva: prueba `ssh host-b command -v daneel-agent`. Si no, da su ruta absoluta en `hosts.host-b.agent` (escrita entera: `~` no se expande ahí), o pon `hosts.host-b.deliver = "streamed"`, que envía el agente con cada llamada y no instala nada, pero entonces un panel de ese host no se puede abrir en una pestaña, y la clave que entra allí tiene que poder ejecutar cualquier cosa, así que no la clave restringida del servicio ([On each host](configuration.md#on-each-host)).

Después, `daneel doctor` comprueba la configuración y cada equipo, `daneel fix host-b` dice qué hacer con uno que rechaza, y `daneel status` imprime la línea que muestra la barra.

## La barra

Lo que da el ejemplo del módulo de arriba es una línea, a la derecha de la barra propia de tmux. Más allá, hoy:

- **Dos líneas con los colores de Daneel** (los recuentos al principio de la primera línea, la línea de hosts como segunda): los formatos de [la barra de estado](configuration.md#in-the-tmux-status-bar), que el módulo también da como `config.programs.daneel.bar.counts` y `config.programs.daneel.bar.hosts`. Funcionan en un tmux 3.8a de serie.
- **La barra de las imágenes** (la rejilla de pestañas, los menús, arrastrar una pestaña, los títulos de los paneles) todavía no es una instalación documentada. `config.programs.daneel.tmux.bar` da sus líneas de tmux para que una configuración las monte; está escrita para una sola configuración por ahora y no es una interfaz estable: [With Nix](configuration.md#with-nix). Más de 4 líneas de pestañas y la imagen bajo la barra necesitan el tmux con parches.

## Sin Nix

Todavía no hay una forma probada de conseguir el binario `daneel` sin Nix: compilar en un clon con tu propio cargo, o `cargo install` desde git, no está probado (el proyecto se compila con el rustc 1.97.1 de `nix develop`). Con `daneel` en tu `PATH`, lo que funciona en un tmux 3.8a de serie es lo que [Configuración](configuration.md) describe a mano: las [líneas de estado](configuration.md#in-the-tmux-status-bar) y la [tecla del popup del panel](configuration.md#the-panel), `daneel client run` arrancado por ti (fuera del módulo de Home Manager no se incluye ningún archivo de servicio) y `agent/daneel-agent` copiado a cada uno de los otros equipos.

## Sin soporte

- Un tmux que no sea 3.8a, y cualquier sistema que no sea Linux (Windows por WSL y un contenedor llegan después).
- Estados de agentes sin hooks tuyos (arriba).
- Mover una sesión en marcha entre equipos, las vistas previas, los plugins, el móvil: [lo que todavía no funciona](../README.es.md#estado-y-hoja-de-ruta).

## Desinstalar

- **Con el módulo**: `programs.daneel.enable = false` y un switch. Se van el programa, el agente, el archivo de configuración y la entrada de escritorio, y también el servicio: Home Manager para un servicio que se quita en el switch con su `systemd.user.startServices` por defecto (true en el Home Manager que fija este flake); si no, `systemctl --user stop daneel`. Un servicio parado quita su línea de tmux en tres segundos; un formato de estado que todavía la lee muestra `daneel ?` (la línea de hosts: `daneel is not running`) hasta que lo quitas de tu configuración de tmux.
- **El tmux en marcha se queda con lo que cargó** hasta que su servidor vuelve a arrancar: quitar una línea de la configuración y volver a cargarla no cambia ninguna opción ni asociación ya puesta. Para la barra de las imágenes, sus líneas de deshacer (`undrag`, `unaway`, `stockMenu`, `unpane` de `config.programs.daneel.tmux.bar`) la sacan de un servidor en marcha; el módulo nunca las ejecuta, lo hace tu configuración. Devuelven las asociaciones **propias de tmux**, no las tuyas: las asociaciones del ratón de los paneles de tmux 3.8 y sus menús en los otros clics derechos, con el texto propio de tmux y sus agujeros (`nix/tmux/pane-stock.conf`, `nix/tmux/menu-stock.conf`: Alt y un clic derecho en una pestaña, por ejemplo, tiene el Respawn de tmux, `respawn-window -k`, y un Rename que ejecuta lo que dice el nombre); el menú del clic derecho de la línea de estado, que es el propio de tmux con el Respawn seguro de Daneel (`kill-pane -a` y después `respawn-pane -k`) y su Rename (`stockMenu`, `nix/tmux/bar.nix`); su rueda sobre la línea de estado; `pane-border-format` se quita y vuelve al valor por defecto de tmux, `status-format[5]` y siguientes se quitan, y las líneas 0 a 4 quedan para que tu configuración las vuelva a poner. El `pane-border-status` de cada ventana vuelve a como estaba. Las teclas de prefijo no recuperan nada ([With Nix](configuration.md#with-nix)). Después, vuelve a cargar tu propia configuración.
- **Sin el módulo**: para `daneel client run`, quita los formatos de estado y la tecla del popup de tu configuración de tmux y quítalos también del servidor en marcha (`set -gu status-right`, …), y quita `daneel-agent` de los otros equipos junto con la línea de `authorized_keys` de la clave del servicio.
- Los archivos propios de Daneel: `~/.config/daneel/` y `~/.local/state/daneel/` (o bajo `$XDG_CONFIG_HOME` y `$XDG_STATE_HOME`); las exportaciones están en `daneel`, en tu carpeta de descargas.
