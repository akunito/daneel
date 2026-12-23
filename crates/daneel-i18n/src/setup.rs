//! The first-run setup popup: its five steps, their lines and keys, and what it says when it has written. Spanish: Spain, tú, the
//! glossary's words (equipo for a machine or host, preajuste); Polish: a draft until a speaker reviews it. Commands, file names and keys
//! stay as typed.

crate::texts! {
    SETUP = "first-run setup (daneel init, or the panel's first start)";

    /// {0}: the step, of five
    SETUP_TITLE = "first run · step {0} of 5", "primer uso · paso {0}/5", "pierwszy raz · krok {0}/5";
    /// {0}: this machine's name; {1}: the step, of five
    SETUP_TITLE_ON = "first run on {0} · step {1} of 5", "primer uso en {0} · paso {1}/5", "pierwszy raz na {0} · krok {1}/5";

    /// the step titles, as the rail lists them
    STEP_MACHINE = "this machine", "este equipo", "ten komputer";
    STEP_HOSTS = "hosts to watch", "qué vigilar", "obserwowane";
    STEP_CHECK = "check them", "comprobar", "sprawdź";
    STEP_PRESET = "keys preset", "preajuste", "preset";
    STEP_WRITE = "write", "guardar", "zapis";
    /// step 1's line, after the title, the name and where it comes from
    R_CHANGES_IT = "r changes it", "r lo cambia", "r zmienia";
    /// step 2's line, after its title; {0}: seconds
    LINE_HOSTS = "from ~/.ssh/config · each one on is polled every {0} s", "de ~/.ssh/config · los activos se consultan cada {0} s", "z ~/.ssh/config · włączone są odpytywane co {0} s";
    /// step 3's line, after its title (the command as typed)
    LINE_CHECK = "daneel doctor on what you ticked", "daneel doctor de lo marcado", "daneel doctor zaznaczonych";
    /// step 5's line, after its title
    LINE_WRITE = "config.toml (shared) + local.toml (this machine)", "config.toml (común) + local.toml (este equipo)", "config.toml (wspólny) + local.toml (tylko tu)";

    /// where the name comes from
    AS_CONFIGURED = "as configured", "configurado", "ustawiona";
    FROM_HOSTNAME = "from the hostname", "del nombre de host", "z nazwy hosta";
    GIVES_ONE = "r gives it one", "r le pone uno", "r nadaje nazwę";
    TYPED = "typed", "tuyo", "twoja";
    /// {0}: the name typed so far, before the cursor
    NAME_PROMPT = "name: {0}█", "nombre: {0}█", "nazwa: {0}█";
    NAME_CHARS = "a name is 1 to 32 of a-z, 0-9 and -, starting with a letter or digit", "un nombre: de 1 a 32 de a-z, 0-9 y -, empieza por letra o cifra", "nazwa: od 1 do 32 znaków a-z, 0-9 i -, na początku litera lub cyfra";

    NO_SSH_HOST = "no host in ~/.ssh/config: add one later with daneel config set hosts.NAME.ssh ALIAS", "sin equipos en ~/.ssh/config: añade uno con daneel config set hosts.NAME.ssh ALIAS", "brak komputerów w ~/.ssh/config: dodaj przez daneel config set hosts.NAME.ssh ALIAS";
    /// after a name left out and why
    LEFT_OUT = "left out", "fuera", "pomijany";
    /// the reasons a name is left out (WHY_GIT also for a name that is no host name) (daneel init --detect prints them in English); "this machine" is STEP_MACHINE
    WHY_THIS_MACHINE_BY_NAME = "this machine, by name", "este equipo (nombre)", "ten komputer (nazwa)";
    WHY_GIT = "not a host name here", "nombre no válido", "zła nazwa";
    /// {0}: the files, by name
    NOT_READ_FILES = "{0} included, not read", "{0} incluido, sin leer", "{0}: nie wczytano";
    /// after what was not read: one file
    ADD_ITS = "add its hosts by hand", "sus equipos, a mano", "dodaj je ręcznie";
    /// after what was not read: several files
    ADD_THEIR = "add their hosts by hand", "sus equipos, a mano", "dodaj je ręcznie";

    NOTHING_TICKED = "nothing ticked: only this machine is watched", "nada marcado: solo se vigila este equipo", "nic nie zaznaczono: tylko ten komputer";
    /// a host that answered; {0}: the host, {1}: the agent's version, {2}: tmux's
    CHECK_OK [same] = "{0} agent {1} · tmux {2}", "{0} agente {1} tmux {2}", "{0} agent {1} · tmux {2}";
    AFTER_A_FAILURE = "C checks again · ⏎ goes on: a host that failed stays on and shows ⚠ in the bar", "C comprobar otra vez · ⏎ seguir: si falla, sigue activo con ⚠ en la barra", "C sprawdź znów · ⏎ dalej: z błędem zostaje włączony, z ⚠ na pasku";

    /// {0}: the file, as shown
    WOULD_BECOME = "{0} would become:", "{0} quedaría así:", "{0} po zmianie:";
    /// {0}: the file Home Manager writes
    ADD_THERE = "{0}: what to add there instead", "{0}: qué añadir allí", "{0}: co dodać tam zamiast tego";
    NIX_ADD = "add to programs.daneel.settings, then home-manager switch:", "en programs.daneel.settings, luego home-manager switch:", "do programs.daneel.settings, potem home-manager switch:";

    /// the footer of each step: a key, then what it does; the last part stays when the line is narrow
    KEYS_1 = "⏎ next step  r changes the name  esc leave · nothing is written", "⏎ seguir  r cambiar nombre  esc salir · sin guardar nada", "⏎ dalej  r zmień nazwę  esc wyjdź · bez zapisu";
    KEYS_2 = "space tick  ↑↓ move  ⏎ next step  ← back  esc leave · nothing is written", "space marcar  ↑↓ mover  ⏎ seguir  ← atrás  esc salir · sin guardar nada", "space zaznacz  ↑↓ ruch  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu";
    KEYS_3 = "C checks again  ⏎ next step  ← back  esc leave · nothing is written", "C comprobar  ⏎ seguir  ← atrás  esc salir · sin guardar nada", "C sprawdź znów  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu";
    KEYS_4 = "↑↓ pick  ⏎ next step  ← back  esc leave · nothing is written", "↑↓ elegir  ⏎ seguir  ← atrás  esc salir · sin guardar nada", "↑↓ wybierz  ⏎ dalej  ← wróć  esc wyjdź · bez zapisu";
    KEYS_5 = "⏎ write it  ← back  esc leave · nothing is written", "⏎ guardar  ← atrás  esc salir · sin guardar nada", "⏎ zapisz  ← wróć  esc wyjdź · bez zapisu";
    CHECKING = "checking… (esc leaves; nothing is written)", "comprobando… (esc: salir, sin guardar)", "sprawdzam… (esc: wyjście, bez zapisu)";
    /// Home Manager writes the configuration: nothing else to write
    HM_CLOSES = "⏎ closes: the hosts go where the lines above say", "⏎ cerrar: equipos según las líneas de arriba", "⏎ zamknij: komputery według wierszy powyżej";
    HM_WRITES_LOCAL = "⏎ writes local.toml and closes: the hosts go where the lines above say", "⏎ guardar local.toml y cerrar: equipos según las líneas de arriba", "⏎ zapisz local.toml i zamknij: komputery według wierszy powyżej";

    /// after "configuration written · N hosts on", the hosts another file keeps off; {0}: their names
    STILL_OFF = " · still off where another file says so: {0}", " · apagados por otro archivo: {0}", " · wyłączone przez inny plik: {0}";

    @plural NOT_READ "step 2: included files of ~/.ssh/config not read, by count" = ["{0} included file not read", "{0} included files not read"], ["{0} incluido sin leer", "{0} incluidos sin leer"], ["{0} plik pominięty", "{0} pliki pominięte", "{0} plików pominiętych"];
    @plural WRITTEN "the toast after writing; {0}: hosts on, {1}: what to run next" = ["configuration written · {0} host on · {1}", "configuration written · {0} hosts on · {1}"], ["configuración escrita · {0} equipo activo · {1}", "configuración escrita · {0} equipos activos · {1}"], ["konfiguracja zapisana · {0} komputer włączony · {1}", "konfiguracja zapisana · {0} komputery włączone · {1}", "konfiguracja zapisana · {0} komputerów włączonych · {1}"];
}
