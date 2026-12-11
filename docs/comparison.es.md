# Comparado con

<p><a href="../README.es.md">← README</a> · <a href="design.es.md">Diseño</a> · <a href="concepts.es.md">Conceptos</a> · <a href="roadmap.es.md">Hoja de ruta</a> · <a href="comparison.es.md">Comparado con</a> · <a href="comparison.md">English</a></p>

Antes de empezar se leyeron otras herramientas (su documentación y sus repositorios, sin instalar nada). Cada una tiene otro alcance:

- **[Herdr](https://github.com/herdrdev/herdr)** — un entorno para agentes de código con su propio multiplexor de terminal, que incluye varios equipos por SSH en una ventana. Sustituye a tmux en vez de conectarse a él, así que no se une a las sesiones de tmux que ya tienes; su documentación no describe mover sesiones de agentes entre equipos.
- **[Rex](https://www.superlogical.com/rex/docs/what-is-rex)** — un terminal nuevo construido sobre libghostty con su propio servidor, que es el dueño de tus shells; los clientes (Mac, iOS, Windows en alfa y una CLI) se conectan a los servidores por un socket Unix, por SSH o por Tailscale. Es su propio multiplexor, no tmux.
- **[Atuin Threads](https://docs.atuin.sh/latest/ai/threads/)** — Atuin graba las sesiones de muchos agentes de código como «threads» en su almacén cifrado y sincronizado; una sesión conserva un mismo identificador en cada equipo, y puedes reanudarla en otro equipo o continuarla en otro agente. Mueve transcripts, no sesiones de tmux en vivo, y no tiene barra de tmux ni attach.
- **[agent-deck](https://github.com/asheshgoplani/agent-deck)** — un gestor de sesiones de terminal para agentes de IA, una sola TUI para varios agentes.
- **[muxflow](https://github.com/gal064/muxflow)** — un IDE de tmux pensado para trabajar en remoto con agentes de código, con varios equipos y avisos.
- **[claude-squad](https://github.com/smtg-ai/claude-squad)** — gestiona varios agentes de terminal (Claude Code, Codex, OpenCode…) en un solo equipo.
