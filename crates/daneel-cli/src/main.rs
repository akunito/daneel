//! `daneel`: the CLI, which is the product; thin with `client`, full with `host`.
//!
//! stdout carries the result (with `--json`, always exactly one envelope); stderr the error for people. Exit codes: `daneel_core::Exit`.

use daneel_core::action::ACTIONS;
use daneel_core::config::edit::Change;
use daneel_core::config::{self, Config, Layers};
use daneel_core::error::{envelope_err, envelope_ok};
use daneel_core::{Code, Error, Exit};
use daneel_json::Value;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[cfg(all(feature = "testkit", feature = "client"))]
mod far_stand_in;
mod here;

// Marker text the release guard searches for in the binary (scripts/check-release-guard).
#[cfg(feature = "testkit")]
const BUILD: &str = " DANEEL_TESTKIT_BUILD";
#[cfg(not(feature = "testkit"))]
const BUILD: &str = "";

const HELP: &str = "\
usage: daneel [--json] [--config FILE] COMMAND

  ls [--format fzf]       list the tmux panes of every host
  find [WORDS…]           the conversations of every host that hold every word (case ignored), newest first: host, time, folder and a
                          line of its text, secrets taken out; one open in a pane says where (live: HOST SERVER PANE, as open takes
                          them); no WORDS: every conversation; a host that was not read, or not all of it, is said (--json too).
                          From an agent, or outside this machine's tmux: private sessions (daneel private) only counted
  group set NAME [WINDOW…] tabs of this tmux in a group, moved after the group's last tab; WINDOW: @ and its number (default: the current one);
                          NAME: 1 to 24 characters, no blank at an end, no control or invisible character, # or %
  group clear [WINDOW…]   take the tabs out of their groups
  group rename NAME NEW   the group's tabs under another name, its colour and fold with them
  group swap WINDOW WINDOW  two tabs of one group (or of none) take each other's place
  group ls                the groups of this tmux and their tabs, and their tabs on other machines (--json too)
  group send NAME --dry-run  who would get the text on stdin, and why not the others: a plan only, sending is not built (--json too);
                          select send CLIENT SESSION --dry-run: the same for the tabs that client has chosen
  group colour NAME SLOT  the group's colour on this desktop: 1 to 8, or 0 automatic
  group fold NAME         fold the group on this desktop; group unfold NAME
  group close|restart NAME  ask, on a client of the group's session (this one, else the last active), whether to close or restart its tabs,
                          as the bar's menu does; nothing is done without a person's yes there, and with no client it refuses (--json too)
  group seen|snooze NAME  mark its done tabs seen, take the ones that ask off the queue for snooze.minutes, on every machine that has the
                          group (--json too)
  group export NAME [--format txt|md|ansi]  a file of each of its tabs in export.dir, as a tab's Export as ▸ (--json too)
  group side NAME         its 2 to 4 tabs of this machine (4 panes at most) joined into the first one's tab, tiled, as the bar's Show side by
                          side in one tab: nothing is closed but their emptied windows, views are left out (--json too)
  group VERB --select     close, restart, seen, snooze, export and side over the tabs this client has chosen on the bar, in place of a group
  group set NAME --select  the tabs this client has chosen into NAME, other machines' chosen sessions on their machines, each said with its
                          machine (--json too); group clear --select takes them out of their groups
  select ls CLIENT SESSION  the tabs that client has chosen on the bar in that session (--json too); select clear CLIENT ends the selection
  status                  one line for the tmux status bar, from the running service
  next                    the client goes to the next pane that waits for somebody, on any host
  back                    the client goes back to where it was before next
  palette                 find any action, agent pane or host by a few letters, and run it
  panel [STATE]           look through the panes of every host, from the running service;
                          STATE: only those that are asks, error, done or working;
                          --host NAME: only that host's (@N: the N-th host of the bar); --keys: open on its keys;
                          --missed: open on the missed notifications
  open HOST SERVER PANE   a pane of another host in a tab of this tmux; SERVER is PID-START, PANE a number or tmux's %N;
                          --read-only: View only, what is typed in it reaches nothing there (i in it types into it)
  paste NAME SERVER PANE  the text on stdin (at most 16 KiB) into the prompt of that pane, on this machine or another; never sent (no Enter)
  send-file NAME SERVER PANE -- FILE  the file to that machine by its agent (here nothing is copied), then its path there pasted into
                          that pane's prompt, never sent; --no-paste NAME -- FILE: only sent, its path printed;
                          --popup NAME SERVER PANE, --popup @WINDOW: the popup that asks for the file, for that pane or what that tab shows
  window                  a terminal of Daneel's own (window.terminal, kitty) on window.session of tmux.socket's server, else the tmux it is typed in, else the default one, where Shift+click reaches tmux;
                          your own terminal settings stay; --json
  terminal check          Shift+click in a popup of this tmux client: whether it reaches tmux in this terminal; --timeout SECONDS (30), --json
  export HOST SERVER PANE a pane's history into a file of ~/Downloads/daneel, secrets taken out;
                          --format txt|ansi|md, --out FILE (- for stdout), --copy (tmux's buffer and the client's clipboard,
                          the newest 1 MiB), --no-redact; export @WINDOW: what that tab shows
  snooze HOST SERVER PANE take an ask off the queue for snooze.minutes (15): still shown, not counted, not next;
                          until its pane no longer asks. unsnooze HOST SERVER PANE puts it back;
                          snooze @WINDOW: what that tab of this tmux shows; snooze --all, unsnooze --all: every ask
  seen --all              mark every done pane as seen: this tmux's, and every other machine's over your own ssh
  connect HOST            the service tries that host now (its waits between tries start again)
  asks                    the open asks of every host, oldest first, from the running service: host, server, pane, kind
                          (permission, question, other), age, seen, fresh or stale (its host has not answered lately), doubted (this machine's pane drew nothing for 10 s); an ask stays until its pane no longer asks (--json too)
  wait [asks]             wait until there is an open ask, not a stale or doubted one, and print it as asks does (--json: one object); --new: one that opened
                          after the wait began; --timeout SECONDS (1 to 86400; none: no end), then exit 124. It only watches:
                          nothing is ever answered, typed or pasted into a pane
  wait state HOST SERVER PANE --until STATES  until that pane's agent reports one of STATES (a comma list of done, asks, idle,
                          busy, error, wait: idle), then that state, one line (--json: one object); a state counts only from a poll
                          that started after the wait began (already there: at the next poll), and only the agent's own state, never
                          quiet output. wait done HOST SERVER PANE: --until done. --timeout
                          SECONDS, then 124; exit 8 when it can no longer be known: its host stops answering, the pane closes, its tmux
                          server is another one
  private HOST SERVER PANE on|off  that pane's asks private, or not: with asks.reviewer set, every caller but a shell's pane of this
                          machine (not panes whose poll shows an agent by id, command, start command or state, nor
                          outside tmux) gets only how many there are, in asks and never in wait; by its
                          conversation, else by its window until that tmux server ends. private @WINDOW [on|off]: that tab's active pane
                          (none: toggle). on from anyone; off and toggle only from a shell's pane of this machine, else exit 7.
                          private list: every mark, as private off MARK takes it (a shell's pane only; a conversation's mark ends
                          after 90 days unseen). asks.private_groups: by group
  role held               what the prompt hook held while a role that holds was on (--json too)
  role [list]             who holds each role of roles.<name> (--json too; a holder of a one-holder role is not confirmed until every
                          machine was asked after it), from the running service; from anyone
  role HOST SERVER PANE ROLE on|off  that pane's conversation gets the role, or loses it; kept by conversation (a restart of
                          Daneel, tmux or the session keeps it) and put on the pane (@daneel_roles: names, on or off, stamps). A role
                          of one holder ends the older holder. role @WINDOW ROLE on|off: that tab's active pane (the tab menu). From a
                          shell's pane of this machine or none (the menu), never an agent's: exit 7
  review HOST PANE TEXT   a note on that open ask (PANE as asks says it), shown beside it in asks and the panel, from the pane of the
                          conversation asks.reviewer names only; at most 200 characters, no control or invisible one; it ends with its ask.
                          Never an answer: it goes to no pane. Exit 5 not the reviewer, 6 no such open ask
  restart HOST PANE [--dry-run]  this machine's idle Claude session in PANE ended and the same conversation resumed in the same pane
                          (its model and effort given back), from the pane restart.by names only (a role's or a conversation's), never over its own;
                          --dry-run: each check and what it said, nothing done. No text of the conversation. Exit 0 restarted (or
                          would be), 7 not that pane or refused, 3 stopped after the end or back changed (the stop file: a person looks)
  restart clear           takes the stop file away, from a person only (a shell's pane, or outside tmux)
  new --on HOST FOLDER PROGRAM [--name NAME] [--dry-run]
                          a session on that host's tmux: PROGRAM (claude, opencode, codex, shell) in FOLDER (/… or a quoted ~/…; never made)
  fix HOST                what to do about a host a person must fix: its key, its login, its agent (changes nothing)
  alias HOST [TEXT]       what the bar, the panel and the menus show for a host (empty: its name); no TEXT: what they show
  hide HOST, show HOST    take a host's chip and views off this client's bar, or put them back (not saved)
  menu counts|bar X       the bar's right-click menus (board 28), at column X; menu host NAME|@N X: a host's;
                          menu export|tab-host @WINDOW X|W: a tab's submenus (board 30), W at the tab;
                          menu remote I X: another machine's session on the bar (its pill's I); menu remote-bar NAME X: its setting
  bar remote all|off|without HOST
                          other machines' sessions on this bar: bar.remote.show and bar.remote.hosts in local.toml, and the service at once
  rename WINDOW           rename a window of this tmux (@ and its number), in one line of a popup
  close-view %PANE        close the view in that pane: its client there ends first, so that no hook of the user's runs there
  view-mode %PANE only|type   the view in that pane again as View only, or to type into (the tab menu's): its client there ends first
  client run              watch the hosts, so that ls answers at once
  client reload           the service reads the configuration again (today: systemctl --user restart daneel)
  doctor [--host NAME]    check the configuration and every host, or that one (off or not)
  keys check              the panel's keys: none on two actions, none left without, the letter table (board 38); the prefix keys against tmux's
  keys apply [--load]     bind keys.prefix.* in tmux's prefix table, keeping what was on each key to give back; --load: the bar's own line
  theme check             every ink is 4.5 or more on its grounds, in the theme in use (board 39)
  init --detect           propose a configuration
  init --detect --write   write it, every host off; never over a configuration that is there
  setup [hosts]           board 42's first run: this machine, hosts from ~/.ssh/config, doctor, keys, the change first;
                          hosts: at the hosts (the bar's menu, Add a host…)
  settings [SECTION]      boards 37-40: every key, where it comes from, pending changes and Apply; SECTION: general hosts bar
                          mouse keys theme motion notifications privacy plugins advanced
  config validate [FILE]  check the configuration
  config explain [KEY]    say what is configured, and where
  config get KEY          one key: its value, default, file, scope and what applies it
  config list             every key: --section S, --changed (what a file sets), --all
  config export           what the configuration sets, as TOML (--section S, keys: the settings' Keys; local keys are left out)
  config import FILE      every key of FILE into local.toml, or the file of --scope; --dry-run shows what changes
  config diff             what is configured against what the running service runs
  config set KEY VALUE    set a key in local.toml; --scope shared: config.toml, machine: its [machine.SELF] table
  config unset KEY        take a key out of local.toml, or of the file of --scope
  actions                 list the actions
  errors                  list the error codes
  version, help

--dry-run goes with config set, config unset, config import, snooze, unsnooze, new, restart, group send and select send: what would
change is said and nothing is done; any other command refuses it. After --, nothing is an option.

Exit status: 0 done, 1 error, 2 wrong usage, 3 a person has to act, 4 some hosts failed, 5 not the reviewer, 6 no such open ask, 7 refused (daneel private), 8 not known
(wait state: host silent, pane closed, another tmux server), 124 the wait's time is up.
";

struct Output {
    text: String,
    json: Value,
    exit: Exit,
}

impl Output {
    fn ok(text: String, data: Value) -> Self {
        Output {
            text,
            json: envelope_ok(data),
            exit: Exit::Ok,
        }
    }
}

#[derive(Clone)]
struct Args {
    json: bool,
    config: Option<PathBuf>,
    /// `--format`: fzf for ls, txt, ansi or md for export.
    format: Option<String>,
    /// `export --out FILE`, `-` for stdout.
    out: Option<String>,
    no_redact: bool,
    /// `export --copy`: onto tmux's buffer and the client's clipboard, no file (the tab menu's Copy as Markdown).
    copy: bool,
    /// `send-file --no-paste`: the file goes there and its path is printed; nothing goes into a pane.
    no_paste: bool,
    dry_run: bool,
    detect: bool,
    /// `init --detect --write` (board 42).
    write: bool,
    /// `new --on HOST` and `new --name NAME` (board 46).
    on: Option<String>,
    /// `fix --popup` and `new --popup`: the menus' popups (boards 44, 46).
    popup: bool,
    /// `fix --popup --from panel|tab`: the panel's host menu or the tab menu's Host ▸ opened it, and its title says so (Panel release check
    /// F9); none: the chip menu.
    from: Option<String>,
    name: Option<String>,
    /// `panel --host NAME`.
    host: Option<String>,
    /// `config list --section S`.
    section: Option<String>,
    /// `config list --changed`: only what a file sets.
    changed: bool,
    /// `group close|restart|seen|snooze|export|side|clear --select` and `group set NAME --select`: over the caller's client's selection, in
    /// place of a group (set's NAME is the group it goes into).
    select: bool,
    /// `config list --all`: also the keys with neither a value nor a default. `seen --all`, `snooze --all`, `unsnooze --all`: every one.
    all: bool,
    /// `panel --keys`: it opens on its keys (help).
    keys: bool,
    /// `panel --missed`: it opens on the missed notifications (the counts menu's Notifications…).
    missed: bool,
    /// `open --read-only`: View only, board 45.
    read_only: bool,
    /// `keys apply --load`: the bar's lines ran (every key), in the server `$TMUX` names.
    load: bool,
    /// `terminal check --timeout SECONDS`, `wait --timeout SECONDS`.
    timeout: Option<u64>,
    /// `wait --new`: only an ask that opened after the wait began.
    new: bool,
    /// `wait state --until STATES`: a comma list of state words (pane_wait::Until).
    until: Option<String>,
    /// `terminal check --inner FILE`: the popup's own program, which answers into FILE (not in the help).
    inner: Option<PathBuf>,
    /// `config set|unset --scope`: which file; local.toml when not given.
    scope: Option<config::keys::Scope>,
    words: Vec<String>,
}

fn main() -> ExitCode {
    #[cfg(all(feature = "testkit", feature = "client"))]
    far_stand_in::install();
    // the panel's settle time, for a driven test that steps over rows on a loaded machine (daneel-tui run.rs SETTLE_MS)
    #[cfg(all(feature = "testkit", feature = "client"))]
    if let Some(ms) = std::env::var("DANEEL_LAB_SETTLE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        daneel_tui::set_settle(std::time::Duration::from_millis(ms));
    }
    // a slow disk under the looks file (group.rs `synced`), for the driven test of a fold that does not wait for it
    #[cfg(all(feature = "testkit", feature = "client"))]
    if let Some(ms) = std::env::var("DANEEL_LAB_SYNC_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        daneel_client::group::set_sync_delay(std::time::Duration::from_millis(ms));
    }
    let raw: Vec<OsString> = std::env::args_os().skip(1).collect();
    // Known before the arguments are checked: the caller gets its error in the form it asked for.
    let json = raw.iter().take_while(|a| *a != "--").any(|a| a == "--json");
    let (out, exit) = match args(raw).map_err(|e| (e, false)).and_then(|a| {
        let writes = matches!(
            a.words.iter().map(String::as_str).collect::<Vec<_>>()[..],
            ["config", "set" | "unset" | "import", ..]
        );
        run(&a).map_err(|e| (e, writes))
    }) {
        Ok(o) if json => (line(&o.json), o.exit),
        Ok(o) => (o.text, o.exit),
        Err((e, writes)) => {
            let exit = e.code.exit();
            if json {
                (line(&envelope_err(&e)), exit)
            } else {
                let err = failure_text(&e, writes);
                // Nothing is left to report a failure to.
                let _ = std::io::stderr().write_all(err.as_bytes());
                (String::new(), exit)
            }
        }
    };
    // Not println!, which panics when stdout is closed or full.
    let mut stdout = std::io::stdout().lock();
    if stdout
        .write_all(out.as_bytes())
        .and_then(|()| stdout.flush())
        .is_err()
    {
        return ExitCode::from(Code::Output.exit() as u8);
    }
    ExitCode::from(exit as u8)
}

/// Board 41/42's failure lines: a person's fix says "fix (a person)" and a linked file is named without its directory; a refused change says
/// that nothing was written; `config_invalid` and `file_exists` lead with their code word.
fn failure_text(e: &Error, writes: bool) -> String {
    let mut err = if e.code == Code::ManagedFile {
        let dir = dir()
            .map(|d| format!("{}/", d.display()))
            .unwrap_or_default();
        format!("daneel: {}\n", e.message.replace(&dir, ""))
    } else if e.code == Code::ConfigInvalid && writes {
        format!("daneel: config_invalid {e} · nothing written\n")
    } else if e.code == Code::FileExists {
        format!("daneel: file_exists {e}\n")
    } else {
        format!("daneel: {e}\n")
    };
    if let Some(h) = e.to_do() {
        if e.code == Code::ManagedFile {
            // the board lines the alternative up under the fix
            let (fix, here) = h
                .split_once("; or here: ")
                .map_or((h, None), |(f, r)| (f, Some(r)));
            err.push_str(&format!(
                "fix (a person): {fix}{}\n",
                if here.is_some() { ";" } else { "" }
            ));
            if let Some(r) = here {
                err.push_str(&format!("         or here: {r}\n"));
            }
        } else {
            err.push_str(&format!("for you to do: {h}\n"));
        }
    }
    err
}

fn line(v: &Value) -> String {
    let mut s = v.to_string();
    s.push('\n');
    s
}

/// A pane number, or tmux's own form of it (`%3`).
#[cfg(feature = "client")]
fn pane_number(s: &str) -> Result<u32, Error> {
    s.strip_prefix('%')
        .unwrap_or(s)
        .parse()
        .map_err(|_| usage("PANE is a number"))
}

fn usage(m: impl Into<String>) -> Error {
    Error::new(Code::Usage, m)
}

fn args(raw: Vec<OsString>) -> Result<Args, Error> {
    let mut a = Args {
        json: false,
        config: None,
        format: None,
        out: None,
        no_redact: false,
        copy: false,
        no_paste: false,
        dry_run: false,
        detect: false,
        write: false,
        on: None,
        name: None,
        popup: false,
        from: None,
        host: None,
        section: None,
        changed: false,
        all: false,
        select: false,
        keys: false,
        missed: false,
        read_only: false,
        load: false,
        scope: None,
        timeout: None,
        new: false,
        until: None,
        inner: None,
        words: Vec::new(),
    };
    let mut it = raw.into_iter();
    let mut options = true;
    while let Some(arg) = it.next() {
        if !options {
            a.words.push(word(arg)?);
        } else if arg == "--" {
            options = false;
        } else if arg == "--dry-run" {
            a.dry_run = true;
        } else if arg == "--detect" {
            a.detect = true;
        } else if arg == "--write" {
            a.write = true;
        } else if arg == "--json" {
            a.json = true;
        } else if arg == "--config" {
            let f = it.next().ok_or_else(|| usage("--config needs a file"))?;
            if a.config.replace(f.into()).is_some() {
                return Err(usage("--config is given twice"));
            }
        } else if arg == "--host" {
            let h = it.next().ok_or_else(|| usage("--host needs a name"))?;
            if a.host.replace(word(h)?).is_some() {
                return Err(usage("--host is given twice"));
            }
        } else if arg == "--format" {
            let f = it.next().ok_or_else(|| usage("--format needs a name"))?;
            if a.format.replace(word(f)?).is_some() {
                return Err(usage("--format is given twice"));
            }
        } else if arg == "--out" {
            let f = word(it.next().ok_or_else(|| usage("--out needs a file, or -"))?)?;
            // `--out --json` would take the option for a file name.
            if f.starts_with('-') && f != "-" {
                return Err(usage(
                    "--out takes a file, or -; a file that starts with - goes as ./-name",
                ));
            }
            if a.out.replace(f).is_some() {
                return Err(usage("--out is given twice"));
            }
        } else if arg == "--popup" {
            a.popup = true;
        } else if arg == "--select" {
            a.select = true;
        } else if arg == "--from" {
            let v = word(
                it.next()
                    .ok_or_else(|| usage("--from takes panel or tab"))?,
            )?;
            if v != "panel" && v != "tab" {
                return Err(usage("--from takes panel or tab"));
            }
            if a.from.replace(v).is_some() {
                return Err(usage("--from is given twice"));
            }
        } else if arg == "--on" || arg == "--name" {
            let what = if arg == "--on" {
                "--on needs a host"
            } else {
                "--name needs a name"
            };
            let v = word(it.next().ok_or_else(|| usage(what))?)?;
            // audit: `--name --dry-run` took the option for the name
            if v.starts_with('-') {
                return Err(usage(
                    "--on and --name take a word that does not start with -",
                ));
            }
            let slot = if arg == "--on" {
                &mut a.on
            } else {
                &mut a.name
            };
            if slot.replace(v).is_some() {
                return Err(usage("--on or --name is given twice"));
            }
        } else if arg == "--timeout" {
            let v = word(it.next().ok_or_else(|| usage("--timeout needs seconds"))?)?;
            let s = v
                .parse::<u64>()
                .ok()
                .filter(|s| (1..=86400).contains(s))
                .ok_or_else(|| usage("--timeout is 1 to 86400 seconds"))?;
            if a.timeout.replace(s).is_some() {
                return Err(usage("--timeout is given twice"));
            }
        } else if arg == "--until" {
            let v = word(it.next().ok_or_else(|| usage("--until needs states"))?)?;
            if a.until.replace(v).is_some() {
                return Err(usage("--until is given twice"));
            }
        } else if arg == "--inner" {
            let f = it.next().ok_or_else(|| usage("--inner needs a file"))?;
            if a.inner.replace(f.into()).is_some() {
                return Err(usage("--inner is given twice"));
            }
        } else if arg == "--section" {
            let f = it.next().ok_or_else(|| usage("--section needs a name"))?;
            if a.section.replace(word(f)?).is_some() {
                return Err(usage("--section is given twice"));
            }
        } else if arg == "--scope" {
            let f = word(
                it.next()
                    .ok_or_else(|| usage("--scope needs shared, machine or local"))?,
            )?;
            let s = config::keys::Scope::parse(&f)
                .ok_or_else(|| usage("--scope is shared, machine or local"))?;
            if a.scope.replace(s).is_some() {
                return Err(usage("--scope is given twice"));
            }
        } else if arg == "--new" {
            if std::mem::replace(&mut a.new, true) {
                return Err(usage("--new is given twice"));
            }
        } else if arg == "--changed" {
            a.changed = true;
        } else if arg == "--all" {
            a.all = true;
        } else if arg == "--keys" {
            a.keys = true;
        } else if arg == "--missed" {
            a.missed = true;
        } else if arg == "--read-only" {
            a.read_only = true;
        } else if arg == "--load" {
            a.load = true;
        } else if arg == "--copy" {
            if std::mem::replace(&mut a.copy, true) {
                return Err(usage("--copy is given twice"));
            }
        } else if arg == "--no-paste" {
            if std::mem::replace(&mut a.no_paste, true) {
                return Err(usage("--no-paste is given twice"));
            }
        } else if arg == "--no-redact" {
            if std::mem::replace(&mut a.no_redact, true) {
                return Err(usage("--no-redact is given twice"));
            }
        } else {
            let w = word(arg)?;
            if w.starts_with('-') && !matches!(w.as_str(), "--version" | "--help" | "-h") {
                return Err(usage(format!("unknown option {w:?}")));
            }
            a.words.push(w);
        }
    }
    Ok(a)
}

fn word(arg: OsString) -> Result<String, Error> {
    arg.into_string()
        .map_err(|_| usage("an argument is not valid UTF-8"))
}

/// The refusal of --dry-run names the commands that take it, as HELP's line does (it said "a command that changes something").
fn dry_run_refused() -> String {
    let line = HELP
        .split("\n\n")
        .find(|p| p.starts_with("--dry-run goes with "))
        .unwrap_or("--dry-run goes with a command that changes something");
    let list = line.split(':').next().unwrap_or(line);
    list.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The commands that take --dry-run; HELP's --dry-run line names the same (a test compares them).
fn takes_dry_run(words: &[&str]) -> bool {
    matches!(
        words,
        ["config", "set" | "unset" | "import", ..]
            | ["snooze" | "unsnooze", ..]
            | ["new", ..]
            | ["restart", ..]
            | ["group" | "select", "send", ..]
    )
}

fn run(a: &Args) -> Result<Output, Error> {
    let words: Vec<&str> = a.words.iter().map(String::as_str).collect();
    if a.host.is_some() && !matches!(words.first(), Some(&"panel" | &"doctor")) {
        return Err(usage("--host goes with panel and doctor"));
    }
    let exporting = words.first() == Some(&"export");
    #[cfg(feature = "client")]
    let group_export = matches!(words.as_slice(), ["group", "export", ..]);
    if a.select
        && !matches!(
            words.as_slice(),
            [
                "group",
                "close" | "restart" | "seen" | "snooze" | "export" | "side" | "clear"
            ] | ["group", "set", _]
        )
    {
        return Err(usage(
            "--select goes with group close, restart, seen, snooze, export, side and clear without a NAME, and with group set NAME",
        ));
    }
    match a.format.as_deref() {
        None => {}
        Some("fzf") if !a.json && words == ["ls"] => {}
        Some("fzf") => return Err(usage("--format fzf goes with ls, without --json")),
        #[cfg(feature = "client")]
        Some(f)
            if (exporting || group_export) && daneel_client::export::Format::parse(f).is_some() => {
        }
        #[cfg(feature = "client")]
        Some(_) if exporting || group_export => {
            return Err(usage(format!(
                "--format takes: {}",
                daneel_client::export::Format::NAMES
            )));
        }
        Some(_) => return Err(usage("--format takes: fzf (ls)")),
    }
    if (a.out.is_some() || a.no_redact || a.copy) && !exporting {
        return Err(usage("--out, --copy and --no-redact go with export"));
    }
    if a.copy && a.out.is_some() {
        return Err(usage("--copy or --out: one of them"));
    }
    if a.no_paste && words.first() != Some(&"send-file") {
        return Err(usage("--no-paste goes with send-file"));
    }
    if a.scope.is_some() && !matches!(words.as_slice(), ["config", "set" | "unset" | "import", ..])
    {
        return Err(usage("--scope goes with config set, unset and import"));
    }
    if a.section.is_some() && !matches!(words.as_slice(), ["config", "list" | "export"]) {
        return Err(usage("--section goes with config list and config export"));
    }
    if a.changed && words.as_slice() != ["config", "list"] {
        return Err(usage("--changed goes with config list"));
    }
    if a.all
        && !matches!(
            words.as_slice(),
            ["config", "list"] | ["seen"] | ["snooze"] | ["unsnooze"]
        )
    {
        return Err(usage(
            "--all goes with config list, seen, snooze and unsnooze",
        ));
    }
    if a.keys && words.first() != Some(&"panel") {
        return Err(usage("--keys goes with panel"));
    }
    let waiting = matches!(words.as_slice(), ["wait"] | ["wait", "asks"]);
    let on_pane = matches!(words.as_slice(), ["wait", "state" | "done", ..]);
    if a.inner.is_some() && words.as_slice() != ["terminal", "check"] {
        return Err(usage("--inner goes with terminal check"));
    }
    if a.timeout.is_some() && !waiting && !on_pane && words.as_slice() != ["terminal", "check"] {
        return Err(usage("--timeout goes with terminal check and wait"));
    }
    if a.timeout.is_some_and(|t| t > 600) && !waiting && !on_pane {
        return Err(usage("terminal check's --timeout is 1 to 600 seconds"));
    }
    if a.new && !waiting {
        return Err(usage("--new goes with wait and wait asks"));
    }
    if a.until.is_some() != matches!(words.as_slice(), ["wait", "state", ..]) {
        return Err(usage(
            "it is `daneel wait state HOST SERVER PANE --until STATES`, and --until goes with it alone (wait done is --until done)",
        ));
    }
    if a.load && words.as_slice() != ["keys", "apply"] {
        return Err(usage("--load goes with keys apply"));
    }
    if a.read_only && !matches!(words.as_slice(), ["open", _, _, _] | ["bar", "open", _]) {
        return Err(usage("--read-only goes with open and bar open"));
    }
    if a.missed && words.first() != Some(&"panel") {
        return Err(usage("--missed goes with panel"));
    }
    if a.missed && a.keys {
        return Err(usage("--keys or --missed: the panel opens on one of them"));
    }
    // the missed list is every host's and not of one state: a filter given with it would filter nothing it shows (audit)
    if a.missed && (a.host.is_some() || words.len() > 1) {
        return Err(usage("--missed goes with panel alone"));
    }
    if a.popup && !matches!(words.as_slice(), ["fix" | "new" | "send-file", ..]) {
        return Err(usage("--popup goes with fix, new or send-file"));
    }
    if a.popup && a.no_paste {
        return Err(usage(
            "send-file --popup pastes the path: --no-paste goes without it",
        ));
    }
    if a.from.is_some() && !(a.popup && words.first() == Some(&"fix")) {
        return Err(usage("--from goes with fix --popup"));
    }
    if (a.on.is_some() || a.name.is_some()) && words.first() != Some(&"new") {
        return Err(usage("--on and --name go with new"));
    }
    if a.dry_run && !takes_dry_run(&words) {
        return Err(usage(dry_run_refused()));
    }
    if a.detect != (words == ["init"]) {
        return Err(usage("it is `daneel init --detect`"));
    }
    if a.write && (!a.detect || a.config.is_some()) {
        return Err(usage(
            "--write goes with init --detect, and writes where the configuration is looked for",
        ));
    }
    match words.as_slice() {
        ["init"] if a.write => init_write(),
        ["init"] => Ok(detect()),
        ["version" | "--version"] => {
            let v = daneel_proto::VERSION;
            Ok(Output::ok(
                format!("daneel {v}{BUILD}\n"),
                Value::object([("version", Value::from(v))]),
            ))
        }
        ["help" | "--help" | "-h"] => Ok(Output::ok(
            HELP.to_owned(),
            Value::object([("help", Value::from(HELP))]),
        )),
        // Move here's child (daneel-client move_here.rs): started by the panel with its plan's file and no command word; not a verb, and
        // nothing in the help. It says what it does in toasts; its exit says whether it moved.
        #[cfg(feature = "client")]
        [] if std::env::var_os(daneel_client::move_here::PLAN_VAR).is_some() => {
            let plan = std::env::var_os(daneel_client::move_here::PLAN_VAR).unwrap_or_default();
            let config = load(a)?;
            let exit = match daneel_client::move_here::child(&config, Path::new(&plan)) {
                0 => Exit::Ok,
                2 => Exit::Usage,
                _ => Exit::Error,
            };
            Ok(Output {
                text: String::new(),
                json: Value::Null,
                exit,
            })
        }
        [] => Err(usage("no command; try `daneel help`")),
        ["actions"] => Ok(actions()),
        ["errors"] => Ok(errors()),
        ["config", "validate"] => valid(&load(a)?),
        ["config", "validate", file] => {
            if a.config.is_some() {
                return Err(usage("two configuration files"));
            }
            valid(&config::load_file(file.as_ref())?)
        }
        ["config", "get", key] => get(a, key),
        ["config", "list"] => config_list(a),
        ["config", "export"] => config_export(a),
        #[cfg(feature = "client")]
        ["config", "diff"] => config_diff(a),
        ["config", "import", file] => config_import(a, file),
        ["config", "explain"] => explain(a, None),
        ["config", "explain", key] => explain(a, Some(key)),
        ["config", "set", key, value] => {
            let scope = a.scope.unwrap_or(config::keys::Scope::Local);
            change(a, key, Some(value), |dir| {
                config::edit::set_in(dir, scope, key, value, a.dry_run)
            })
        }
        ["config", "unset", key] => {
            let scope = a.scope.unwrap_or(config::keys::Scope::Local);
            change(a, key, None, |dir| {
                config::edit::unset_in(dir, scope, key, a.dry_run)
            })
        }
        #[cfg(feature = "client")]
        ["doctor"] => {
            let c = load(a)?;
            // board 40's D and add host: one host, off ones too (a host being added joins off until this passes)
            if let Some(h) = &a.host {
                return Ok(daneel_client::doctor_host(&c, h, runtime().as_deref())?.into());
            }
            Ok(daneel_client::doctor(&c, runtime().as_deref())?.into())
        }
        #[cfg(feature = "client")]
        ["keys", "check"] => Ok(daneel_client::keys_check(&load(a)?).into()),
        #[cfg(feature = "client")]
        ["keys", "apply"] => keys_apply(a),
        #[cfg(feature = "client")]
        ["theme", "check"] => Ok(daneel_client::theme_check(&load(a)?).into()),
        #[cfg(feature = "client")]
        ["ls"] => list(a),
        #[cfg(feature = "client")]
        ["find", words @ ..] => find(a, words),
        #[cfg(feature = "client")]
        ["status"] => status(a),
        #[cfg(feature = "client")]
        ["asks"] => asks(a),
        #[cfg(feature = "client")]
        ["review", host, pane, text] => review(a, host, pane, text),
        #[cfg(feature = "client")]
        ["restart", "clear"] if !a.dry_run => restart_clear(a),
        #[cfg(feature = "client")]
        ["restart", host, pane] => restart(a, host, pane),
        #[cfg(feature = "client")]
        ["wait"] | ["wait", "asks"] => wait(a),
        #[cfg(feature = "client")]
        ["wait", "state", host, server, pane] => {
            wait_state(a, host, server, pane, a.until.as_deref().unwrap_or(""))
        }
        #[cfg(feature = "client")]
        ["wait", "done", host, server, pane] => wait_state(a, host, server, pane, "done"),
        #[cfg(feature = "client")]
        ["private", host, server, pane, how @ ("on" | "off")] => {
            private_pane(a, host, server, pane, how)
        }
        #[cfg(feature = "client")]
        ["private", "list"] => private_list(a),
        #[cfg(feature = "client")]
        ["private", "off", mark] => private_forget(a, mark),
        // The tab menu's "Private: not for the reviewer" (`on`); without one, the toggle
        #[cfg(feature = "client")]
        ["private", window, how @ ("on" | "off")] => private_tab(a, window, how),
        #[cfg(feature = "client")]
        ["private", window] => private_tab(a, window, "toggle"),
        #[cfg(feature = "client")]
        ["role"] | ["role", "list"] => role_list(a),
        #[cfg(feature = "client")]
        ["role", "held"] => Ok(role_held()),
        #[cfg(feature = "client")]
        ["role", host, server, pane, role, how @ ("on" | "off")] => {
            role_pane(a, host, server, pane, role, *how == "on")
        }
        #[cfg(feature = "client")]
        ["role", window, role, how @ ("on" | "off")] if window.starts_with('@') => {
            role_tab(a, window, role, *how == "on")
        }
        #[cfg(feature = "client")]
        ["client", "reload"] => client_reload(a),
        #[cfg(feature = "client")]
        ["client", "run"] => {
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let l = layers(a)?;
            let c = l.config()?;
            let settings = match &a.config {
                Some(f) => std::path::PathBuf::from(f),
                None => dir()?,
            };
            match daneel_client::serve(&c, &settings, &runtime, &running_line(&l)?)? {}
        }
        #[cfg(feature = "client")]
        ["panel", state @ ..] if !a.json && state.len() <= 1 => {
            let state = state.first().copied();
            if state.is_some_and(|s| !daneel_tui::STATE_NAMES.contains(&s)) {
                return Err(usage("STATE is asks, error, done or working"));
            }
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let again = a.clone();
            // board 42 A: where there is no configuration yet, the panel's key opens the setup instead (never back: setup does not exec
            // the panel)
            let c = match load(a) {
                Ok(c) => c,
                Err(e) if first_run(a, &e) => return setup(1),
                Err(e) => match unloaded(a, "panel", e)? {
                    Some(c) => c,
                    None => return Ok(Output::ok(String::new(), Value::Null)),
                },
            };
            // what it draws, in ui.lang (the service's decision when it is auto)
            daneel_client::lang::install(&c);
            // `--host @N`: the N-th host of the bar (its chips' ranges are h1, h2…, in this order)
            let host = match a.host.as_deref() {
                Some(h) => Some(host_named(&c, h)?),
                None => None,
            };
            daneel_tui::run(
                &c,
                // the panel installs it itself, between frames: not on the poller thread
                move || layers(&again).and_then(|l| l.config()).ok(),
                &runtime,
                state,
                host.as_deref(),
                a.keys,
                a.missed,
                a.config.as_deref(),
            )?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["panel", ..] if a.json => Err(usage("panel is for people: it has no --json")),
        #[cfg(feature = "client")]
        ["setup"] if !a.json && a.config.is_none() => setup(1),
        // board 43 B's "+ add a host": at the hosts
        #[cfg(feature = "client")]
        ["setup", "hosts"] if !a.json && a.config.is_none() => setup(2),
        #[cfg(feature = "client")]
        ["setup", ..] => Err(usage(
            "setup is for people, and writes where the configuration is looked for: no --json, no --config",
        )),
        // Boards 37-40 (D6): the settings popup, at a section; it writes where the configuration is looked for, as setup does.
        #[cfg(feature = "client")]
        ["settings", rest @ ..] if !a.json && a.config.is_none() && rest.len() <= 1 => {
            let section = match rest.first() {
                None => daneel_tui::settings::Section::General,
                Some(w) => daneel_tui::settings::Section::parse(w).ok_or_else(|| {
                    usage(format!(
                        "no settings section {w:?}: {}",
                        daneel_tui::settings::Section::ALL
                            .map(|s| s.word())
                            .join(", ")
                    ))
                })?,
            };
            let (offers, unread) = ssh_offers(&dir()?);
            daneel_client::lang::install_in(&dir()?);
            daneel_tui::settings::popup(&dir()?, section, offers, unread, runtime().as_deref())?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["settings", ..] => Err(usage(
            "settings is for people, and writes where the configuration is looked for: no --json, no --config; at most one section",
        )),
        // `prefix a`: from a key binding, so what goes wrong is said to the client too, where somebody sees it.
        #[cfg(feature = "client")]
        [verb @ ("next" | "back")] if !a.json => {
            let c = load(a)?;
            let done = if *verb == "back" {
                daneel_client::own::back(&c)
            } else {
                let runtime = runtime()
                    .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))
                    .map_err(|e| told(&c, "next", e))?;
                match daneel_client::panel_now(&c, &runtime) {
                    daneel_client::panel::Answer::Hosts(h) => daneel_client::own::next(&c, &h),
                    other => Err(other.trouble().unwrap_or_default()),
                }
            };
            match done {
                Ok(()) => Ok(Output::ok(String::new(), Value::Null)),
                Err(why) => {
                    if let Some(c2) = daneel_client::own::whose(&c) {
                        daneel_client::own::tell(
                            &c,
                            &c2,
                            daneel_client::toast::Kind::Failure,
                            "next",
                            why,
                        );
                    }
                    Err(Error::new(Code::Unknown, why))
                }
            }
        }
        // `prefix v`. Picking a panel puts it in the palette's place, in the same popup.
        #[cfg(feature = "client")]
        ["palette"] if !a.json => {
            let c = match load(a) {
                Ok(c) => c,
                Err(e) if first_run(a, &e) => return setup(1),
                Err(e) => match unloaded(a, "palette", e)? {
                    Some(c) => c,
                    None => return Ok(Output::ok(String::new(), Value::Null)),
                },
            };
            // the palette, and the New and Settings it opens in its place
            daneel_client::lang::install(&c);
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let (state, host) = match daneel_tui::palette(&c, &runtime)? {
                Some(daneel_tui::Run::Panel { state, host }) => (state, host),
                // board 46: the dialog in the palette's place
                Some(daneel_tui::Run::New(host)) => {
                    daneel_tui::new_popup(&c, host.as_deref(), "~/", Some(&runtime))?;
                    return Ok(Output::ok(String::new(), Value::Null));
                }
                // Send a file: its popup for the tab the palette was opened over, in the palette's place
                Some(daneel_tui::Run::SendFile) => {
                    let at = daneel_client::own::current_tab(&c)
                        .and_then(|w| daneel_client::own::tab_pane(&c, &w))
                        .map_err(usage)?;
                    let (host, server, pane) = at;
                    let h = any_host(&c, &host)?;
                    daneel_tui::send_popup(&c, h, &server, pane)?;
                    return Ok(Output::ok(String::new(), Value::Null));
                }
                // boards 37-40: the settings popup in the palette's place
                Some(daneel_tui::Run::Settings) => {
                    let (offers, unread) = ssh_offers(&dir()?);
                    daneel_tui::settings::popup(
                        &dir()?,
                        daneel_tui::settings::Section::General,
                        offers,
                        unread,
                        Some(&runtime),
                    )?;
                    return Ok(Output::ok(String::new(), Value::Null));
                }
                _ => return Ok(Output::ok(String::new(), Value::Null)),
            };
            use std::os::unix::process::CommandExt;
            let program =
                std::env::current_exe().map_err(|e| Error::new(Code::Unknown, e.to_string()))?;
            let mut panel = std::process::Command::new(program);
            if let Some(f) = &a.config {
                panel.arg("--config").arg(f);
            }
            panel.arg("panel").args(state);
            if let Some(h) = host {
                panel.arg("--host").arg(h);
            }
            // Only comes back when it could not be started.
            let e = panel.exec();
            Err(Error::new(
                Code::Unknown,
                format!("the panel cannot be started: {e}"),
            ))
        }
        #[cfg(feature = "client")]
        ["group", "send", name] => send_plan(a, daneel_client::send_plan::To::Group(name)),
        #[cfg(feature = "client")]
        ["select", "send", client, session] => {
            send_plan(a, daneel_client::send_plan::To::Chosen { client, session })
        }
        #[cfg(feature = "client")]
        ["group", rest @ ..] => group(a, rest),
        #[cfg(feature = "client")]
        ["select", rest @ ..] => select(a, rest),
        #[cfg(feature = "client")]
        ["bar-menu", rest @ ..] => bar_menu(a, rest),
        // The tab bar's layout, run by its hooks (nix/tmux/bar.nix): no configuration is read, nothing is printed and nothing fails.
        #[cfg(feature = "client")]
        ["bar", "layout"] => {
            daneel_client::bar_layout::run(runtime().as_deref(), false);
            Ok(Output::ok(String::new(), Value::Null))
        }
        // a notch of the wheel where there is a picture: coalesced with the other notches' runs
        #[cfg(feature = "client")]
        ["bar", "layout", "wheel"] => {
            daneel_client::bar_layout::run(runtime().as_deref(), true);
            Ok(Output::ok(String::new(), Value::Null))
        }
        // A press on another machine's session on the bar (bar.nix openClick): its view opened, or gone to; what went wrong said to the client
        // that pressed (run-shell shows nothing a program prints).
        #[cfg(feature = "client")]
        ["bar", "open", id] => {
            let c = load(a)?;
            daneel_client::lang::install(&c);
            let done = daneel_client::remote::open(&c, id, a.read_only);
            if let (Err(why), Some(client)) = (&done, daneel_client::own::whose(&c)) {
                use daneel_client::toast::Kind;
                daneel_client::own::tell(&c, &client, Kind::Failure, "open", why);
            }
            // not a usage error: the words were right, the pill or its server is gone (the parser test takes exit 2 for a wrong command)
            done.map_err(|m| Error::new(Code::PaneGone, m))?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // A remote pill's Remote sessions on the bar ▸ (menu.rs remote_bar): bar.remote.show and bar.remote.hosts, as `daneel alias` writes.
        #[cfg(feature = "client")]
        ["bar", "remote", how @ ..] => bar_remote(a, how),
        // The paste: the text on stdin into the prompt of that pane, never sent (for dictation, groups and the inbox alike)
        #[cfg(feature = "client")]
        ["paste", name, server, pane] => paste(a, name, server, pane),
        // A file to that machine, by the agent's put; its path there is printed
        #[cfg(feature = "client")]
        ["send-file", name, file] if !a.popup => send_file(a, name, None, file),
        #[cfg(feature = "client")]
        ["send-file", name, server, pane, file] if !a.popup => {
            send_file(a, name, Some((server, pane)), file)
        }
        // The tab menu's Send a file…: its popup for what that tab shows, on the client that chose it; what went wrong said to it.
        #[cfg(feature = "client")]
        ["send-file", window] if a.popup && !a.json && window.starts_with('@') => {
            let c = load(a)?;
            daneel_client::lang::install(&c);
            let done = daneel_client::own::send_tab(&c, window);
            if let (Err(why), Some(client)) = (&done, daneel_client::own::whose(&c)) {
                use daneel_client::toast::Kind;
                daneel_client::own::tell(&c, &client, Kind::Failure, "send a file", why);
            }
            done.map_err(usage)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Send a file's popup (the row menu's, the tab menu's and the palette's): one path field, then the file there and its path pasted.
        #[cfg(feature = "client")]
        ["send-file", name, server, pane] if a.popup && !a.json => {
            let pane = pane_number(pane)?;
            server_id(server)?;
            let c = load(a)?;
            daneel_client::lang::install(&c);
            let h = any_host(&c, name)?;
            daneel_tui::send_popup(&c, h, server, pane)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["send-file", ..] if a.popup => Err(usage(
            "send-file --popup NAME SERVER PANE opens its popup for that pane (send-file --popup @WINDOW: for what that tab shows)",
        )),
        // What is in that tab.
        #[cfg(feature = "client")]
        ["view", name, server, pane] if !a.json => {
            let c = load(a)?;
            daneel_client::lang::install(&c);
            daneel_tui::view(&c, host(&c, name)?, server, pane, runtime().as_deref())?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // The tab menu's Peek: what that tab shows, in Peek's popup on the client that chose it; what went wrong said to it.
        #[cfg(feature = "client")]
        ["peek", window] if !a.json && window.starts_with('@') => {
            let c = load(a)?;
            let done = daneel_client::own::peek_tab(&c, window);
            if let (Err(why), Some(client)) = (&done, daneel_client::own::whose(&c)) {
                use daneel_client::toast::Kind;
                daneel_client::own::tell(&c, &client, Kind::Failure, "peek", why);
            }
            done.map_err(usage)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Peek (board 45): what the popup of the panel's ␣ runs.
        #[cfg(feature = "client")]
        ["peek", name, server, pane] if !a.json => {
            let c = load(a)?;
            let pane = pane_number(pane)?;
            server_id(server)?;
            // this machine too: its own agent shows it (peek_here)
            let found = c.enabled_hosts().find(|h| h.name == *name);
            let found =
                found.ok_or_else(|| usage(format!("no host {name:?} in the configuration")))?;
            daneel_tui::peek(&c, found, server, pane.into())?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["view-mode", pane, mode @ ("only" | "type")] if !a.json => {
            let c = load(a)?;
            let how = daneel_client::own::view_mode(&c, pane, *mode == "only")
                .map_err(|m| Error::new(Code::Unknown, m))?;
            Ok(Output::ok(format!("{how}\n"), Value::Null))
        }
        #[cfg(feature = "client")]
        ["close-view", pane] if !a.json => {
            let c = load(a)?;
            let how = daneel_client::own::close_view_pane(&c, pane)
                .map_err(|m| Error::new(Code::Unknown, m))?;
            Ok(Output::ok(format!("{how}\n"), Value::Null))
        }
        #[cfg(feature = "client")]
        ["rename", window] if !a.json => {
            let c = load(a)?;
            // a line of the bar, in a popup without a border
            daneel_client::install_bar_theme(&c);
            daneel_tui::rename(&c, window)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["export", target @ ..] if matches!(target.len(), 1 | 3) => {
            // `@WINDOW`: the pane that tab shows, here or another machine's (board 30: the tab menu's Export as ▸ passes ids only)
            let done = match target {
                [name, server, pane] => export(a, name, server, pane),
                [window] => load(a).and_then(|c| {
                    let (host, server, pane) =
                        daneel_client::own::tab_pane(&c, window).map_err(|e| {
                            // only the argument itself is a usage error; a window that is gone or says nothing is not
                            let code = if e.starts_with("WINDOW is") {
                                Code::Usage
                            } else {
                                Code::Unknown
                            };
                            Error::new(code, e)
                        })?;
                    export(a, &host, &server, &pane.to_string())
                }),
                _ => unreachable!("one or three"),
            };
            // board 23: the client that asked for it (a menu, a key: DANEEL_CLIENT) hears where it went, or why not; not a shell that runs it, and
            // not with --out -, where the history goes to stdout (audit D3 L4). Told so, it prints nothing: what a run-shell prints goes over the
            // active pane in view mode (hand check D4: it took over an agent's pane).
            let mut done = done;
            if std::env::var_os("DANEEL_CLIENT").is_some()
                && a.out.as_deref() != Some("-")
                && let Ok(c) = load(a)
                && let Some(client) = daneel_client::own::whose(&c)
            {
                use daneel_client::toast::Kind;
                match &done {
                    Ok(o) => {
                        let file = o
                            .json
                            .get("data")
                            .and_then(|d| d.get("path"))
                            .and_then(Value::as_str)
                            .map(|p| {
                                std::path::Path::new(p)
                                    .file_name()
                                    .map_or(p.to_owned(), |f| f.to_string_lossy().into_owned())
                            });
                        let data = o.json.get("data");
                        let copied = data
                            .and_then(|d| d.get("clipboard"))
                            .and_then(Value::as_bool);
                        // the format that was used, export.format's too (audit: by --format alone, a configured md said "copied")
                        let md = data.and_then(|d| d.get("format")).and_then(Value::as_str)
                            == Some("md");
                        let said = match (file, copied) {
                            (Some(f), _) => Some((Kind::Result, format!("{f} · exported"))),
                            (None, Some(true)) => Some((
                                Kind::Result,
                                if md { "copied as Markdown" } else { "copied" }.to_owned(),
                            )),
                            // not on the clipboard: said as what did not work (audit)
                            (None, Some(false)) => Some((
                                Kind::Failure,
                                "in a tmux buffer only, not on the clipboard".to_owned(),
                            )),
                            (None, None) => None,
                        };
                        if let Some((kind, said)) = said {
                            daneel_client::own::tell(&c, &client, kind, "export", &said);
                        }
                        if let Ok(o) = &mut done {
                            o.text.clear();
                        }
                    }
                    Err(e) => daneel_client::own::tell(
                        &c,
                        &client,
                        Kind::Failure,
                        "export",
                        &format!("export failed · {}", e.message),
                    ),
                }
            }
            done
        }
        // A right click on a toast (board 23): for the client that clicked.
        #[cfg(feature = "client")]
        ["toast", "dismiss"] => {
            let c = load(a)?;
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let client = daneel_client::own::whose(&c)
                .ok_or_else(|| usage("no client: run it from tmux"))?;
            daneel_client::dismiss_toast(&c, &runtime, &client)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // The tab menu's "Mark seen": said as a toast to the client that chose it (board 23), or tmux's message.
        #[cfg(feature = "client")]
        ["seen", window] => {
            let c = load(a)?;
            let done = daneel_client::own::seen_tab(&c, window);
            if let Some(client) = daneel_client::own::whose(&c) {
                use daneel_client::toast::Kind;
                match &done {
                    Ok(name) => daneel_client::own::tell(
                        &c,
                        &client,
                        Kind::Result,
                        "seen",
                        &format!("{name} · seen"),
                    ),
                    Err(e) => {
                        daneel_client::own::tell(&c, &client, Kind::Failure, "seen", &e.message)
                    }
                }
            }
            // its own code: a refused login is not a wrong argument (audit)
            done?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        [verb @ ("snooze" | "unsnooze"), window] => {
            let c = load(a)?;
            let (name, server, pane) = daneel_client::own::tab_pane(&c, window).map_err(usage)?;
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let minutes = if *verb == "snooze" {
                c.snooze_minutes
            } else {
                0
            };
            if a.dry_run {
                would_check(&c, &runtime, &name, &server, pane, minutes > 0)?;
                return Ok(would_snooze(&[(&name, &server, pane)], minutes));
            }
            let done = daneel_client::snooze(&c, &runtime, &name, &server, pane, minutes);
            // From a tab's menu (run-shell has no terminal): said to the client that chose it.
            if let Some(client) = daneel_client::own::whose(&c) {
                use daneel_client::toast::Kind;
                let (kind, said) = match &done {
                    Ok(()) if minutes > 0 => (
                        Kind::Result,
                        format!("snoozed {minutes} m · off the queue, still shown"),
                    ),
                    Ok(()) => (Kind::Result, "back in the queue".to_owned()),
                    Err(e) => (Kind::Failure, e.message.clone()),
                };
                daneel_client::own::tell(&c, &client, kind, "snooze", &said);
            }
            done?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        [verb @ ("snooze" | "unsnooze"), name, server, pane] => {
            let c = load(a)?;
            let pane = pane_number(pane)?;
            server_id(server)?;
            // This machine's own too: the service watches it as any other.
            if !c.enabled_hosts().any(|h| h.name == *name) {
                return Err(usage(format!("no host {name:?} in the configuration")));
            }
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let minutes = if *verb == "snooze" {
                c.snooze_minutes
            } else {
                0
            };
            if a.dry_run {
                would_check(&c, &runtime, name, server, pane, minutes > 0)?;
                return Ok(would_snooze(&[(name, server, pane)], minutes));
            }
            let done = daneel_client::snooze(&c, &runtime, name, server, pane, minutes);
            // from a remote pill's menu (run-shell has no terminal): said to the client that chose it, as a tab's
            if std::env::var_os("DANEEL_CLIENT").is_some()
                && let Some(client) = daneel_client::own::whose(&c)
            {
                use daneel_client::toast::Kind;
                let (kind, said) = match &done {
                    Ok(()) if minutes > 0 => (
                        Kind::Result,
                        format!("snoozed {minutes} m · off the queue, still shown"),
                    ),
                    Ok(()) => (Kind::Result, "back in the queue".to_owned()),
                    Err(e) => (Kind::Failure, e.message.clone()),
                };
                daneel_client::own::tell(&c, &client, kind, "snooze", &said);
            }
            done?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Board 28, the counts menu's bulk items. From a menu: what came of it is said to the client.
        #[cfg(feature = "client")]
        ["seen"] if a.all => {
            use std::fmt::Write as _;
            let c = load(a)?;
            let here = daneel_client::own::seen_all(&c);
            // item 5: the other machines' too, from the service's answer, over the person's own ssh; without the service, this machine's,
            // and the toast says so
            let there = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))
                .and_then(|r| hosts_now(&c, &r))
                .map(|h| daneel_client::own::seen_there(&c, &h));
            let n = here.as_ref().map_or(0, |n| *n) + there.as_ref().map_or(0, |t| t.marked);
            let mut said = if n == 0 {
                "nothing is done".to_owned()
            } else {
                format!("{n} marked seen")
            };
            let mut failed = false;
            if let Ok(t) = &there
                && let Some(why) = &t.why
            {
                failed = true;
                let _ = write!(said, ", {} not: {why}", t.not);
            }
            if let Err(e) = &here {
                failed = true;
                let _ = write!(said, "; this machine: {e}");
            }
            if let Err(e) = &there {
                let _ = write!(said, " (other machines: {})", e.message);
            }
            let failed = failed || n == 0;
            if let Some(client) = daneel_client::own::whose(&c) {
                use daneel_client::toast::Kind;
                let kind = if failed { Kind::Failure } else { Kind::Result };
                daneel_client::own::tell(&c, &client, kind, "seen", &said);
            }
            if failed {
                return Err(Error::new(Code::Unknown, said));
            }
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        [verb @ ("snooze" | "unsnooze")] if a.all => {
            let c = load(a)?;
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))
                .map_err(|e| if a.dry_run { e } else { told(&c, verb, e) })?;
            let hosts = hosts_now(&c, &runtime)
                .map_err(|e| if a.dry_run { e } else { told(&c, verb, e) })?;
            let on = *verb == "snooze";
            let minutes = if on { c.snooze_minutes } else { 0 };
            let (mut n, mut lost, mut failed) = (0, 0, None);
            let mut would = Vec::new();
            // a pane of a session group is listed in each of its sessions: once here (audit: unsnooze --all said "1 done, 1 not")
            let mut seen: Vec<(&str, u32)> = Vec::new();
            // the hosts the counts menu counts: its label says how many (audit D4a)
            for h in hosts.iter().filter(|h| h.counts()) {
                let Some(s) = h.server else { continue };
                let server = format!("{}-{}", s.pid, s.start_time);
                for p in &h.panes {
                    let asks = matches!(p.state, Some(daneel_core::state::AgentState::Blocked(_)));
                    let Ok(pane) = u32::try_from(p.pane_id) else {
                        continue;
                    };
                    if !asks || (p.snoozed > 0) == on || seen.contains(&(&h.name[..], pane)) {
                        continue;
                    }
                    seen.push((&h.name, pane));
                    if a.dry_run {
                        would.push((h.name.clone(), server.clone(), pane));
                        continue;
                    }
                    match daneel_client::snooze(&c, &runtime, &h.name, &server, pane, minutes) {
                        Ok(()) => n += 1,
                        Err(e) => {
                            lost += 1;
                            failed = Some(e);
                        }
                    }
                }
            }
            if a.dry_run {
                let w: Vec<_> = would.iter().map(|(h, s, p)| (&h[..], &s[..], *p)).collect();
                return Ok(would_snooze(&w, minutes));
            }
            if let Some(client) = daneel_client::own::whose(&c) {
                use daneel_client::toast::Kind;
                let (kind, said) = match &failed {
                    Some(e) => (
                        Kind::Failure,
                        format!("{n} done, {lost} not: {}", e.message),
                    ),
                    None if on => (
                        Kind::Result,
                        format!("{n} snoozed {minutes} m · off the queue, still shown"),
                    ),
                    None => (Kind::Result, format!("{n} back in the queue")),
                };
                daneel_client::own::tell(&c, &client, kind, verb, &said);
            }
            failed.map_or(Ok(()), Err)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Board 27's "Rename (alias)…": what is shown for a host; TEXT empty, the name again. No TEXT: what is shown now, or, from tmux's
        // prompt (DANEEL_PROMPTED), what was typed there.
        #[cfg(feature = "client")]
        ["alias", host, text @ ..] if text.len() <= 1 => alias(a, host, text.first().copied()),
        // board 27's Hide from bar and Show in bar: this client's bar only (DANEEL_CLIENT, or the one this runs in), not saved
        #[cfg(feature = "client")]
        [verb @ ("hide" | "show"), host] => {
            let c = load(a)?;
            let name = host_named(&c, host).map_err(|e| told(&c, verb, e))?;
            if c.self_name.as_deref() == Some(name.as_str()) {
                return Err(told(
                    &c,
                    verb,
                    usage("this machine's own chip is always on the bar"),
                ));
            }
            daneel_client::own::hide(&c, &name, *verb == "hide")
                .map_err(|why| told(&c, verb, Error::new(Code::Unknown, why)))?;
            let said = if *verb == "hide" {
                "hidden from this bar"
            } else {
                "shown in this bar"
            };
            Ok(Output::ok(format!("{name} · {said}\n"), Value::Null))
        }
        // Board 46: a session on a host, as the dialog makes it; it starts a program on another machine, so --dry-run says what it would do
        #[cfg(feature = "client")]
        ["new", folder @ ..] if a.popup && !a.json && folder.len() <= 1 => {
            // the dialog asks for these itself (audit: they were taken and dropped)
            if a.name.is_some() || a.dry_run {
                return Err(usage(
                    "new --popup takes --on and a folder, not --name or --dry-run",
                ));
            }
            let c = load(a)?;
            daneel_client::lang::install(&c);
            let host = match &a.on {
                Some(h) => Some(host_named(&c, h)?),
                None => None,
            };
            daneel_tui::new_popup(
                &c,
                host.as_deref(),
                folder.first().copied().unwrap_or("~/"),
                runtime().as_deref(),
            )?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["new", folder, program] if !a.popup => new_session(a, folder, program),
        // Board 44's "What to do…" as the host chip menu opens it: the same, in a popup, with C and y.
        #[cfg(feature = "client")]
        ["fix", name] if a.popup && !a.json => {
            let c = load(a)?;
            let name = host_named(&c, name)?;
            let host = c
                .enabled_hosts()
                .find(|h| h.name == name)
                .ok_or_else(|| usage(format!("no host {name:?} in the configuration")))?;
            let opened = match a.from.as_deref() {
                Some("panel") => daneel_tui::FixOpened::Panel,
                Some(_) => daneel_tui::FixOpened::Tab,
                None => daneel_tui::FixOpened::Chip,
            };
            daneel_tui::fix_popup(&c, host, runtime().as_deref(), opened)?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Board 44's "What to do…": asks the host once and says what to do; changes nothing.
        #[cfg(feature = "client")]
        ["fix", name] => {
            let c = load(a)?;
            let name = host_named(&c, name)?;
            let host = c
                .enabled_hosts()
                .find(|h| h.name == name)
                .ok_or_else(|| usage(format!("no host {name:?} in the configuration")))?;
            let f = daneel_client::fix::fix(&c, host, runtime().as_deref());
            Ok(Output::ok(f.text(), f.to_json()))
        }
        // Board 27's "Connect now": the service tries that host at once.
        #[cfg(feature = "client")]
        ["connect", name] => {
            let c = load(a)?;
            let name = host_named(&c, name).map_err(|e| told(&c, "connect", e))?;
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))
                .map_err(|e| told(&c, "connect", e))?;
            let done = daneel_client::connect_now(&c, &runtime, &name);
            if let Some(client) = daneel_client::own::whose(&c) {
                use daneel_client::toast::Kind;
                let (kind, said) = match &done {
                    Ok(()) => (Kind::Host, format!("{name} · connecting now")),
                    Err(e) => (Kind::Failure, e.message.clone()),
                };
                daneel_client::own::tell(&c, &client, kind, "connect", &said);
            }
            done?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        // Board 28: a right-click on the bar opens the menu of what is under the pointer; `x` is the pointer's column.
        #[cfg(feature = "client")]
        ["menu", what @ ..] if !a.json => {
            let what_words = what;
            // F5 a: a bar menu is wanted even when the configuration does not load (the client is the one that clicked)
            let (c, unloaded) = if matches!(what, ["bar", _]) {
                match loaded(a) {
                    Ok(c) => (c, false),
                    Err(_) => (bare()?, true),
                }
            } else {
                (load(a)?, false)
            };
            daneel_client::install_bar_theme(&c);
            // the menus' words in ui.lang: started by tmux, so $TMUX names the server whose DANEEL_LANG it reads; with no configuration, the
            // locale's, as the other unloaded frames
            if unloaded {
                daneel_client::lang::install_unloaded();
            } else {
                daneel_client::lang::install(&c);
            }
            use daneel_client::menu::{At, What};
            let window = |w: &str| {
                w.strip_prefix('@').is_some_and(|d| {
                    !d.is_empty() && d.len() <= 10 && d.bytes().all(|b| b.is_ascii_digit())
                })
            };
            let (what, x) = match what {
                ["counts", x] => (What::Counts, *x),
                ["bar", x] if unloaded => (What::BarUnloaded, *x),
                ["bar", x] => (What::Bar, *x),
                ["host", h, x] => (What::Host(h), *x),
                ["export", w, x] if window(w) => (What::Export(w), *x),
                ["tab-host", w, x] if window(w) => (What::TabHost(w), *x),
                ["tab-new", w, x] if window(w) => (What::TabNew(w), *x),
                ["role", w, x] if window(w) => (What::Role(w, &[]), *x),
                ["role-at", h, server, pane, x]
                    if daneel_client::remote::server_ok(server) && pane.parse::<u32>().is_ok() =>
                {
                    (What::RoleAt(h, server, pane.parse().unwrap_or(0), &[]), *x)
                }
                // I as the press reads it: checked against what it reads back below (a stale one is no usage error)
                ["remote", _, x] => (What::RemoteBar(""), *x),
                ["remote-bar", h, x] => (What::RemoteBar(h), *x),
                _ => {
                    return Err(usage(
                        "menu counts X, menu bar X, menu host NAME|@N X, menu export @WINDOW X|W, menu tab-host @WINDOW X|W, menu tab-new @WINDOW W, menu role @WINDOW W, menu role-at HOST SERVER PANE X, menu remote I X or menu remote-bar NAME X",
                    ));
                }
            };
            let remote_id = match what_words {
                ["remote", id, _] => Some(*id),
                _ => None,
            };
            // W: at the tab (a submenu of the tab menu)
            let at = match (&what, x) {
                (What::Export(w) | What::TabHost(w) | What::TabNew(w) | What::Role(w, _), "W") => {
                    At::Tab(w)
                }
                _ if !x.is_empty() && x.len() <= 5 && x.bytes().all(|b| b.is_ascii_digit()) => {
                    At::Column(x)
                }
                _ => {
                    return Err(usage(
                        "X is the pointer's column (W: at the tab, for export, tab-host, tab-new and role)",
                    ));
                }
            };
            let client = std::env::var("DANEEL_CLIENT")
                .ok()
                .filter(|v| !v.is_empty())
                .ok_or_else(|| usage("the bar opens a menu: DANEEL_CLIENT names its client"))?;
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            // from here every failure is said to the client, which clicked and sees nothing else
            let tell = |e: &Error| {
                daneel_client::own::tell(
                    &c,
                    &client,
                    daneel_client::toast::Kind::Failure,
                    "menu",
                    &e.message,
                )
            };
            let program =
                std::env::current_exe().map_err(|e| Error::new(Code::Unknown, e.to_string()))?;
            let named;
            let rmt;
            let held;
            let what = match (what, remote_id) {
                // the holders as the running service has them: its answer is what the items say
                (What::Role(w, _), _) => {
                    held = daneel_client::role_list_now(&c, &runtime).inspect_err(tell)?;
                    What::Role(w, &held)
                }
                (What::RoleAt(h, server, pane, _), _) => {
                    named = host_named(&c, h).inspect_err(tell)?;
                    held = daneel_client::role_list_now(&c, &runtime).inspect_err(tell)?;
                    What::RoleAt(&named, server, pane, &held)
                }
                (What::Host(h), _) => {
                    named = host_named(&c, h).inspect_err(tell)?;
                    What::Host(&named)
                }
                // a remote pill (bar.nix rightRelease): its record read back and checked as `bar open` does; a stale I is said, and is no usage
                // error (tests/menus.rs runs every command of the configuration and refuses exit 2)
                (_, Some(id)) => {
                    use daneel_client::remote;
                    let gone = |m: &str| Error::new(Code::PaneGone, m);
                    rmt = remote::read(&c).map_err(gone).inspect_err(tell)?;
                    let r = remote::find(&rmt, id, &remote::hosts(&c))
                        .map_err(gone)
                        .inspect_err(tell)?;
                    // one the client has chosen: the selection's menu, as a chosen tab's (bar_menu.rs)
                    let key = remote::key(&r);
                    if daneel_client::select::chosen_remote(&client).is_ok_and(|k| k.contains(&key))
                    {
                        let opened = daneel_client::bar_menu::open_remote(
                            &c,
                            &client,
                            x,
                            &program.to_string_lossy(),
                            Some(&runtime),
                        );
                        if let Err(e) = &opened {
                            tell(e);
                        }
                        opened?;
                        return Ok(Output::ok(String::new(), Value::Null));
                    }
                    What::Remote(r)
                }
                (What::RemoteBar(h), None) => {
                    named = host_named(&c, h).inspect_err(tell)?;
                    What::RemoteBar(&named)
                }
                (w, None) => w,
            };
            let shown = |hosts: &[daneel_client::panel::HostPanes]| {
                daneel_client::menu::open(&c, hosts, what, &client, at, &program.to_string_lossy())
                    .map_err(|e| Error::new(Code::Unknown, e))
            };
            let opened = if unloaded {
                shown(&[])
            } else {
                hosts_now(&c, &runtime).and_then(|h| shown(&h))
            };
            if let Err(e) = &opened {
                tell(e);
            }
            opened?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "client")]
        ["window"] => window(a),
        #[cfg(feature = "client")]
        ["terminal", "check"] => terminal_check(a),
        #[cfg(feature = "client")]
        ["open", name, server, pane] => {
            let c = load(a)?;
            let pane = pane_number(pane)?;
            server_id(server)?;
            let open = if a.read_only {
                daneel_client::own::look
            } else {
                daneel_client::own::join
            };
            open(&c, host(&c, name)?, server, pane.into())
                .map_err(|e| Error::new(Code::Unknown, e))?;
            Ok(Output::ok(String::new(), Value::Null))
        }
        #[cfg(feature = "testkit")]
        ["testkit"] => Ok(Output::ok(
            String::new(),
            Value::object([("testkit", Value::Bool(true))]),
        )),
        [
            "version" | "--version" | "help" | "--help" | "-h" | "actions" | "errors",
            ..,
        ]
        | ["config", ..] => Err(usage("wrong arguments; try `daneel help`")),
        #[cfg(feature = "client")]
        [
            "doctor" | "ls" | "status" | "client" | "panel" | "open" | "view" | "peek" | "rename"
            | "close-view" | "view-mode" | "next" | "back" | "palette" | "export" | "snooze"
            | "unsnooze" | "seen" | "toast" | "menu" | "connect" | "alias" | "hide" | "show"
            | "fix" | "new" | "keys" | "theme" | "window" | "terminal" | "wait",
            ..,
        ] => Err(usage("wrong arguments; try `daneel help`")),
        [w, ..] => Err(Error::new(
            Code::UnknownCommand,
            format!("unknown command {w:?}; try `daneel help`"),
        )),
    }
}

/// `daneel keys apply [--load]`. A configuration that does not load changes nothing bound, but a new server gets the default keys, so that
/// prefix g opens the panel that says what is wrong; the error is the command's all the same.
#[cfg(feature = "client")]
fn keys_apply(a: &Args) -> Result<Output, Error> {
    use daneel_client::prefix_keys;
    // no file at all is every default
    let c = match loaded(a) {
        Err(e) if e.code == Code::ConfigMissing => bare(),
        c => c,
    };
    let bare = bare()?;
    let socket = prefix_keys::server(c.as_ref().unwrap_or(&bare), a.load)
        .ok_or_else(|| Error::new(Code::TmuxDown, "no tmux server is running here"))?;
    // the bar's line runs in if-shell, which holds the configuration's load until it ends (nix/tmux/bar.nix bounds it at 1 s as well)
    let deadline = std::time::Duration::from_millis(if a.load { 900 } else { 5000 });
    let done = prefix_keys::apply(
        c.as_ref().ok(),
        &socket,
        runtime().as_deref(),
        a.load,
        deadline,
    )?;
    if done.outcome == prefix_keys::Outcome::NoServer {
        return Err(Error::new(Code::TmuxDown, "no tmux server answered"));
    }
    c?;
    Ok(Output::ok(done.text, done.json))
}

#[cfg(feature = "client")]
fn window(a: &Args) -> Result<Output, Error> {
    use daneel_client::window::{Opened, open};
    let c = load(a)?;
    Ok(match open(&c)? {
        Opened::Started(terminal) => Output::ok(
            String::new(),
            Value::object([
                ("opened", Value::Bool(true)),
                ("terminal", Value::from(terminal.as_str())),
                ("session", Value::from(c.open.window_session.as_str())),
            ]),
        ),
        Opened::ByHand(hint) => {
            let data = Value::object([
                ("opened", Value::Bool(false)),
                ("hint", Value::from(hint.as_str())),
            ]);
            Output::ok(hint, data)
        }
    })
}

/// `daneel terminal check`, and with `--inner` the popup's program, which needs no configuration.
#[cfg(feature = "client")]
fn terminal_check(a: &Args) -> Result<Output, Error> {
    use daneel_client::terminal::{Answer, check, inner};
    use daneel_client::window::MOUSE_MAPS;
    let timeout = a.timeout.unwrap_or(30);
    if let Some(file) = &a.inner {
        inner(file, timeout)?;
        return Ok(Output::ok(String::new(), Value::Null));
    }
    let (answer, last) = check(&load(a)?, timeout)?;
    let terminal = last.map(|l| l.terminal());
    let said = terminal.as_deref().unwrap_or("this terminal");
    let text = match answer {
        Answer::Reached => format!("reached: Shift+click reaches tmux in {said}\n"),
        Answer::NotReached => format!(
            "not_reached: no Shift+click came through from {said}. Use Daneel's own window (daneel window), or add to kitty.conf:\n  {}\n",
            MOUSE_MAPS.join("\n  ")
        ),
        Answer::Cancelled => "cancelled\n".to_owned(),
        Answer::NoClient => "no_client: run it in a client of this machine's tmux\n".to_owned(),
    };
    let hint = if answer == Answer::NotReached {
        Value::Array(MOUSE_MAPS.iter().map(|m| Value::from(*m)).collect())
    } else {
        Value::Null
    };
    let data = Value::object([
        ("result", Value::from(answer.word())),
        (
            "terminal",
            terminal.as_deref().map_or(Value::Null, Value::from),
        ),
        ("hint", hint),
    ]);
    Ok(Output::ok(text, data))
}

/// `daneel select …`: the tabs a client has chosen on the bar, in the tmux it runs in (nix/tmux/select.nix).
#[cfg(feature = "client")]
fn select(a: &Args, words: &[&str]) -> Result<Output, Error> {
    use daneel_client::select::{self, How};
    let done = || Output::ok(String::new(), Value::Null);
    match *words {
        [how @ ("one" | "range"), client, session, range, window] => {
            let how = if how == "one" { How::One } else { How::Range };
            // another machine's session: its record is taken only for a machine of the configuration (remote.rs `find`)
            let c = if range.starts_with('o') {
                Some(load(a)?)
            } else {
                None
            };
            let hosts = c
                .as_ref()
                .map(daneel_client::remote::hosts)
                .unwrap_or_default();
            select::clicked(how, client, session, range, window, &hosts).map(|()| done())
        }
        ["ls", client, session] => {
            let ids = select::chosen(client, session)?;
            let text = ids.iter().map(|id| format!("{id}\n")).collect();
            let ids = Value::Array(ids.into_iter().map(Value::Str).collect());
            Ok(Output::ok(
                text,
                Value::Object(vec![("ids".to_owned(), ids)]),
            ))
        }
        ["clear", client] => select::clear(client).map(|()| done()),
        _ => Err(usage("wrong arguments; try `daneel help`")),
    }
}

/// `daneel bar-menu …`: the right-click menus of the bar over tabs and groups, and what their items run. A failure is said to the client, which
/// clicked and sees nothing else.
#[cfg(feature = "client")]
fn bar_menu(a: &Args, words: &[&str]) -> Result<Output, Error> {
    use daneel_client::bar_menu as menus;
    // a tab's Close… and Restart… are tmux's own Kill and Respawn made careful: they work with no configuration, or a broken one
    let c = match words.first() {
        Some(&("ask-tab" | "ask-long" | "close" | "restart")) => loaded(a).or_else(|_| bare())?,
        _ => load(a)?,
    };
    daneel_client::install_bar_theme(&c);
    daneel_client::lang::install(&c);
    let var = |k| {
        std::env::var(k)
            .ok()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| usage("the bar's menus run this: DANEEL_CLIENT names their client"))
    };
    let client = var("DANEEL_CLIENT")?;
    let program = || {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|e| Error::new(Code::Unknown, e.to_string()))
    };
    let rt = runtime();
    let done = match *words {
        // a machine's block's name (bar_layout MACHINE): no group, so the bar's own menu, as a remote machine's block's name gives; the whole
        // block in a larger selection: the selection's, below
        ["group", session, on, x] if menus::bar_menu_of_block(&c, &client, session, on) => {
            let runtime = runtime()
                .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
            let at = daneel_client::menu::At::Column(x);
            hosts_now(&c, &runtime).and_then(|h| {
                daneel_client::menu::open(
                    &c,
                    &h,
                    daneel_client::menu::What::Bar,
                    &client,
                    at,
                    &program()?,
                )
                .map_err(|e| Error::new(Code::Unknown, e))
            })
        }
        [what @ ("tabs" | "group"), session, on, x] => menus::open(
            &c,
            &client,
            session,
            what,
            on,
            x,
            &program()?,
            runtime().as_deref(),
        ),
        ["add-menu", session, x, ref windows @ ..] => menus::open_add(
            &c,
            &client,
            session,
            x,
            windows,
            &program()?,
            runtime().as_deref(),
        ),
        // other machines' sessions among the windows by their keys (bar_menu/far.rs): one toast says what came of all
        ["add", member, ref windows @ ..] => {
            menus::add(&c, &client, runtime().as_deref(), member, windows)
        }
        ["out", ref windows @ ..] => menus::out(&c, &client, runtime().as_deref(), windows),
        // a remote pill's drop (drag.nix farDrop): I, and `gN` or `none`
        ["far-drop", session, id, target] => {
            menus::far_drop(&c, &client, runtime().as_deref(), session, id, target)
        }
        ["named", ref windows @ ..] => menus::named(
            &c,
            &client,
            runtime().as_deref(),
            &var("DANEEL_PROMPTED")?,
            windows,
        ),
        ["end"] => daneel_client::select::clear(&client),
        ["select", session, member] => menus::select(&c, &client, session, member),
        ["colours", session, x, member] => {
            menus::open_colours(&c, &client, session, x, member, &program()?)
        }
        ["colour", member, slot] => menus::colour(&c, member, slot),
        ["fold", member] => menus::fold(&c, &[member], true),
        ["unfold", member] => menus::fold(&c, &[member], false),
        ["fold-each", ref members @ ..] => menus::fold(&c, members, true),
        ["renamed", ref windows @ ..] => menus::renamed(
            &c,
            &client,
            runtime().as_deref(),
            &var("DANEEL_PROMPTED")?,
            windows,
        ),
        // a group's Take out on its name's menu where other machines have tabs in it too (bar_menu/far.rs `everywhere`)
        ["out-group", name] => menus::out_group(&c, &client, runtime().as_deref(), name),
        ["rename", member] => menus::open_rename(&c, &client, member, &program()?),
        // in the popup that `rename` opens
        ["rename-group", member] => {
            daneel_tui::rename_group(&c, &client, runtime().as_deref(), member)
        }
        ["swap", one, other] => daneel_client::group::swap(&c, one, other),
        ["seen", ref windows @ ..] => menus::seen(&c, &client, windows),
        // what came of it is said to the client, as a tab's Snooze and Export say theirs
        [verb @ ("snooze" | "export"), ref rest @ ..] => {
            let said = match (verb, rest) {
                ("snooze", windows) => runtime()
                    .ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))
                    .and_then(|r| menus::snooze(&c, &r, windows)),
                (_, [format, windows @ ..]) => menus::export(&c, format, windows),
                _ => Err(usage("bar-menu export txt|md|ansi WINDOW…")),
            };
            said.map(|said| {
                let kind = daneel_client::toast::Kind::Result;
                daneel_client::own::tell(&c, &client, kind, verb, &said);
            })
        }
        ["side", ref windows @ ..] => menus::side(&c, &client, windows).map(|said| {
            let kind = daneel_client::toast::Kind::Result;
            daneel_client::own::tell(&c, &client, kind, "side", &said);
        }),
        ["export-far", x, key] => menus::open_export_far(&c, &client, x, key, &program()?),
        ["export-menu", session, x, ref windows @ ..] => {
            menus::open_export(&c, &client, session, x, windows, &program()?)
        }
        ["ask", what, session, x] => {
            let of = menus::close::Of::Chosen;
            let far = far_ask(&c, rt.as_deref(), what)?;
            menus::close::open_ask(&c, &client, what, session, x, of, &program()?, far)
        }
        ["ask", what, session, x, member] => {
            let of = menus::close::Of::Group(member);
            let far = far_ask(&c, rt.as_deref(), what)?;
            menus::close::open_ask(&c, &client, what, session, x, of, &program()?, far)
        }
        ["ask-tab", what, session, window] => {
            let of = menus::close::Of::Tab(window);
            let far = far_ask(&c, rt.as_deref(), what)?;
            menus::close::open_ask(&c, &client, what, session, "C", of, &program()?, far)
        }
        // a remote pill's Close…, over its session there (`=`: the client's session, for the question's own tabs' reading)
        ["ask-far", what @ "close", session, x, key] => {
            let own;
            let session = if session == "=" {
                own = daneel_client::bar_menu::client_session(&c, &client)?;
                own.as_str()
            } else {
                session
            };
            let of = menus::close::Of::Far(key);
            let far = far_ask(&c, rt.as_deref(), what)?;
            menus::close::open_ask(&c, &client, what, session, x, of, &program()?, far)
        }
        // the question too long for tmux's menu, in the popup that `ask` opens: its yes runs what the menu's yes would
        [
            "ask-long",
            what,
            session,
            mode @ ("mouse" | "keys" | "door"),
            reach @ ("far" | "here"),
            ref of @ ..,
        ] => {
            use daneel_tui::question::{Answer, Mode};
            let of = match of {
                [] => menus::close::Of::Chosen,
                ["group", member] => menus::close::Of::Group(member),
                ["tab", window] => menus::close::Of::Tab(window),
                ["name", name] => menus::close::Of::Named(name),
                ["ids", list] => menus::close::Of::Ids(list),
                ["far", key] => menus::close::Of::Far(key),
                _ => {
                    return Err(usage(
                        "bar-menu ask-long WHAT SESSION mouse|keys|door far|here [group|tab @WINDOW|name NAME|ids @N,@N|far KEY]",
                    ));
                }
            };
            // the question that opened this popup was a person's, or far lines are left out (`here`); the popup's own place says nothing
            let far = menus::close::Far {
                runtime: rt.as_deref(),
                person: reach == "far",
                not: daneel_client::far_close::NOT_PERSON,
            };
            let mode = match mode {
                "door" => Mode::Door,
                m => Mode::Menu {
                    clicks: m == "mouse",
                },
            };
            let program = program()?;
            let got = menus::close::long(&c, &client, what, session, of, &program, far);
            // the door's popup has no -E and is closed only by close_door: with nothing to ask (the group emptied meanwhile, tmux not
            // answering) it would stay dead until a key, which it would eat (audit)
            if matches!(mode, Mode::Door) && !matches!(got, Ok(Some(_))) {
                menus::close::close_door(&c, &client);
            }
            match got? {
                None => Ok(()),
                Some(long) => {
                    let answered = daneel_tui::question::ask(&long.menu, mode);
                    let done = match answered {
                        Ok(Answer::Yes) => {
                            // a group's question is over the tabs it listed, the group being what its name says now
                            match of {
                                menus::close::Of::Named(name) => {
                                    menus::close::still_group(&c, session, name, &long.listed)
                                }
                                _ => Ok(()),
                            }
                            .and_then(|()| {
                                menus::close::answer_yes(&c, &client, &program, &long.words)
                            })
                        }
                        Ok(Answer::Keep) => Ok(()),
                        Err(e) => Err(e),
                    };
                    // its popup has no -E: taking it away ends this program, so it comes last, after the failure is said
                    if mode == Mode::Door {
                        if let Err(e) = &done {
                            let kind = daneel_client::toast::Kind::Failure;
                            daneel_client::own::tell(&c, &client, kind, "group", &e.message);
                        }
                        menus::close::close_door(&c, &client);
                    }
                    done
                }
            }
        }
        [what @ ("close" | "restart"), session, server, ref tabs @ ..] => {
            menus::close::act(&c, &client, what, session, server, tabs, rt.as_deref())
        }
        // the question's No
        ["keep"] => Ok(()),
        _ => {
            return Err(usage(
                "wrong arguments; `daneel bar-menu` is run by the bar's menus",
            ));
        }
    };
    if let Err(e) = &done {
        let kind = daneel_client::toast::Kind::Failure;
        daneel_client::own::tell(&c, &client, kind, "group", &e.message);
    }
    done.map(|()| Output::ok(String::new(), Value::Null))
}

/// What a Close question may know of other machines: the service's listing, and whether who asks is a person (the service's
/// `place`); asked only where another machine is configured.
#[cfg(feature = "client")]
fn far_ask<'a>(
    c: &daneel_core::config::Config,
    rt: Option<&'a std::path::Path>,
    what: &str,
) -> Result<daneel_client::bar_menu::close::Far<'a>, Error> {
    let far = daneel_client::bar_menu::close::Far {
        runtime: rt,
        person: false,
        not: daneel_client::far_close::NOT_PERSON,
    };
    // Restart… and a configuration of this machine alone ask no far line: no call to the service (audit NIT)
    if what != "close" || !c.enabled_hosts().any(|h| !h.local) {
        return Ok(far);
    }
    Ok(
        match daneel_client::far_close::person(c, rt, daneel_client::far_close::caller()?) {
            Ok(person) => daneel_client::bar_menu::close::Far { person, ..far },
            Err(not) => daneel_client::bar_menu::close::Far { not, ..far },
        },
    )
}

/// `daneel group …`: the tabs' groups on this machine's tmux, and each group's colour and fold on this desktop.
#[cfg(feature = "client")]
fn group(a: &Args, words: &[&str]) -> Result<Output, Error> {
    use daneel_client::group;
    let done = || Output::ok(String::new(), Value::Null);
    match *words {
        // the caller's client's selection, other machines' chosen sessions too, as the selection menu's Put in group and Take out
        ["set", name] if a.select => {
            let d = daneel_client::bar_menu::door::regroup(
                &load(a)?,
                runtime().as_deref(),
                Some(name),
            )?;
            Ok(Output::ok(d.text, d.data))
        }
        ["clear"] if a.select => {
            let d = daneel_client::bar_menu::door::regroup(&load(a)?, runtime().as_deref(), None)?;
            Ok(Output::ok(d.text, d.data))
        }
        ["set", name, ref windows @ ..] => group::set(&load(a)?, name, windows).map(|()| done()),
        ["clear", ref windows @ ..] => group::clear(&load(a)?, windows).map(|()| done()),
        ["rename", old, new] => group::rename_named(&load(a)?, old, new).map(|()| done()),
        ["swap", one, other] => group::swap(&load(a)?, one, other).map(|()| done()),
        ["colour", name, slot] => group::colour(&load(a)?, name, slot).map(|()| done()),
        ["fold", name] => group::fold(&load(a)?, name, true).map(|()| done()),
        ["unfold", name] => group::fold(&load(a)?, name, false).map(|()| done()),
        ["fold-at", ordinal, session] => {
            group::fold_at(&load(a)?, ordinal, session).map(|()| done())
        }
        // the drag's release runs it with DANEEL_CLIENT (drag.nix groupDrop): a refusal (a machine's block) is said there as a toast
        ["drop", window, session, target] => {
            let c = load(a)?;
            let on = target.trim_start_matches('=');
            match std::env::var("DANEEL_CLIENT") {
                Ok(client) if !client.is_empty() && on.starts_with('@') => {
                    if let Some(host) = group::machine_block(&c, on) {
                        // a tab that stands in that block already stays, without words
                        if group::in_block_of(&c, on, &[window]) {
                            return Ok(done());
                        }
                        let why = group::no_group_block(&host);
                        let kind = daneel_client::toast::Kind::Hint;
                        daneel_client::own::tell(&c, &client, kind, "group", &why.message);
                        return Ok(done());
                    }
                }
                _ => {}
            }
            group::drop_at(&c, window, session, target).map(|()| done())
        }
        ["drop-chosen", client, session, window, place, target] => {
            group::drop_chosen(&load(a)?, client, session, window, place, target).map(|()| done())
        }
        // the panel's chosen tabs: the same door, over tabs by number (`@N`) of the tmux server of that pid, in any session for seen, snooze
        // and export, in one for close and restart, which ask on the caller's client. With DANEEL_TOLD (own.rs ask_later: run-shell, whose
        // output nobody reads) a refusal is told on DANEEL_CLIENT's client as a toast, and the exit is 0
        [
            "windows",
            verb @ ("close" | "restart" | "seen" | "snooze" | "export"),
            server,
            ref windows @ ..,
        ] => {
            use daneel_client::bar_menu::door;
            let c = load(a)?;
            let told = std::env::var_os("DANEEL_TOLD").is_some();
            let tell = |e: Error| match std::env::var("DANEEL_CLIENT") {
                Ok(client) if told => {
                    let kind = daneel_client::toast::Kind::Failure;
                    daneel_client::own::tell(&c, &client, kind, "group", &e.message);
                    Ok(Output::ok(String::new(), Value::Null))
                }
                _ => Err(e),
            };
            let format = a
                .format
                .as_deref()
                .or(Some(c.open.export_format.as_str()))
                .and_then(daneel_client::export::Format::parse)
                .unwrap_or(daneel_client::export::Format::Txt);
            let act = door::Act::of(verb, format).ok_or_else(|| usage("not a verb"))?;
            let ids: Option<Vec<u32>> = windows
                .iter()
                .map(|w| w.strip_prefix('@').and_then(|n| n.parse().ok()))
                .collect::<Option<_>>()
                .filter(|ids: &Vec<u32>| !ids.is_empty());
            let (Some(ids), Ok(server)) = (ids, server.parse::<i64>()) else {
                return Err(usage(format!(
                    "group windows {verb} PID @N…: the tmux server's pid, then its tabs"
                )));
            };
            let program = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|e| Error::new(Code::Unknown, e.to_string()))?;
            let over = door::Over::Windows(&ids, server);
            match door::run(&c, runtime().as_deref(), act, over, &program) {
                Ok(d) => Ok(Output::ok(d.text, d.data)),
                Err(e) => tell(e),
            }
        }
        [
            verb @ ("close" | "restart" | "seen" | "snooze" | "export" | "side"),
            ref name @ ..,
        ] => {
            use daneel_client::bar_menu::door;
            let c = load(a)?;
            let format = a
                .format
                .as_deref()
                .or(Some(c.open.export_format.as_str()))
                .and_then(daneel_client::export::Format::parse)
                .unwrap_or(daneel_client::export::Format::Txt);
            let act = door::Act::of(verb, format).ok_or_else(|| usage("not a verb"))?;
            let over = match (name, a.select) {
                ([name], false) => door::Over::Group(name),
                ([], true) => door::Over::Chosen,
                _ => {
                    return Err(usage(format!(
                        "group {verb} NAME, or group {verb} --select"
                    )));
                }
            };
            let program = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|e| Error::new(Code::Unknown, e.to_string()))?;
            let d = door::run(&c, runtime().as_deref(), act, over, &program)?;
            Ok(Output::ok(d.text, d.data))
        }
        ["ls"] => {
            let l = group::list(&load(a)?, runtime().as_deref())?;
            if let Some(n) = l.notice {
                // Nothing is left to report a failure to.
                let _ = writeln!(std::io::stderr(), "daneel: {n}");
            }
            Ok(Output::ok(l.text, l.data))
        }
        _ => Err(usage("wrong arguments; try `daneel help`")),
    }
}

/// `daneel new --on HOST FOLDER PROGRAM [--name NAME] [--dry-run]`: a window on that host's tmux, in FOLDER, running PROGRAM. NAME: the
/// folder's name, made unique there with -2, -3 (a taken name is refused before anything is made, so asking again is safe).
#[cfg(feature = "client")]
fn new_session(a: &Args, folder: &str, program: &str) -> Result<Output, Error> {
    use daneel_client::new as made;
    let c = load(a)?;
    let on =
        a.on.as_deref()
            .ok_or_else(|| usage("new needs --on HOST"))?;
    let name = host_named(&c, on)?;
    let host = c
        .enabled_hosts()
        .find(|h| h.name == name)
        .ok_or_else(|| usage(format!("no host {name:?} in the configuration")))?;
    let plan = |n: &str| {
        Value::object([
            ("host", Value::from(host.name.as_str())),
            ("folder", Value::from(folder)),
            ("program", Value::from(program)),
            ("name", Value::from(n)),
        ])
    };
    if a.dry_run {
        // hand check f7200f5: the same checks as the real run, on the host (new-check), nothing made
        let (n, checked) = made::dry(&c, host, folder, program, a.name.as_deref())?;
        let (how, word) = match checked {
            made::Checked::Host => (
                format!(
                    "checked on {}: the folder, the home, the program; a name taken is said when it is made",
                    host.name
                ),
                "host",
            ),
            made::Checked::Arguments => (
                format!(
                    "only the arguments were checked: {}'s agent is older, or this login is the service's key",
                    host.name
                ),
                "arguments",
            ),
        };
        let text = format!(
            "would start {program} in {folder} on {} as {n} (not done: --dry-run) · {how}\n",
            host.name
        );
        let mut data = plan(&n);
        if let Value::Object(f) = &mut data {
            f.push(("checked".to_owned(), Value::from(word)));
        }
        return Ok(Output::ok(text, data));
    }
    let (n, m) = made::create(
        &c,
        host,
        folder,
        program,
        a.name.as_deref(),
        runtime().as_deref(),
    )?;
    let mut data = plan(&n);
    if let Value::Object(f) = &mut data {
        f.extend([
            ("server".to_owned(), Value::from(m.server.as_str())),
            ("window".to_owned(), Value::from(m.window.as_str())),
            ("index".to_owned(), Value::Int(i64::from(m.index))),
            ("pane".to_owned(), Value::Int(m.pane)),
        ]);
    }
    Ok(Output::ok(
        format!("{n} · created on {}\n", host.name),
        data,
    ))
}

/// SERVER as `ls` gives it: PID-START.
#[cfg(feature = "client")]
fn server_id(server: &str) -> Result<(), Error> {
    let digits = |s: &str| !s.is_empty() && s.len() <= 20 && s.bytes().all(|b| b.is_ascii_digit());
    match server.split_once('-') {
        Some((p, s)) if digits(p) && digits(s) => Ok(()),
        _ => Err(usage("SERVER is PID-START")),
    }
}

#[cfg(feature = "client")]
fn export(a: &Args, name: &str, server: &str, pane: &str) -> Result<Output, Error> {
    use daneel_client::export::{self, Format};
    let c = load(a)?;
    let pane = pane_number(pane)?;
    server_id(server)?;
    let found = c.enabled_hosts().find(|h| h.name == name);
    let found = found.ok_or_else(|| usage(format!("no host {name:?} in the configuration")))?;
    // export.format and privacy.redact_export; --format and --no-redact once.
    let format = a
        .format
        .as_deref()
        .or(Some(c.open.export_format.as_str()))
        .and_then(Format::parse)
        .unwrap_or(Format::Txt);
    let redact = c.open.redact_export && !a.no_redact;
    let data = |e: &export::Exported| -> Vec<(String, Value)> {
        let kinds = Value::Object(
            e.redactions
                .0
                .iter()
                .map(|(k, n)| ((*k).to_owned(), Value::Int(*n as i64)))
                .collect(),
        );
        vec![
            ("lines".into(), Value::Int(e.lines as i64)),
            ("bytes".into(), Value::Int(e.bytes.len() as i64)),
            ("redactions".into(), kinds),
            ("cut".into(), Value::Bool(e.cut)),
        ]
    };
    if a.copy {
        // the newest COPY_MAX: tmux passes it on as one OSC 52 (export.rs)
        let e = export::pane_of(
            &c,
            found,
            server,
            pane,
            format,
            redact,
            export::COPY_MAX,
            &export::stamp(),
        )?;
        let clipboard = daneel_client::own::copy_long(&c, &e.bytes)
            .map_err(|m| Error::new(Code::Unknown, m))?;
        let mut d = data(&e);
        d.insert(0, ("clipboard".into(), Value::Bool(clipboard)));
        d.push(("format".into(), Value::from(format.ext().to_owned())));
        let said = if clipboard {
            "copied"
        } else {
            "in a tmux buffer only, no client to copy it to"
        };
        return Ok(Output::ok(
            format!("{said} ({})\n", e.summary()),
            Value::Object(d),
        ));
    }
    let (path, e) = match a.out.as_deref() {
        None => export::save(&c, found, server, pane, format, redact)?,
        Some(out) => {
            let e = export::pane_of(
                &c,
                found,
                server,
                pane,
                format,
                redact,
                export::MAX,
                &export::stamp(),
            )?;
            if out == "-" {
                // With --json the envelope is all there is on stdout: the history goes inside it.
                // One copy of the text, in whichever of the two is printed.
                let text = String::from_utf8_lossy(&e.bytes).into_owned();
                if a.json {
                    let mut d = data(&e);
                    d.push(("text".into(), Value::from(text)));
                    return Ok(Output::ok(String::new(), Value::Object(d)));
                }
                let _ =
                    std::io::stderr().write_all(format!("daneel: {}\n", e.summary()).as_bytes());
                return Ok(Output::ok(text, Value::Null));
            }
            let f = PathBuf::from(out);
            export::write_at(&f, &e.bytes)?;
            (f, e)
        }
    };
    let mut d = data(&e);
    d.insert(0, ("path".into(), Value::from(path.display().to_string())));
    Ok(Output::ok(
        format!("{} ({})\n", path.display(), e.summary()),
        Value::Object(d),
    ))
}

/// The paste: `daneel paste NAME SERVER PANE` with the text on stdin: on this machine by its own tmux call, on another over the person's own
/// login. Pasted, it is in the agent's prompt and not sent; refused, nothing was pasted (`not_pasted`, and why).
#[cfg(feature = "client")]
fn paste(a: &Args, name: &str, server: &str, pane: &str) -> Result<Output, Error> {
    let c = load(a)?;
    let h = any_host(&c, name)?;
    let pane: u32 = pane
        .strip_prefix('%')
        .unwrap_or(pane)
        .parse()
        .map_err(|_| usage("PANE is a pane's number"))?;
    let text = stdin_text(
        "the text is longer than 16 KiB: it goes as a file",
        "the text on stdin is not UTF-8",
    )?;
    let got = daneel_client::own::paste_to(&c, h, server, pane, &text)?;
    if got == daneel_proto::Pasted::Pasted {
        let v = Value::Object(vec![("result".to_owned(), Value::Str(got.word().into()))]);
        return Ok(Output::ok(got.says().to_owned(), v));
    }
    Err(Error::new(
        Code::NotPasted,
        format!("{} ({})", got.says(), got.word()),
    ))
}

/// `daneel send-file [--no-paste] NAME SERVER PANE -- FILE`: the file to that machine (the agent's `put`, over the person's own login), and
/// where it is there, once its agent said so; on this machine nothing is copied, its real path is the answer. Then that path alone goes into
/// the pane's prompt by `paste`, with all of paste's checks, and is never sent (no Enter). A paste refused leaves the file there, and the
/// message says where. `--no-paste`, with or without SERVER PANE: only sent.
#[cfg(feature = "client")]
fn send_file(a: &Args, name: &str, at: Option<(&str, &str)>, file: &str) -> Result<Output, Error> {
    let at = if a.no_paste {
        None
    } else {
        Some(at.ok_or_else(|| {
        usage("send-file NAME SERVER PANE -- FILE sends it and pastes its path there; with --no-paste, NAME -- FILE only sends it")
    })?)
    };
    // both checked before anything is sent: a typo would leave the file there and then fail (audit)
    let pane = match at {
        Some((server, pane)) => {
            server_id(server)?;
            Some(pane_number(pane)?)
        }
        None => None,
    };
    let c = load(a)?;
    let h = any_host(&c, name)?;
    let (path, size) = if h.local {
        let real = std::fs::canonicalize(file)
            .map_err(|e| usage(format!("{file} cannot be read: {e}")))?;
        let m = std::fs::metadata(&real).map_err(|e| usage(format!("{file}: {e}")))?;
        if !m.is_file() {
            return Err(usage(format!("{file} is not a file: only a file is sent")));
        }
        let real = real
            .into_os_string()
            .into_string()
            .map_err(|_| usage("its path is not UTF-8"))?;
        // printed, and later pasted: a name with a control or format character would reach the terminal raw (audit)
        daneel_proto::paste_text_ok(&real)
            .map_err(|_| usage("its path has a character that cannot be shown or pasted"))?;
        (real, m.len())
    } else {
        let sent = daneel_client::own::send_file(
            &c,
            h,
            std::path::Path::new(file),
            |_, _| {},
            &std::sync::atomic::AtomicBool::new(false),
            None,
        )?;
        (sent.path, sent.size)
    };
    let mut v = vec![
        ("path".to_owned(), Value::Str(path.clone())),
        ("size".to_owned(), Value::Int(size as i64)),
    ];
    if let (Some((server, _)), Some(pane)) = (at, pane) {
        // the paste's own error, its help kept, with where the file is in front; a timeout's words say it may still be pasted, so no
        // "not pasted" before them (audit)
        let got = daneel_client::own::paste_to(&c, h, server, pane, &path).map_err(|mut e| {
            e.message = if e.code == Code::HostTimeout {
                format!("there: {path} · {}", e.message)
            } else {
                format!("there: {path} · not pasted: {}", e.message)
            };
            e
        })?;
        if got != daneel_proto::Pasted::Pasted {
            return Err(Error::new(
                Code::NotPasted,
                format!("there: {path} · {} ({})", got.says(), got.word()),
            ));
        }
        v.push(("result".to_owned(), Value::Str(got.word().into())));
    }
    // one line: `| while read -r p` takes a last line only with its newline (audit)
    Ok(Output::ok(format!("{path}\n"), Value::Object(v)))
}

/// A text from stdin (never argv, which `ps` shows), at most PASTE_MAX bytes.
#[cfg(feature = "client")]
fn stdin_text(long: &str, not_utf8: &str) -> Result<String, Error> {
    use std::io::Read;
    // bytes first: a text cut at the limit in the middle of a character is too long, not "not UTF-8"
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(daneel_proto::PASTE_MAX as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| usage(format!("stdin cannot be read: {e}")))?;
    if bytes.len() > daneel_proto::PASTE_MAX {
        return Err(usage(long));
    }
    String::from_utf8(bytes).map_err(|_| usage(not_utf8))
}

/// `daneel group send` and `select send`: the plan only. Nothing is sent, so without --dry-run it is refused before the text is read.
#[cfg(feature = "client")]
fn send_plan(a: &Args, to: daneel_client::send_plan::To) -> Result<Output, Error> {
    use daneel_client::send_plan::words;
    if !a.dry_run {
        return Err(usage(words::SEND_NOT_BUILT.en));
    }
    let c = load(a)?;
    let text = stdin_text(words::TOO_LONG.en, words::NOT_UTF8.en)?;
    let plan = daneel_client::send_plan::dry_run(&c, to, &text, runtime().as_deref())?;
    Ok(Output::ok(plan.text, plan.data))
}

/// An enabled host by its name, this machine's own included (paste goes there by its own tmux call).
#[cfg(feature = "client")]
fn any_host<'c>(c: &'c Config, name: &str) -> Result<&'c config::Host, Error> {
    let found = c.enabled_hosts().find(|h| h.name == name);
    found.ok_or_else(|| usage(format!("no host {name:?} in the configuration")))
}

/// Another machine's host: what needs an ssh to it refuses this one.
#[cfg(feature = "client")]
fn host<'c>(c: &'c Config, name: &str) -> Result<&'c config::Host, Error> {
    let found = any_host(c, name)?;
    if found.local {
        return Err(usage(format!("{name} is this machine")));
    }
    Ok(found)
}

fn dir() -> Result<PathBuf, Error> {
    config::dir().ok_or_else(|| {
        Error::new(
            Code::ConfigMissing,
            "neither XDG_CONFIG_HOME nor HOME is set",
        )
    })
}

fn layers(a: &Args) -> Result<Layers, Error> {
    match &a.config {
        Some(f) => Layers::file(f),
        None => Layers::load(&dir()?),
    }
}

/// A host of the configuration by its name, or `@N`: the N-th enabled host, in the bar's order (the chips' ranges h1, h2…).
#[cfg(feature = "client")]
fn host_named(c: &Config, h: &str) -> Result<String, Error> {
    if let Some(n) = h.strip_prefix('@') {
        let n: usize = n.parse().map_err(|_| usage("@N is a number"))?;
        return n
            .checked_sub(1)
            .and_then(|i| c.enabled_hosts().nth(i))
            .map(|e| e.name.clone())
            .ok_or_else(|| usage(format!("there is no host {h} on the bar")));
    }
    if c.enabled_hosts().any(|e| e.name == h) {
        Ok(h.to_owned())
    } else {
        Err(usage(format!("no host {h:?} in the configuration")))
    }
}

/// A failure of a command that a menu item ran (DANEEL_CLIENT): told to that client, since its output goes nowhere (menu.rs Reach::run;
/// audit of the hand check D4: refusals were silent).
#[cfg(feature = "client")]
fn told(c: &Config, subject: &str, e: Error) -> Error {
    if std::env::var_os("DANEEL_CLIENT").is_some()
        && let Some(client) = daneel_client::own::whose(c)
    {
        daneel_client::own::tell(
            c,
            &client,
            daneel_client::toast::Kind::Failure,
            subject,
            &e.message,
        );
    }
    e
}

/// `daneel alias`: written where the catalogue says (shared), or in local.toml where Home Manager writes the shared file (board 41: a linked
/// file is never written; then it is this machine's only, and said so); then the running service takes it at once, without a restart.
#[cfg(feature = "client")]
fn alias(a: &Args, host: &str, text: Option<&str>) -> Result<Output, Error> {
    let c = load(a)?;
    // the prompt's variable first, whatever comes next (the client's pid names it: menu::alias_prompt); it would stay otherwise
    let prompted = std::env::var("DANEEL_PROMPTED")
        .ok()
        .map(|pid| daneel_client::own::prompted(&c, &pid));
    alias_with(a, &c, host, text, prompted).map_err(|e| told(&c, "alias", e))
}

#[cfg(feature = "client")]
fn alias_with(
    a: &Args,
    c: &Config,
    host: &str,
    text: Option<&str>,
    prompted: Option<Option<String>>,
) -> Result<Output, Error> {
    use config::keys::Scope;
    use std::fmt::Write as _;
    // as every writer (change()): --config is one file, and the change goes to the configuration directory (audit D4e)
    if a.config.is_some() && (text.is_some() || prompted.is_some()) {
        return Err(usage(
            "--config is one file; a change goes to a file of the configuration directory",
        ));
    }
    let name = host_named(c, host)?;
    let typed = match (text, prompted) {
        (Some(t), _) => t.to_owned(),
        (None, Some(p)) => p.ok_or_else(|| usage("nothing was typed"))?,
        (None, None) => {
            let shown = c
                .hosts
                .iter()
                .find(|h| h.name == name)
                .map_or(name.as_str(), |h| h.label());
            return Ok(Output::ok(
                format!("{shown}\n"),
                Value::object([
                    ("host", Value::from(name.clone())),
                    ("shown", Value::from(shown)),
                ]),
            ));
        }
    };
    let text = typed.trim();
    let back = text.is_empty() || text == name;
    if !back && !config::valid_label(text) {
        return Err(usage(
            "an alias is 1 to 12 columns of printable characters, without # or %",
        ));
    }
    let key = format!("hosts.{name}.alias");
    let dir = dir()?;
    let write = |scope| {
        if back {
            config::edit::unset_in(&dir, scope, &key, false)
        } else {
            config::edit::set_text_in(&dir, scope, &key, text, false)
        }
    };
    let (change, here_only) = match write(Scope::Shared) {
        Err(e) if e.code == Code::ManagedFile => (write(Scope::Local)?, true),
        r => (r?, false),
    };
    if change.is_new() {
        change.write()?;
    }
    // what the files say now, all layers: that is what the service shows
    let now = load(a)?;
    let shown = now
        .hosts
        .iter()
        .find(|h| h.name == name)
        .and_then(|h| h.alias.clone());
    let told =
        runtime().map(|rt| daneel_client::alias_now(c, &rt, &name, shown.as_deref().unwrap_or("")));
    let mut said = match &shown {
        Some(s) => format!("{name} · shown as {s}"),
        None => format!("{name} · shown by its name"),
    };
    if here_only {
        said.push_str(" · on this machine only (local.toml: the shared file is not written here)");
    }
    // what was asked is not what the files say now: another file sets it (audit D4e)
    let asked = (!back).then_some(text);
    if shown.as_deref() != asked {
        let _ = write!(
            said,
            " · another file still sets it: daneel config explain {key}"
        );
    }
    match told {
        Some(Ok(())) => {}
        // the service's own words (audit D4e: they were dropped)
        Some(Err(e)) => {
            let _ = write!(said, " · not on the bar yet: {}", e.message);
        }
        None => said.push_str(" · the bar shows it when the service runs"),
    }
    if let Some(client) = daneel_client::own::whose(c) {
        daneel_client::own::tell(c, &client, daneel_client::toast::Kind::Host, "alias", &said);
    }
    Ok(Output::ok(
        format!("{said}\n"),
        Value::object([
            ("host", Value::from(name.clone())),
            ("alias", shown.map_or(Value::Null, Value::from)),
            (
                "file",
                Value::from(change.file.to_string_lossy().into_owned()),
            ),
        ]),
    ))
}

/// `daneel bar remote all|off|without HOST`: a remote pill's Remote sessions on the bar ▸ (menu.rs remote_bar). bar.remote.show and
/// bar.remote.hosts in local.toml, this machine's own file, which goes before every other one; then the running service at once, as `daneel
/// alias` tells it (remote_now). `without HOST`: the machines shown now but that one; none left is `off`.
#[cfg(feature = "client")]
fn bar_remote(a: &Args, how: &[&str]) -> Result<Output, Error> {
    let c = load(a)?;
    bar_remote_with(a, &c, how).map_err(|e| told(&c, "remote", e))
}

#[cfg(feature = "client")]
fn bar_remote_with(a: &Args, c: &Config, how: &[&str]) -> Result<Output, Error> {
    use config::keys::Scope;
    if a.config.is_some() {
        return Err(usage(
            "--config is one file; a change goes to a file of the configuration directory",
        ));
    }
    let others = || {
        c.enabled_hosts()
            .filter(|h| !h.local)
            .map(|h| h.name.clone())
            .collect::<Vec<_>>()
    };
    let (show, hosts, said): (&str, Vec<String>, String) = match how {
        ["all"] => ("all", Vec::new(), "all machines".to_owned()),
        ["off"] => ("off", Vec::new(), "none".to_owned()),
        ["without", host] => {
            let name = host_named(c, host)?;
            if c.self_name.as_deref() == Some(name.as_str()) {
                return Err(usage("this machine's sessions are its tabs"));
            }
            let now = match c.bar_remote.show {
                "chosen" => c
                    .bar_remote
                    .hosts
                    .iter()
                    .filter(|h| others().contains(h))
                    .cloned()
                    .collect(),
                "off" => Vec::new(),
                _ => others(),
            };
            let rest: Vec<String> = now.into_iter().filter(|h| *h != name).collect();
            if rest.is_empty() {
                ("off", rest, "none".to_owned())
            } else {
                let said = rest.join(", ");
                ("chosen", rest, said)
            }
        }
        _ => {
            return Err(usage(
                "bar remote all, bar remote off or bar remote without HOST",
            ));
        }
    };
    let edits = [
        ("bar.remote.show".to_owned(), Some(show.to_owned())),
        ("bar.remote.hosts".to_owned(), Some(hosts.join(","))),
    ];
    let change = config::edit::set_many(&dir()?, Scope::Local, &edits, false)?;
    if change.is_new() {
        change.write()?;
    }
    // the service runs the configuration read before the change: its hash is the request's
    let told = runtime().map(|rt| daneel_client::remote_now(c, &rt, show, &hosts));
    let mut line = format!("remote sessions on the bar: {said}");
    match told {
        Some(Ok(())) => {}
        Some(Err(e)) => {
            use std::fmt::Write as _;
            let _ = write!(line, " · not on the bar yet: {}", e.message);
        }
        None => line.push_str(" · the bar shows it when the service runs"),
    }
    if let Some(client) = daneel_client::own::whose(c) {
        daneel_client::own::tell(
            c,
            &client,
            daneel_client::toast::Kind::Result,
            "remote",
            &line,
        );
    }
    Ok(Output::ok(
        format!("{line}\n"),
        Value::object([
            ("show", Value::from(show)),
            (
                "hosts",
                Value::Array(hosts.into_iter().map(Value::Str).collect()),
            ),
            (
                "file",
                Value::from(change.file.to_string_lossy().into_owned()),
            ),
        ]),
    ))
}

/// Every host and its panes, as the running service has them.
#[cfg(feature = "client")]
fn hosts_now(c: &Config, runtime: &Path) -> Result<Vec<daneel_client::panel::HostPanes>, Error> {
    match daneel_client::panel_now(c, runtime) {
        daneel_client::panel::Answer::Hosts(h) => Ok(h),
        other => Err(Error::new(
            Code::NoService,
            other.trouble().unwrap_or_default(),
        )),
    }
}

/// Every command that draws loads its configuration here first: the theme it draws with is the configuration's.
/// Where it does not load, a key binding's or a menu item's client hears why (hand check b5b1d7c N2): nobody reads what those print.
fn load(a: &Args) -> Result<Config, Error> {
    let c = loaded(a);
    #[cfg(feature = "client")]
    if let Err(e) = &c
        && !a.json
        && std::env::var_os("DANEEL_CLIENT").is_some()
        && !std::io::IsTerminal::is_terminal(&std::io::stderr())
        && let Ok(bare) = bare()
        && let Some(client) = daneel_client::own::whose(&bare)
    {
        daneel_client::own::tell_long(&bare, &client, &unloaded_line(e));
    }
    c
}

/// The key and the reason first, the file after them: a tmux message is one line, cut at the client's width.
#[cfg(feature = "client")]
fn unloaded_line(e: &Error) -> String {
    let key = e.path.as_ref().map_or(String::new(), |p| format!("{p}: "));
    let file = e.file.as_ref().map_or(String::new(), |f| format!(" · {f}"));
    let line = format!("the configuration does not load: {key}{}{file}", e.message);
    // tmux shows nothing at all of a message of 20 000 characters (measured, audit of hc5)
    line.chars().take(1000).collect()
}

/// The defaults, for a command whose configuration does not load. tmux.socket is not known then: the transport takes the server that ran the
/// binding from $TMUX, with its checks.
#[cfg(feature = "client")]
fn bare() -> Result<Config, Error> {
    daneel_core::config::from_value(Value::object([]))
}

fn loaded(a: &Args) -> Result<Config, Error> {
    let c = layers(a)?.config()?;
    #[cfg(feature = "client")]
    daneel_client::install_theme(&c.theme);
    Ok(c)
}

/// F5 b: a popup's configuration does not load. In a terminal: the error and R, S, esc until it loads (Some) or is closed (None); without one,
/// the error as before.
#[cfg(feature = "client")]
fn unloaded(a: &Args, what: &str, mut e: Error) -> Result<Option<Config>, Error> {
    use daneel_tui::unloaded::{Pick, ask};
    // drawn before any configuration loads: the locale's language (the panel installs ui.lang after)
    daneel_client::lang::install_unloaded();
    loop {
        match ask(what, &e, a.config.is_none())? {
            Pick::Close => return Ok(None),
            Pick::Again => match load(a) {
                Ok(c) => return Ok(Some(c)),
                Err(again) => e = again,
            },
            Pick::Settings => {
                let (offers, unread) = ssh_offers(&dir()?);
                daneel_tui::settings::popup(
                    &dir()?,
                    daneel_tui::settings::Section::General,
                    offers,
                    unread,
                    runtime().as_deref(),
                )?;
                match load(a) {
                    Ok(c) => return Ok(Some(c)),
                    Err(again) => e = again,
                }
            }
        }
    }
}

fn explain(a: &Args, key: Option<&str>) -> Result<Output, Error> {
    let all = layers(a)?.explain(key)?;
    let mut text = String::new();
    for e in &all {
        text.push_str(&e.key);
        match (&e.value, e.from.split_first()) {
            (Some(v), Some((from, over))) => {
                text.push_str(&format!(" = {v}  {}", file_at(from)));
                if let Some(d) = meta(&e.key).and_then(|k| not_default(k, v)) {
                    text.push_str(&format!(" (not default {d})"));
                }
                if !over.is_empty() {
                    text.push_str(&format!(" (not {})", over.join(", ")));
                }
            }
            _ => text.push_str(&format!("  not set: {}", e.default.unwrap_or("nothing"))),
        }
        text.push('\n');
        // One key (board 41): what it is, what it may be, where settings put it and what applies it, and the Nix that sets it.
        if let (Some(_), [_], Some(k)) = (key, all.as_slice(), meta(&e.key)) {
            text.push_str(&format!(
                "  {} · {}scope {} · apply {}\n",
                k.doc.en,
                range(k.kind),
                k.scope.name(),
                k.apply.name()
            ));
            if let Some(f) = e.from.first().filter(|f| managed(f) == Some("nix")) {
                text.push_str(&format!(
                    "  {} is Home Manager's: programs.daneel.settings.{}\n",
                    file_of(f),
                    e.key
                ));
            }
        }
    }
    let json = all
        .into_iter()
        .map(|e| {
            let from = e.from.into_iter().map(Value::from).collect();
            Value::object([
                ("key", Value::from(e.key)),
                ("value", e.value.unwrap_or(Value::Null)),
                ("default", e.default.map_or(Value::Null, Value::from)),
                ("from", Value::Array(from)),
            ])
        })
        .collect();
    Ok(Output::ok(text, Value::Array(json)))
}

/// The default in words, only when the value set differs from it: "(not default 4)" on a 4 would be untrue.
fn not_default(k: &config::keys::Key, v: &Value) -> Option<&'static str> {
    let d = k.default?;
    if matches!(daneel_json::parse(d), Ok(ref p) if p == v) {
        return None;
    }
    config::keys::default_text(k)
}

/// The registry's row of a key as `explain` names it (a host's name in place of `<name>`).
fn meta(key: &str) -> Option<&'static config::keys::Key> {
    config::keys::find(key)
}

/// What a key may be, for explain: `1 to 4 · `; nothing where the doc says it.
fn range(kind: config::keys::Kind) -> String {
    use config::keys::Kind;
    match kind {
        Kind::Int(lo, hi) => format!("{lo} to {hi} · "),
        Kind::Milli(lo, hi) => format!("{} to {} · ", lo as f64 / 1000.0, hi as f64 / 1000.0),
        Kind::Enum(words) => format!("{} · ", words.join(", ")),
        Kind::Bool => "true or false · ".to_owned(),
        Kind::Size(lo, hi) => format!("W%xH%, each {lo} to {hi} · "),
        Kind::Words(words) => format!("a list of {} · ", words.join(", ")),
        Kind::Hours => "HH:MM-HH:MM, or empty · ".to_owned(),
        Kind::Colour => "#rrggbb · ".to_owned(),
        Kind::PrefixKey => "a key or none · ".to_owned(),
        Kind::Names => "a list of hosts.<name>, each once · ".to_owned(),
        Kind::Conversation => "a conversation id, role:NAME or none · ".to_owned(),
        Kind::Role => "role:NAME of a role of one holder, a conversation id, or none · ".to_owned(),
        Kind::Groups => "a list of group names, each once · ".to_owned(),
        Kind::Mark => "one or two cells, printable, no blank, # or % · ".to_owned(),
        Kind::Text => "1 to 1000 characters, one line · ".to_owned(),
        Kind::Holder => {
            "1 to 32 of A-Z, a-z, 0-9, _ and -, the sync program's word for that machine · "
                .to_owned()
        }
        _ => String::new(),
    }
}

/// `path:line` of explain as board 41 shows it: the file, relative to the configuration directory.
fn file_of(from: &str) -> String {
    let path = from
        .rsplit_once(':')
        .filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
        .map_or(from, |(f, _)| f);
    let base = dir().ok();
    let rel = base
        .as_deref()
        .and_then(|d| Path::new(path).strip_prefix(d).ok());
    rel.map_or_else(|| path.to_owned(), |r| r.display().to_string())
}

/// `file:line` of explain: the file relative to the configuration directory, with the line where one is known.
fn file_at(from: &str) -> String {
    let line = from
        .rsplit_once(':')
        .filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        .map(|(_, n)| n);
    match line {
        Some(n) => format!("{}:{n}", file_of(from)),
        None => file_of(from),
    }
}

/// A file somebody else writes: as for `config set`, any link is one; Home Manager's point into the store.
fn managed(from: &str) -> Option<&'static str> {
    let path = from
        .rsplit_once(':')
        .filter(|(_, n)| n.chars().all(|c| c.is_ascii_digit()))
        .map_or(from, |(f, _)| f);
    let to = std::fs::read_link(path).ok()?;
    Some(if to.starts_with("/nix/store") {
        "nix"
    } else {
        "link"
    })
}

/// A value as a person reads it: a word without quotes.
fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// Where a key is in the registry: list keeps its order (board 41), not the alphabet.
fn rank(key: &str) -> usize {
    config::keys::ALL
        .iter()
        .position(|k| config::keys::same(k.name, key))
        .unwrap_or(usize::MAX)
}

/// `config get KEY`: its value, its default, which files set it, its scope and what applies it (board 41).
fn get(a: &Args, key: &str) -> Result<Output, Error> {
    let all = layers(a)?.explain(Some(key))?;
    let (e, k) = match all.as_slice() {
        [e] => match meta(&e.key) {
            Some(k) => (e, k),
            None => {
                return Err(usage(format!(
                    "{key} is a table; get takes one key (config list --section {key})"
                )));
            }
        },
        _ => {
            return Err(usage(format!(
                "{key} is a table; get takes one key (config list --section {key})"
            )));
        }
    };
    let files: Vec<String> = e.from.iter().map(|f| file_of(f)).collect();
    let default = k.default.map_or(Value::Null, |d| {
        daneel_json::parse(d).unwrap_or(Value::Null)
    });
    let mut text = format!("{} = ", e.key);
    match (&e.value, files.first()) {
        (Some(v), Some(f)) => {
            text.push_str(&format!("{}  {f}", shown(v)));
            if let Some(d) = not_default(k, v) {
                text.push_str(&format!(" (not default {d})"));
            }
        }
        _ => text.push_str(&format!(
            "{}  default",
            config::keys::default_text(k).unwrap_or("nothing")
        )),
    }
    text.push_str(&format!(
        "\n  {} · scope {} · apply {}\n",
        k.doc.en,
        k.scope.name(),
        k.apply.name()
    ));
    let json = Value::object([
        ("key", Value::from(e.key.as_str())),
        ("value", e.value.clone().unwrap_or_else(|| default.clone())),
        ("default", default),
        (
            "from",
            Value::Array(files.iter().map(|f| Value::from(f.as_str())).collect()),
        ),
        ("scope", Value::from(k.scope.name())),
        ("apply", Value::from(k.apply.name())),
        (
            "managed",
            Value::from(e.from.first().is_some_and(|f| managed(f).is_some())),
        ),
    ]);
    Ok(Output::ok(text, json))
}

/// `client reload`: until hot reload exists, a restart of the user service, which reads its configuration once. systemctl gets only PATH, HOME and
/// the runtime directory: what it can reach is the user manager's sockets there, `systemd/private` (tried first, by systemd's sources) and `bus`.
/// Measured with systemd 260.5: with neither there, `systemctl --user` prints "Failed to connect to user scope bus via local transport: No such
/// file or directory" and ends with 1, touching nothing. A configuration that does not load is never restarted into: the service would stop and
/// the new one end at once, over and over (closing audit M3).
#[cfg(feature = "client")]
fn client_reload(a: &Args) -> Result<Output, Error> {
    let by_hand = "stop `daneel client run` and start it again";
    let c = load(a).map_err(|e| {
        let why = e.to_do().unwrap_or("fix it").to_owned();
        e.human(format!("{why}; nothing was restarted"))
    })?;
    let hosts = c.enabled_hosts().count();
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let manager = runtime.join("systemd/private").exists() || runtime.join("bus").exists();
    if cfg!(target_os = "macos") || !manager {
        return Err(Error::new(
            Code::NoService,
            "no user service manager to restart the service with",
        )
        .human(by_hand));
    }
    let start = std::time::Instant::now();
    // not only on PATH: the settings' popup has the tmux server's, which may not have it
    let program = daneel_client::systemctl().unwrap_or_else(|| "systemctl".into());
    let systemctl = |verb: &str, end: std::time::Duration| {
        let mut cmd = std::process::Command::new(&program);
        cmd.args(["--user", verb, "daneel.service"])
            .env_clear()
            .env("XDG_RUNTIME_DIR", &runtime);
        for k in ["PATH", "HOME"] {
            if let Some(v) = std::env::var_os(k) {
                cmd.env(k, v);
            }
        }
        daneel_client::run(&mut cmd, end, 64 * 1024)
    };
    // Its start counter first: by the unit's StartLimitBurst the fifth restart within a minute failed and left it stopped for good (audit of
    // hc5, in a VM), and Apply restarts it each time. What this says does not matter: the restart says it better.
    let _ = systemctl("reset-failed", std::time::Duration::from_secs(5));
    // Beside a service that somebody runs by hand the unit is not started (try-restart leaves an inactive one alone); without any it is.
    let up = !matches!(
        daneel_client::running(&runtime),
        daneel_client::Running::None
    );
    // It waits for the stop too: 2 s for the service to close what it shows, 10 at most (TimeoutStopSec in nix/home-manager.nix; a unit written by
    // hand has systemd's 90). A manager that hangs held this for ever.
    let deadline = std::time::Duration::from_secs(30);
    let verb = if up { "try-restart" } else { "restart" };
    let o = systemctl(verb, deadline).map_err(|e| match e {
        daneel_client::RunError::Timeout => Error::new(
            Code::NoService,
            format!(
                "the restart takes over {} s; systemd goes on with it",
                deadline.as_secs()
            ),
        )
        .human("see `systemctl --user status daneel`"),
        daneel_client::RunError::Spawn(e) => {
            Error::new(Code::Spawn, format!("cannot run systemctl: {e}")).human(by_hand)
        }
        e => Error::new(Code::Spawn, format!("systemctl: {e:?}")).human(by_hand),
    })?;
    if !o.status.success() {
        let why = String::from_utf8_lossy(&o.stderr);
        let why = why.lines().next().unwrap_or("systemctl failed").to_owned();
        return Err(Error::new(Code::NoService, why).human(format!(
            "is daneel a user service here? otherwise {by_hand}"
        )));
    }
    // Back when it answers again; it binds its socket before it asks any host.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    // One older than this binary answers nothing to `config`: it is back all the same (closing audit L10).
    while matches!(
        daneel_client::running(&runtime),
        daneel_client::Running::None
    ) {
        if std::time::Instant::now() > end {
            return Err(Error::new(
                Code::NoService,
                "the service was restarted and does not answer",
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // the one that answers may be another than the user service's (`daneel client run` by hand holds the lock): it keeps its settings
    // as the files say now: they may have changed since this began, and the service has read the later ones
    let mut now = c;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while daneel_client::panel_now(&now, &runtime) == daneel_client::panel::Answer::OtherConfig {
        if std::time::Instant::now() > end {
            return Err(Error::new(
                Code::NoService,
                "the service that answers still has its old settings",
            )
            .human(by_hand));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        now = loaded(a).unwrap_or(now);
    }
    let ms = start.elapsed().as_millis();
    Ok(Output::ok(
        // board 41's two lines; a restart keeps no connection, so they are made again
        format!(
            "reloaded in {ms} ms · {hosts} hosts connected again\ntoday: a restart (systemctl --user restart daneel)\n"
        ),
        Value::object([
            ("ms", Value::Int(i64::try_from(ms).unwrap_or(i64::MAX))),
            ("how", Value::from("restart")),
        ]),
    ))
}

/// What the service runs, for `config diff`: when it started and the value of every key that a file sets.
#[cfg(feature = "client")]
fn running_line(l: &Layers) -> Result<String, Error> {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let values = l
        .explain(None)?
        .into_iter()
        .filter_map(|e| Some((e.key, e.value?)))
        .collect::<Vec<_>>();
    let line = Value::object([
        ("since", Value::Int(i64::try_from(since).unwrap_or(0))),
        ("values", Value::Object(values)),
    ]);
    Ok(line.to_string())
}

/// What a key amounts to: its value, or its default.
fn effective(key: &str, v: Option<&Value>) -> Option<Value> {
    v.cloned()
        .or_else(|| meta(key)?.default.and_then(|d| daneel_json::parse(d).ok()))
}

/// `config diff`: what the files say now against what the running service runs (board 41). Keys applied when a popup opens are not the
/// service's: they show at the next open, and are left out.
#[cfg(feature = "client")]
fn config_diff(a: &Args) -> Result<Output, Error> {
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let l = layers(a)?;
    let now = l.explain(None)?;
    let got = match daneel_client::running(&runtime) {
        daneel_client::Running::Values(v) => v,
        daneel_client::Running::Older => {
            return Err(Error::new(
                Code::NoService,
                "the service that runs is older than config diff",
            )
            .human("restart it: daneel client reload"));
        }
        daneel_client::Running::None => {
            return Err(Error::new(Code::NoService, "no client service is running"));
        }
    };
    let since = got.get("since").and_then(Value::as_i64).unwrap_or(0);
    let empty = Value::Object(Vec::new());
    let ran = got.get("values").unwrap_or(&empty);
    let mut keys: Vec<&str> = now.iter().map(|e| e.key.as_str()).collect();
    if let Some(o) = ran.as_object() {
        keys.extend(
            o.iter()
                .map(|(k, _)| k.as_str())
                .filter(|k| !now.iter().any(|e| e.key == *k)),
        );
    }
    keys.sort_by_key(|k| rank(k));
    let mut rows = Vec::new();
    for key in keys {
        let Some(k) = meta(key) else { continue };
        // what the service does not read: the popups' and tmux's own
        if matches!(
            k.apply,
            config::keys::Apply::Open | config::keys::Apply::Tmux
        ) {
            continue;
        }
        let e = now.iter().find(|e| e.key == key);
        let configured = effective(key, e.and_then(|e| e.value.as_ref()));
        let running = effective(key, ran.get(key));
        if configured == running {
            continue;
        }
        let file = e
            .and_then(|e| e.from.first())
            .map_or_else(|| "default".to_owned(), |f| file_of(f));
        rows.push((key.to_owned(), running, configured, file, k.apply));
    }
    // A host with nothing set but its name has no key that differs: the hosts themselves are compared (closing audit M2).
    let host = |k: &str| {
        k.strip_prefix("hosts.")
            .map(|r| r.split('.').next().unwrap_or(r).to_owned())
    };
    let mut was: Vec<String> = ran.as_object().map_or_else(Vec::new, |o| {
        o.iter().filter_map(|(k, _)| host(k)).collect()
    });
    let mut is: Vec<String> = now.iter().filter_map(|e| host(&e.key)).collect();
    was.sort();
    was.dedup();
    is.sort();
    is.dedup();
    for n in is
        .iter()
        .filter(|n| !was.contains(n))
        .chain(was.iter().filter(|n| !is.contains(n)))
    {
        let added = is.contains(n);
        let key = format!("hosts.{n}");
        let file = now
            .iter()
            .find(|e| host(&e.key).as_deref() == Some(n.as_str()))
            .and_then(|e| e.from.first())
            .map_or_else(|| "-".to_owned(), |f| file_of(f));
        let (r, c) = if added {
            ("absent", "present")
        } else {
            ("present", "absent")
        };
        rows.push((
            key,
            Some(Value::from(r)),
            Some(Value::from(c)),
            file,
            config::keys::Apply::Reload,
        ));
    }
    // board 41: "since 16:02", this machine's time
    let local = since + daneel_tui::utc_offset();
    let ago = format!(
        "{:02}:{:02}",
        local.rem_euclid(86_400) / 3600,
        local.rem_euclid(3600) / 60
    );
    let word = |v: &Option<Value>| v.as_ref().map_or_else(|| "nothing".to_owned(), shown);
    let mut text = format!("configured, against the service that runs (since {ago})\n");
    let wk = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    let changes: Vec<String> = rows
        .iter()
        .map(|r| format!("{} → {}", word(&r.1), word(&r.2)))
        .collect();
    let wc = changes.iter().map(|c| c.chars().count()).max().unwrap_or(0);
    let wf = rows.iter().map(|r| r.3.chars().count()).max().unwrap_or(0);
    for ((key, _, _, file, apply), change) in rows.iter().zip(&changes) {
        text.push_str(&format!(
            "● {key:wk$}  {change:wc$}  {file:wf$}  {}\n",
            apply.name()
        ));
    }
    text.push_str(&match rows.len() {
        0 => "the service runs what is configured\n".to_owned(),
        1 => "1 change · daneel client reload\n".to_owned(),
        n => format!("{n} changes · daneel client reload\n"),
    });
    let json = rows
        .into_iter()
        .map(|(key, running, configured, file, apply)| {
            Value::object([
                ("key", Value::from(key)),
                ("running", running.unwrap_or(Value::Null)),
                ("configured", configured.unwrap_or(Value::Null)),
                ("file", Value::from(file)),
                ("apply", Value::from(apply.name())),
            ])
        })
        .collect();
    Ok(Output::ok(text, Value::Array(json)))
}

/// `config export [--section S]`: what the configuration sets there, as TOML with a line that says where it comes from, or the tree with --json.
fn config_export(a: &Args) -> Result<Output, Error> {
    let l = layers(a)?;
    // this machine's name as init proposes it: the first label of the hostname
    let me = l.config()?.self_name.unwrap_or_else(|| {
        let h = daneel_sys::hostname();
        match h.split('.').next() {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => "this machine".to_owned(),
        }
    });
    let (toml, tree) = config::edit::export(&l, a.section.as_deref())?;
    let what = a.section.as_deref().unwrap_or("configuration");
    let text =
        format!("# daneel {what} · exported from {me} · import with daneel config import\n{toml}");
    Ok(Output::ok(text, tree))
}

/// What the service would refuse, from what it said last (the snapshot): its words, as daneel_client::snooze gives them. The service checks
/// again when it is done for real; for up to a poll they may differ (audits: an unsnooze of a snooze that just ran out is ok there, refused here).
#[cfg(feature = "client")]
fn would_check(
    c: &Config,
    runtime: &Path,
    host: &str,
    server: &str,
    pane: u32,
    on: bool,
) -> Result<(), Error> {
    let hosts = hosts_now(c, runtime)?;
    let h = hosts
        .iter()
        .find(|h| h.name == host)
        .ok_or_else(|| Error::new(Code::Usage, format!("the service has no host {host:?}")))?;
    let p = h
        .server
        .filter(|s| format!("{}-{}", s.pid, s.start_time) == server)
        .and_then(|_| h.panes.iter().find(|p| p.pane_id == i64::from(pane)))
        .ok_or_else(|| Error::new(Code::Usage, "the service does not take that server or pane"))?;
    if on && !matches!(p.state, Some(daneel_core::state::AgentState::Blocked(_))) {
        return Err(Error::new(
            Code::Usage,
            "that pane does not ask for anything now",
        ));
    }
    if !on && p.snoozed == 0 {
        return Err(Error::new(Code::Usage, "that pane is not snoozed"));
    }
    Ok(())
}

/// `--dry-run` of snooze and unsnooze (0 minutes): what would go off the queue or back to it, one line a pane; nothing is sent, nothing is said
/// to a client.
#[cfg(feature = "client")]
fn would_snooze(panes: &[(&str, &str, u32)], minutes: i64) -> Output {
    let mut text = String::new();
    for (host, server, pane) in panes {
        text.push_str(&if minutes > 0 {
            format!("would snooze {host} {server} %{pane} for {minutes} m\n")
        } else {
            format!("would put {host} {server} %{pane} back in the queue\n")
        });
    }
    if panes.is_empty() {
        text.push_str("nothing to do\n");
    }
    let rows = panes
        .iter()
        .map(|(host, server, pane)| {
            Value::Object(vec![
                ("host".to_owned(), Value::Str((*host).to_owned())),
                ("server".to_owned(), Value::Str((*server).to_owned())),
                ("pane".to_owned(), Value::Int(i64::from(*pane))),
            ])
        })
        .collect();
    Output::ok(
        text,
        Value::Object(vec![
            ("minutes".to_owned(), Value::Int(minutes)),
            ("would".to_owned(), Value::Array(rows)),
        ]),
    )
}

/// `config import FILE [--scope S] [--dry-run]`: every key of the file, in one change; what changes, from what it is now to what it will be.
fn config_import(a: &Args, file: &str) -> Result<Output, Error> {
    if a.config.is_some() {
        return Err(usage(
            "--config is one file; an import goes to a file of the configuration directory",
        ));
    }
    let tree = config::read_tree(file.as_ref())?;
    let scope = a.scope.unwrap_or(config::keys::Scope::Local);
    let now = layers(a).ok();
    let (c, changed) = config::edit::import(&dir()?, scope, &tree, a.dry_run)?;
    let write = !a.dry_run && c.is_new();
    if write {
        c.write()?;
    }
    let name = file_of(&c.file.to_string_lossy());
    let verb = if a.dry_run {
        "would change"
    } else if write {
        "changed"
    } else {
        "says so already:"
    };
    let mut text = format!(
        "{name} {verb} {} key{}{}\n",
        changed.len(),
        if changed.len() == 1 { "" } else { "s" },
        if changed.is_empty() { "" } else { ":" }
    );
    let mut rows = Vec::new();
    for key in &changed {
        let was = now
            .as_ref()
            .and_then(|l| l.explain(Some(key)).ok())
            .and_then(|e| e.into_iter().next());
        // typed in --json, as diff's rows are (closing audit L6)
        let was_v = was.as_ref().and_then(|e| effective(key, e.value.as_ref()));
        let was = match was {
            Some(e) => e
                .value
                .as_ref()
                .map_or_else(|| e.default.unwrap_or("nothing").to_owned(), shown),
            None => "nothing".to_owned(),
        };
        let parts: Vec<&str> = key.split('.').collect();
        let new_v = parts.iter().try_fold(&tree, |v, k| v.get(k)).cloned();
        let new = new_v.as_ref().map_or_else(String::new, shown);
        if was == new {
            // Another file says the same: the key is now set here too, and a change there no longer shows on this machine.
            text.push_str(&format!("● {key}  {new}, now also set in {name}\n"));
        } else {
            text.push_str(&format!("● {key}  {was} → {new}\n"));
        }
        rows.push(Value::object([
            ("key", Value::from(key.as_str())),
            ("from", was_v.unwrap_or(Value::Null)),
            ("to", new_v.unwrap_or(Value::Null)),
        ]));
    }
    // the keys go through the same check as keys pressed in the settings popup (Config::load refuses what the keymap refuses)
    if changed.iter().any(|k| k.starts_with("panel.keys.")) {
        text.push_str("checked like keys pressed in daneel settings › keys\n");
    }
    Ok(Output::ok(
        text,
        Value::object([
            ("file", Value::from(c.file.to_string_lossy().into_owned())),
            ("scope", Value::from(scope.name())),
            ("changed", Value::Bool(write)),
            ("keys", Value::Array(rows)),
        ]),
    ))
}

/// `config list [--section S] [--changed] [--all]`: each key with its value or default, where it comes from, its scope and what applies it, in
/// the registry's order. Keys with neither a value nor a default only with `--all` ("every key there is, set or not").
fn config_list(a: &Args) -> Result<Output, Error> {
    let mut all = layers(a)?.explain(a.section.as_deref())?;
    all.sort_by_key(|e| rank(&e.key));
    let mut rows = Vec::new();
    let mut more = 0;
    for e in &all {
        let Some(k) = meta(&e.key) else { continue };
        if a.changed && e.value.is_none() {
            continue;
        }
        if !a.all && e.value.is_none() && k.default.is_none() {
            more += 1;
            continue;
        }
        let value = e.value.as_ref().map_or_else(
            || config::keys::default_text(k).unwrap_or("-").to_owned(),
            shown,
        );
        let from = match e.from.first() {
            Some(f) => match managed(f) {
                Some(m) => format!("{} ({m})", file_of(f)),
                None => file_of(f),
            },
            None => "default".to_owned(),
        };
        rows.push((e, k, value, from));
    }
    let (mut wk, mut wv, mut wf) = (3, 5, 4);
    for (e, _, value, from) in &rows {
        wk = wk.max(e.key.chars().count());
        wv = wv.max(value.chars().count());
        wf = wf.max(from.chars().count());
    }
    let mut text = format!(
        "{:wk$}  {:wv$}  {:wf$}  {:7}  apply\n",
        "key", "value", "from", "scope"
    );
    for (e, k, value, from) in &rows {
        text.push_str(&format!(
            "{:wk$}  {value:wv$}  {from:wf$}  {:7}  {}\n",
            e.key,
            k.scope.name(),
            k.apply.name()
        ));
    }
    if more > 0 && !a.changed {
        text.push_str(&format!(
            "… {more} more · --all lists every key there is, set or not\n"
        ));
    }
    let json = rows
        .iter()
        .map(|(e, k, _, _)| {
            Value::object([
                ("key", Value::from(e.key.as_str())),
                // what it amounts to, as get says it; "default" where no file sets it (closing audit L5)
                (
                    "value",
                    effective(&e.key, e.value.as_ref()).unwrap_or(Value::Null),
                ),
                (
                    "from",
                    e.from
                        .first()
                        .map_or(Value::from("default"), |f| Value::from(file_of(f))),
                ),
                ("scope", Value::from(k.scope.name())),
                ("apply", Value::from(k.apply.name())),
            ])
        })
        .collect();
    Ok(Output::ok(text, Value::Array(json)))
}

/// What a change of `panel.keys.NAME` did to the other actions, in the popup's words (board 38): the keys it took, and who was left with none.
/// From the keymaps in effect before and after, so a layer above the one written (which changes nothing) says nothing.
fn key_warnings(
    before: &daneel_core::keymap::Keymap,
    after: &daneel_core::keymap::Keymap,
    name: &str,
) -> Vec<String> {
    use daneel_core::keymap::name as action;
    let mut out: Vec<String> = Vec::new();
    let mut left: Vec<&str> = Vec::new();
    for (n, keys) in after.all().filter(|(n, _)| *n == name) {
        for k in keys {
            if let Some(d) = before.find(k).map(action).filter(|d| *d != n) {
                let line = format!("{} takes it from {d}", daneel_core::theme::glyph("⚠"));
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
    }
    for n in after.keyless() {
        if before.all().any(|(m, keys)| m == n && !keys.is_empty()) {
            left.push(n);
        }
    }
    out.extend(
        left.into_iter()
            .map(|n| format!("  {n} is left with no key")),
    );
    out
}

fn change(
    a: &Args,
    key: &str,
    set: Option<&str>,
    make: impl Fn(&Path) -> Result<Change, Error>,
) -> Result<Output, Error> {
    if a.config.is_some() {
        return Err(usage(
            "--config is one file; a change goes to a file of the configuration directory",
        ));
    }
    let name = key.strip_prefix("panel.keys.");
    let before = name.and_then(|_| layers(a).and_then(|l| l.config()).ok().map(|c| c.keys));
    let c = make(&dir()?)?;
    let write = !a.dry_run && c.is_new();
    if write {
        c.write()?;
    }
    let warnings = match (name, &before) {
        (Some(n), Some(before)) if write => layers(a)
            .and_then(|l| l.config())
            .map(|c| key_warnings(before, &c.keys, n))
            .unwrap_or_default(),
        // a dry run writes nothing: what the keys would be, for a set
        (Some(n), Some(before)) => match set {
            Some(value) => {
                let mut after = before.clone();
                after.set(n, config::edit::key_values(key, value));
                key_warnings(before, &after, n)
            }
            None => Vec::new(),
        },
        _ => Vec::new(),
    };
    if !a.json {
        for w in &warnings {
            // Nothing is left to report a failure to.
            let _ = std::io::stderr().write_all(format!("{w}\n").as_bytes());
        }
    }
    let file = file_of(&c.file.to_string_lossy());
    let text = if a.dry_run {
        format!("{file} would be:\n{}", c.text)
    } else if !write {
        format!("{file} says so already\n")
    } else {
        // Written where a later file says otherwise, it changes nothing here: say which (closing audit L3).
        let wins = layers(a)
            .ok()
            .and_then(|l| l.explain(Some(key)).ok())
            .filter(|all| all.len() == 1 && all[0].key == key)
            .and_then(|all| all[0].from.first().map(|f| file_of(f)));
        match wins.filter(|w| *w != file) {
            Some(w) => {
                format!("{file} changed · {w} goes before it: nothing changes on this machine\n")
            }
            None => format!("{file} changed · {}\n", applied_now(a, key)),
        }
    };
    let mut data: Vec<(String, Value)> = [
        ("file", Value::from(c.file.to_string_lossy().into_owned())),
        ("text", Value::from(c.text)),
        ("changed", Value::Bool(write)),
        (
            "scope",
            Value::from(a.scope.unwrap_or(config::keys::Scope::Local).name()),
        ),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .into();
    data.push((
        "warnings".to_owned(),
        Value::Array(warnings.iter().map(|t| Value::from(t.as_str())).collect()),
    ));
    Ok(Output::ok(text, Value::Object(data)))
}

/// After a change that was written: a key that tmux has (keys.prefix.*) is bound at once, as the settings' Apply does; any other, as
/// `when_it_shows` says.
fn applied_now(a: &Args, key: &str) -> String {
    #[cfg(feature = "client")]
    if meta(key).is_some_and(|k| k.apply == config::keys::Apply::Tmux) {
        use daneel_client::prefix_keys;
        let c = match loaded(a) {
            Ok(c) => c,
            Err(e) => return format!("tmux keeps its keys: the configuration does not load: {e}"),
        };
        let Some(socket) = prefix_keys::server(&c, false) else {
            return "no tmux server runs here: the bar binds it when it loads".to_owned();
        };
        let deadline = std::time::Duration::from_secs(5);
        return match prefix_keys::apply(Some(&c), &socket, runtime().as_deref(), false, deadline) {
            Ok(d) => match d.outcome {
                prefix_keys::Outcome::Bound => "tmux has it now".to_owned(),
                prefix_keys::Outcome::NotLoaded => {
                    "the bar is not loaded in this tmux server: it binds it when it loads"
                        .to_owned()
                }
                prefix_keys::Outcome::NoServer => {
                    "no tmux server answered: the bar binds it when it loads".to_owned()
                }
            },
            Err(e) => format!("tmux did not take it: {e}"),
        };
    }
    #[cfg(not(feature = "client"))]
    let _ = a;
    when_it_shows(key)
}

/// After a change (board 41): when a popup reads it, at its next open; else what the service runs until it reads the files again.
fn when_it_shows(key: &str) -> String {
    let reload = "daneel client reload";
    match meta(key).map(|k| k.apply) {
        Some(config::keys::Apply::Open) => "it shows at the next open".to_owned(),
        Some(config::keys::Apply::Tmux) => "tmux has it at once (daneel keys apply)".to_owned(),
        #[cfg(feature = "client")]
        _ => {
            let running = runtime().map(|r| daneel_client::running(&r));
            match running {
                Some(daneel_client::Running::Values(v)) => {
                    let had = v.get("values").and_then(|o| o.get(key)).cloned();
                    match effective(key, had.as_ref()) {
                        Some(was) => {
                            format!("the service runs with {} until: {reload}", shown(&was))
                        }
                        None => format!("the service runs without it until: {reload}"),
                    }
                }
                Some(daneel_client::Running::Older) => {
                    format!("the service is older and runs what it had: {reload}")
                }
                _ => format!("no service runs; it reads it when it starts ({reload} restarts one)"),
            }
        }
        #[cfg(not(feature = "client"))]
        _ => format!("the service reads it when it starts again: {reload}"),
    }
}

#[cfg(feature = "client")]
fn runtime() -> Option<PathBuf> {
    let found = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    #[cfg(target_os = "macos")]
    let found = found.or_else(mac_runtime);
    found
}

/// macOS has no XDG_RUNTIME_DIR, and its `$TMPDIR` (about 50 bytes) leaves no room for a control socket in 104 of `sun_path`: `/tmp/daneel-<uid>`, as
/// tmux does, used only if it is a directory of this user's that nobody else can use. /tmp is sticky, so nobody can swap it afterwards.
#[cfg(target_os = "macos")]
fn mac_runtime() -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    let uid = daneel_sys::uid();
    let dir = PathBuf::from(format!("/tmp/daneel-{uid}"));
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&dir);
    let m = std::fs::symlink_metadata(&dir).ok()?;
    (m.is_dir() && m.uid() == uid && m.permissions().mode() & 0o077 == 0).then_some(dir)
}

#[cfg(feature = "client")]
impl From<daneel_client::Report> for Output {
    fn from(r: daneel_client::Report) -> Self {
        Output {
            text: r.text,
            json: r.json,
            exit: r.exit,
        }
    }
}

#[cfg(feature = "client")]
fn list(a: &Args) -> Result<Output, Error> {
    let config = load(a)?;
    let runtime = runtime();
    let cached = runtime
        .as_deref()
        .and_then(|r| daneel_client::cached_with(&config, r, config.open.ask_text));
    let report = match cached {
        Some(r) => r,
        None => daneel_client::list(&config, runtime.as_deref())?,
    };
    let mut report = report;
    if a.json {
        daneel_client::group::tag_panes(&config, &mut report.json);
    }
    let picker = (a.format.as_deref() == Some("fzf")).then(|| daneel_client::picker(&report.json));
    let mut out = Output::from(report);
    if let Some(p) = picker {
        out.text = p;
    }
    Ok(out)
}

/// `daneel find [WORDS…]`: every enabled host at once (daneel_client::find), and beside it where each found one is live: from the running
/// service's list, else one `ls` of the hosts; that list failing leaves every one not live, and the finds are said all the same. An agent's call
/// gets private sessions only as a number (`search_for`).
#[cfg(feature = "client")]
fn find(a: &Args, words: &[&str]) -> Result<Output, Error> {
    let config = load(a)?;
    // an empty word (`"$x"` of nothing) is no word
    let words: Vec<String> = words
        .iter()
        .filter(|w| !w.is_empty())
        .map(|w| (*w).to_owned())
        .collect();
    if !daneel_client::find::words_ok(&words) {
        return Err(usage(daneel_client::find::WORDS_RULE));
    }
    let runtime = runtime();
    let live = || {
        runtime
            .as_deref()
            .and_then(|r| daneel_client::cached(&config, r))
            .or_else(|| daneel_client::list(&config, runtime.as_deref()).ok())
    };
    let (found, list) = std::thread::scope(|s| {
        let list = std::thread::Builder::new().spawn_scoped(s, live);
        let found =
            daneel_client::find::search_for(&config, runtime.as_deref(), private_caller(), &words);
        // no thread for it: after the search, on this one
        let list = match list {
            Ok(t) => t.join().ok().flatten(),
            Err(_) => live(),
        };
        (found, list)
    });
    let mut found = found?;
    if let Some(l) = list {
        found.live_in_list(&l.json);
    }
    let offset = daneel_client::utc_offset();
    Ok(found.report(unix_now(), offset).into())
}

#[cfg(feature = "client")]
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// `daneel asks`: what the service's ask inbox holds. Only from a running service: the hosts are never asked for it.
#[cfg(feature = "client")]
fn asks(a: &Args) -> Result<Output, Error> {
    let config = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller =
        daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    let got = daneel_client::asks_now(&config, &runtime, caller)?;
    let now = unix_now();
    let mut text: String = got.asks.iter().map(|l| l.line(now)).collect();
    // the private ones the service left out for this caller: how many, nothing else of them
    if got.private > 0 {
        text.push_str(&format!("{} private\n", got.private));
    }
    let json: Vec<Value> = got.asks.iter().map(|l| l.json(now)).collect();
    Ok(Output::ok(
        text,
        Value::object([
            ("asks", Value::from(json)),
            ("private", Value::Int(got.private as i64)),
        ]),
    ))
}

/// `daneel restart HOST PANE --dry-run`: the running service's checks of a restart in place of that pane (restart.by's holder's pane only).
/// Exit 0 when nothing refuses, 7 (refused) when a check does, with each check either way.
#[cfg(feature = "client")]
fn restart(a: &Args, host: &str, pane: &str) -> Result<Output, Error> {
    let config = load(a)?;
    if !config.hosts.iter().any(|h| h.name == host) {
        return Err(usage(format!("no host {host} in the configuration")));
    }
    let pane = pane
        .strip_prefix('%')
        .unwrap_or(pane)
        .parse::<u32>()
        .map_err(|_| usage("PANE is a pane's number"))?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller =
        daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    let go = !a.dry_run;
    let r = daneel_client::restart_now(&config, &runtime, host, pane, caller, go)?;
    let mut text = String::new();
    for (name, said) in r.checks.iter().chain(&r.steps) {
        text.push_str(&format!("{name:<11} {said}\n"));
    }
    let pair = |l: &[(String, String)]| {
        Value::Array(
            l.iter()
                .map(|(k, v)| {
                    Value::object([
                        ("name", Value::from(k.as_str())),
                        ("said", Value::from(v.as_str())),
                    ])
                })
                .collect(),
        )
    };
    let json = Value::object([
        ("host", Value::from(host)),
        ("pane", Value::Int(i64::from(pane))),
        ("checks", pair(&r.checks)),
        ("give", pair(&r.give)),
        (
            "resume",
            r.resume.as_deref().map_or(Value::Null, Value::from),
        ),
        ("steps", pair(&r.steps)),
        (
            "refused",
            r.refused.as_deref().map_or(Value::Null, Value::from),
        ),
        (
            "outcome",
            r.outcome
                .as_ref()
                .map_or(Value::Null, |(o, _)| Value::from(o.as_str())),
        ),
    ]);
    // a refusal or a stop: its exit with every check and step, in the text and beside the error in --json (an Err would carry its message alone)
    let failed = |mut text: String, code: Code, why: String, json: Value| {
        text.push_str(&format!("{why}\n"));
        let e = Error::new(code, why);
        let mut env = envelope_err(&e);
        if let Value::Object(o) = &mut env {
            o.push(("data".to_owned(), json));
        }
        Ok(Output {
            text,
            json: env,
            exit: e.code.exit(),
        })
    };
    if let Some(why) = &r.refused {
        return failed(
            text,
            Code::RestartRefused,
            format!("refused by its check {why}"),
            json,
        );
    }
    let give: Vec<String> = r.give.iter().map(|(f, w)| format!("{f} {w}")).collect();
    match r.outcome.as_ref().map(|(o, w)| (o.as_str(), w.as_str())) {
        None if !go => {
            text.push_str(&format!(
                "would restart {host} {pane}: claude --resume with {}\n",
                give.join(" ")
            ));
            if let Some(h) = &r.resume {
                text.push_str(&format!("by hand: {h}\n"));
            }
            Ok(Output::ok(text, json))
        }
        Some(("restarted", _)) => {
            text.push_str(&format!(
                "restarted {host} {pane}: the same conversation, with {}\n",
                give.join(" ")
            ));
            Ok(Output::ok(text, json))
        }
        Some(("refused", why)) => {
            failed(text, Code::RestartRefused, format!("refused: {why}"), json)
        }
        Some(("restarted_but", why)) => failed(
            text,
            Code::RestartStopped,
            format!(
                "restarted, but {why}: the stop file is written (daneel restart clear once a person has looked)"
            ),
            json,
        ),
        Some(("stopped", why)) => failed(
            text,
            Code::RestartStopped,
            format!(
                "stopped at {why}: the stop file is written (daneel restart clear once a person has looked)"
            ),
            json,
        ),
        _ => Err(Error::new(
            Code::NoService,
            "the service said no outcome: restart it (it is older)",
        )),
    }
}

/// `daneel restart clear`: the stop file away, from a person only (a shell's pane of this machine, or outside tmux).
#[cfg(feature = "client")]
fn restart_clear(a: &Args) -> Result<Output, Error> {
    let config = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller =
        daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    // a pane whose $TMUX cannot be read is no person's: refused, as daneel role refuses it
    if var("TMUX_PANE").is_some_and(|p| !p.is_empty()) && caller.is_none() {
        return Err(Error::new(
            Code::Refused,
            "this pane's $TMUX and $TMUX_PANE cannot be read",
        ));
    }
    let gone = daneel_client::restart_clear_now(&config, &runtime, caller)?;
    Ok(Output::ok(
        if gone {
            "cleared: restarts may be asked again\n".to_owned()
        } else {
            "no stop file\n".to_owned()
        },
        Value::object([("cleared", Value::Bool(gone))]),
    ))
}

/// `daneel review HOST PANE TEXT`: a review kept on that open ask by the running service, from the reviewer's pane (asks.reviewer) only; the
/// caller is the pane `$TMUX` and `$TMUX_PANE` name. Exit codes in the door of `wait`: 0 kept, 1 no service, 2 usage, 5 not the reviewer, 6 no
/// such open ask. The service keeps it in the ask inbox; it reaches no pane.
#[cfg(feature = "client")]
fn review(a: &Args, host: &str, pane: &str, text: &str) -> Result<Output, Error> {
    let config = load(a)?;
    if !config.hosts.iter().any(|h| h.name == host) {
        return Err(usage(format!("no host {host} in the configuration")));
    }
    let pane = pane
        .strip_prefix('%')
        .unwrap_or(pane)
        .parse::<u32>()
        .map_err(|_| usage("PANE is a pane's number, as daneel asks says it"))?;
    if let Some(why) = daneel_client::asks::review_refused(text) {
        return Err(usage(why));
    }
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller =
        daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    daneel_client::review_now(&config, &runtime, host, pane, caller, text)?;
    Ok(Output::ok(
        format!("kept: the review of {host} {pane}\n"),
        Value::object([
            ("host", Value::from(host)),
            ("pane", Value::Int(i64::from(pane))),
            ("review", Value::from(text)),
        ]),
    ))
}

/// The caller of `daneel private` and `daneel find`: its `$TMUX` and `$TMUX_PANE`.
#[cfg(feature = "client")]
fn private_caller() -> Option<(u32, u32)> {
    let var = |k: &str| std::env::var(k).ok();
    daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref())
}

/// `daneel private list`: the running service's marks, a line each as `daneel private off MARK` takes it (from a shell's pane only).
#[cfg(feature = "client")]
fn private_list(a: &Args) -> Result<Output, Error> {
    let c = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let marks = daneel_client::private_list_now(&c, &runtime, private_caller())?;
    let text: String = marks.iter().map(|(m, _)| format!("{m}\n")).collect();
    let json: Vec<Value> = marks
        .iter()
        .map(|(m, seen)| {
            Value::object([
                ("mark", Value::from(m.as_str())),
                ("seen", seen.map_or(Value::Null, Value::Int)),
            ])
        })
        .collect();
    Ok(Output::ok(
        text,
        Value::object([("marks", Value::from(json))]),
    ))
}

/// `daneel private off MARK`: that mark, as `daneel private list` shows it, taken off (from a shell's pane only).
#[cfg(feature = "client")]
fn private_forget(a: &Args, mark: &str) -> Result<Output, Error> {
    let c = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    if mark.contains('\n') {
        return Err(usage("MARK is one line, as daneel private list shows it"));
    }
    daneel_client::private_forget_now(&c, &runtime, private_caller(), mark)?;
    Ok(Output::ok(
        format!("{mark} taken off\n"),
        Value::object([("mark", Value::from(mark)), ("private", Value::from("off"))]),
    ))
}

/// `daneel role held`: what the prompt hook refused while a role that holds was on, for the person to read (untyped input: never shown to a
/// session); control characters as `?`, a line end as ` ⏎ `.
#[cfg(feature = "client")]
fn role_held() -> Output {
    let held = daneel_client::held_prompts();
    let offset = daneel_client::clock::utc_offset_cached();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let mut text = String::new();
    for h in &held {
        let shown: String = h
            .text
            .chars()
            // a control character, or one that draws nothing or turns the text (zero widths, bidi): `?`, so the person sees it is there
            .map(|c| {
                let hidden = matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}');
                if (c.is_control() && c != '\n') || hidden { '?' } else { c }
            })
            .collect::<String>()
            .replace('\n', " ⏎ ");
        let told = if h.told { " (told)" } else { "" };
        text.push_str(&format!(
            "{} {} {}{told}: {shown}\n",
            daneel_client::clock::short(h.at, now, offset),
            h.session,
            h.kind
        ));
    }
    if held.is_empty() {
        text.push_str("nothing held\n");
    }
    let json: Vec<Value> = held
        .iter()
        .map(|h| {
            Value::object([
                ("session", Value::from(h.session.as_str())),
                ("kind", Value::from(h.kind.as_str())),
                ("at", Value::Int(h.at)),
                ("text", Value::from(h.text.as_str())),
                ("told", Value::Bool(h.told)),
            ])
        })
        .collect();
    Output::ok(text, Value::object([("held", Value::Array(json))]))
}

/// `daneel role`: each configured role, its mark, and who holds it (newest first), as the running service knows it.
#[cfg(feature = "client")]
fn role_list(a: &Args) -> Result<Output, Error> {
    let c = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let held = daneel_client::role_list_now(&c, &runtime)?;
    let mut text = String::new();
    let mut roles = Vec::with_capacity(c.roles.len());
    for d in &c.roles {
        let mine: Vec<&daneel_client::Holder> = held.iter().filter(|h| h.role == d.name).collect();
        let kind = if d.one { "one holder" } else { "many" };
        if mine.is_empty() {
            text.push_str(&format!("{} ({}, {kind}): nobody\n", d.name, d.mark));
        }
        for h in &mine {
            let at = h.at.as_ref().map_or_else(
                || "not shown by any poll".to_owned(),
                |(host, server, pane)| format!("{host} {server} {pane}"),
            );
            let sure = if h.confirmed { "" } else { " (not confirmed)" };
            text.push_str(&format!(
                "{} ({}, {kind}): {} {at}{sure}\n",
                d.name, d.mark, h.conversation
            ));
        }
        let json: Vec<Value> = mine
            .iter()
            .map(|h| {
                let (host, server, pane) = h.at.as_ref().map_or(
                    (Value::Null, Value::Null, Value::Null),
                    |(host, server, pane)| {
                        (
                            Value::from(host.as_str()),
                            Value::from(server.as_str()),
                            Value::Int(i64::from(*pane)),
                        )
                    },
                );
                Value::object([
                    ("conversation", Value::from(h.conversation.as_str())),
                    ("since_ms", Value::Int(h.since as i64)),
                    ("confirmed", Value::Bool(h.confirmed)),
                    ("host", host),
                    ("server", server),
                    ("pane", pane),
                ])
            })
            .collect();
        roles.push(Value::object([
            ("role", Value::from(d.name.as_str())),
            ("mark", Value::from(d.mark.as_str())),
            ("holders", Value::from(if d.one { "one" } else { "many" })),
            ("hold", Value::Bool(d.hold)),
            ("held_by", Value::from(json)),
        ]));
    }
    Ok(Output::ok(
        text,
        Value::object([("roles", Value::from(roles))]),
    ))
}

/// `daneel role HOST SERVER PANE ROLE on|off`.
#[cfg(feature = "client")]
fn role_pane(
    a: &Args,
    host: &str,
    server: &str,
    pane: &str,
    role: &str,
    on: bool,
) -> Result<Output, Error> {
    let c = load(a)?;
    if !c.enabled_hosts().any(|h| h.name == host) {
        return Err(usage(format!("no host {host:?} in the configuration")));
    }
    server_id(server)?;
    let pane = pane_number(pane)?;
    let machine = c
        .enabled_hosts()
        .find(|h| h.name == host)
        .map_or(host, |h| h.label());
    let done = role_set(&c, host, server, pane, role, on);
    // a remote pill's Role ▸ runs this from a run-shell, which shows nothing: said as a toast to that client, as the tab's
    role_told(&c, machine, role, on, &done);
    done.map(|(out, _)| out)
}

/// What came of a role's change, said as a toast to the client that chose it (`DANEEL_CLIENT`, a menu's), its machine's label first.
#[cfg(feature = "client")]
fn role_told(
    c: &config::Config,
    machine: &str,
    role: &str,
    on: bool,
    done: &Result<(Output, bool), Error>,
) {
    let Some(client) = daneel_client::own::whose(c) else {
        return;
    };
    use daneel_client::toast::Kind;
    let said = if on { "role on" } else { "role off" };
    let (kind, said) = match done {
        Ok((_, true)) => (Kind::Result, format!("{machine} · {role} · {said}")),
        Ok((_, false)) => (
            Kind::Result,
            format!("{machine} · {role} · {said} · kept: its agent takes no roles"),
        ),
        Err(e) => (Kind::Failure, e.message.clone()),
    };
    daneel_client::own::tell(c, &client, kind, "role", &said);
}

/// `daneel role @WINDOW ROLE on|off`: the pane that tab shows (tab_pane), as the tab menu's Role ▸ sends it; said as a toast to the client
/// that chose it, its machine's label first, as `daneel private @WINDOW` does.
#[cfg(feature = "client")]
fn role_tab(a: &Args, window: &str, role: &str, on: bool) -> Result<Output, Error> {
    let c = load(a)?;
    let (name, server, pane) = match daneel_client::own::tab_pane(&c, window) {
        Ok(p) => p,
        Err(m) => {
            let e = usage(m);
            if let Some(client) = daneel_client::own::whose(&c) {
                daneel_client::own::tell(
                    &c,
                    &client,
                    daneel_client::toast::Kind::Failure,
                    "role",
                    &e.message,
                );
            }
            return Err(e);
        }
    };
    let machine = c
        .enabled_hosts()
        .find(|h| h.name == name)
        .map_or(name.as_str(), |h| h.label());
    let done = role_set(&c, &name, &server, pane, role, on);
    role_told(&c, machine, role, on, &done);
    done.map(|(out, _)| out)
}

/// What `daneel role` asks the running service, as the caller (`$TMUX`, `$TMUX_PANE`).
#[cfg(feature = "client")]
fn role_set(
    c: &config::Config,
    host: &str,
    server: &str,
    pane: u32,
    role: &str,
    on: bool,
) -> Result<(Output, bool), Error> {
    if !c.roles.iter().any(|d| d.name == role) {
        return Err(usage(format!(
            "no role {role:?} in the configuration (roles.<name>)"
        )));
    }
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller = daneel_client::role_caller(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    let reached = daneel_client::role_now(c, &runtime, caller, (host, server, pane), role, on)?;
    let word = if on { "on" } else { "off" };
    let note = if reached {
        ""
    } else {
        " (kept; that pane shows it once its machine's agent takes roles: not a streamed one, not one of before)"
    };
    Ok((
        Output::ok(
            format!("{host} {server} {pane} {role} {word}{note}\n"),
            Value::object([
                ("host", Value::from(host)),
                ("server", Value::from(server)),
                ("pane", Value::Int(i64::from(pane))),
                ("role", Value::from(role)),
                ("on", Value::Bool(on)),
                ("reached", Value::Bool(reached)),
            ]),
        ),
        reached,
    ))
}

/// `daneel private HOST SERVER PANE on|off`.
#[cfg(feature = "client")]
fn private_pane(
    a: &Args,
    host: &str,
    server: &str,
    pane: &str,
    how: &str,
) -> Result<Output, Error> {
    let c = load(a)?;
    if !c.enabled_hosts().any(|h| h.name == host) {
        return Err(usage(format!("no host {host:?} in the configuration")));
    }
    server_id(server)?;
    let pane = pane_number(pane)?;
    private(&c, host, server, pane, how).map(|(out, _)| out)
}

/// `daneel private @WINDOW [on|off]`: the pane that tab shows (tab_pane; the tab menu's item sends `on`; without a word, the toggle); said as a
/// toast to the client that chose it, its machine's label first: a view's tab with a pane of here active marks that pane, and the toast says so
/// (audit); a tab it cannot read is told too. Reads the tab and says to the client (tell), nothing more: the mark is the service's.
#[cfg(feature = "client")]
fn private_tab(a: &Args, window: &str, how: &str) -> Result<Output, Error> {
    let c = load(a)?;
    // a tab that cannot be read is said too: the menu drops what the item prints (audit)
    let done = daneel_client::own::tab_pane(&c, window)
        .map_err(usage)
        .and_then(|(name, server, pane)| {
            let machine = c
                .enabled_hosts()
                .find(|h| h.name == name)
                .map_or(name.as_str(), |h| h.label());
            private(&c, &name, &server, pane, how)
                .map(|(out, said)| (out, format!("{machine} · {said}")))
        });
    if let Some(client) = daneel_client::own::whose(&c) {
        use daneel_client::toast::Kind;
        let (kind, said) = match &done {
            Ok((_, said)) => (Kind::Result, said.as_str()),
            Err(e) => (Kind::Failure, e.message.as_str()),
        };
        daneel_client::own::tell(&c, &client, kind, "private", said);
    }
    done.map(|(out, _)| out)
}

/// What `daneel private` asks the running service, as the caller (`$TMUX`, `$TMUX_PANE`): it marks that pane private, or takes its marks off;
/// what it is then, as a line and as the toast's words. Only the service's inbox and its file change; nothing reaches the pane. The toast's
/// words are short: a toast keeps 44 columns (toast.rs CELLS - 3, then …), and the machine's label goes before them, up to 12 columns and
/// " · " (the line's words, 44 columns, were cut by any label).
#[cfg(feature = "client")]
fn private(
    c: &config::Config,
    host: &str,
    server: &str,
    pane: u32,
    how: &str,
) -> Result<(Output, &'static str), Error> {
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let now = daneel_client::private_now(c, &runtime, private_caller(), host, server, pane, how)?;
    let (word, said, toast) = match now {
        daneel_client::Private::On => (
            "on",
            "private · the reviewer does not see its asks",
            "private · not for the reviewer",
        ),
        daneel_client::Private::Off => (
            "off",
            "not private · the reviewer sees its asks",
            "not private · reviewer sees it",
        ),
        daneel_client::Private::Group => (
            "group",
            "still private · its group is one of asks.private_groups",
            "still private · by its group",
        ),
    };
    Ok((
        Output::ok(
            format!("{host} {server} {pane} {said}\n"),
            Value::object([
                ("host", Value::from(host)),
                ("server", Value::from(server)),
                ("pane", Value::Int(i64::from(pane))),
                ("private", Value::from(word)),
            ]),
        ),
        toast,
    ))
}

/// `daneel wait [asks]`: the door other waits come in by (`wait state`, `wait done`): 0 with what came, 124 when the time is up, 1 when no
/// service answers. It never runs tmux, and sends nothing to any pane.
#[cfg(feature = "client")]
fn wait(a: &Args) -> Result<Output, Error> {
    let config = load(a)?;
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let var = |k: &str| std::env::var(k).ok();
    let caller =
        daneel_client::asks::caller_from(var("TMUX").as_deref(), var("TMUX_PANE").as_deref());
    // a private ask never comes to a caller the service withholds it from: it is not in what the service gives
    let got = daneel_client::asks::wait(
        || daneel_client::asks_now(&config, &runtime, caller).map(|l| (l.asks, l.next, l.withheld)),
        a.new,
        a.timeout.map(std::time::Duration::from_secs),
    )?;
    let now = unix_now();
    Ok(Output::ok(
        got.line(now),
        Value::object([("ask", got.json(now))]),
    ))
}

/// `daneel wait state HOST SERVER PANE --until STATES` and `daneel wait done HOST SERVER PANE`, in the door of `wait`: the state reached, one
/// line (`--json`: state, host, server, pane), exit 0; 8 (`not_known`) when the pane can no longer be known (its host silent, the pane
/// closed, another server), 124 when the time is up, 1 when no service answers, 2 on a wrong word or pane. Only the service is asked
/// (pane_wait::wait); nothing reaches the pane.
#[cfg(feature = "client")]
fn wait_state(
    a: &Args,
    host: &str,
    server: &str,
    pane: &str,
    until: &str,
) -> Result<Output, Error> {
    use daneel_client::pane_wait;
    let until = pane_wait::Until::parse(until)
        .ok_or_else(|| usage(format!("--until is a comma list of {}", pane_wait::WORDS)))?;
    let pane = pane_number(pane)?;
    let id = server
        .split_once('-')
        .and_then(|(p, t)| Some((p.parse::<u32>().ok()?, t.parse::<u64>().ok()?)))
        .ok_or_else(|| usage("SERVER is PID-START"))?;
    let server = format!("{}-{}", id.0, id.1);
    let config = load(a)?;
    if !config.enabled_hosts().any(|h| h.name == host) {
        return Err(usage(format!("no host {host:?} in the configuration")));
    }
    let runtime =
        runtime().ok_or_else(|| Error::new(Code::NoRuntimeDir, "XDG_RUNTIME_DIR is not set"))?;
    let state = pane_wait::wait(
        || daneel_client::pane_now(&config, &runtime, host, &server, pane),
        id,
        until,
        a.timeout.map(std::time::Duration::from_secs),
    )?;
    let word = pane_wait::word(state);
    Ok(Output::ok(
        format!("{word}\n"),
        Value::object([
            ("state", Value::from(word)),
            ("host", Value::from(host)),
            ("server", Value::from(server.as_str())),
            ("pane", Value::Int(i64::from(pane))),
        ]),
    ))
}

/// Whatever is wrong shows in the bar: there, an error message is as good as nothing.
#[cfg(feature = "client")]
fn status(a: &Args) -> Result<Output, Error> {
    let config = match load(a) {
        Err(e) if a.json => return Err(e),
        c => c.ok(),
    };
    let known = config.and_then(|c| daneel_client::status_line(&c, &runtime()?));
    let (text, exit) = match known {
        Some(l) => (l, Exit::Ok),
        None => (daneel_client::UNKNOWN.to_owned(), Exit::Error),
    };
    let data = Value::object([("line", Value::from(text.trim_end()))]);
    Ok(Output {
        json: if exit == Exit::Ok {
            envelope_ok(data)
        } else {
            envelope_err(&Error::new(Code::Unknown, "the service cannot say"))
        },
        text,
        exit,
    })
}

fn valid(c: &Config) -> Result<Output, Error> {
    #[cfg(feature = "client")]
    if c.inbox.is_some()
        && let Some(why) = daneel_client::inbox_folder_problem()
    {
        return Err(Error::new(Code::ConfigInvalid, why).at("inbox.url"));
    }
    let hosts = c.enabled_hosts().count();
    Ok(Output::ok(
        format!("the configuration is valid: {hosts} enabled hosts\n"),
        Value::object([("enabled_hosts", Value::Int(hosts as i64))]),
    ))
}

/// The first megabyte, if it is a file at all: anything else may never end.
fn ssh_names(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut b = Vec::new();
    if std::fs::metadata(file)?.is_file() {
        std::fs::File::open(file)?
            .take(1 << 20)
            .read_to_end(&mut b)?;
    }
    Ok(b)
}

/// The settings popup's ssh offers (board 40's add host, as `init --detect`): the ssh names found, minus the hosts configured now, this
/// machine, and the ones detect leaves out (git); names that cannot be a host's are offered as ssh only. With how many included files were
/// not read. ssh.config (-F) is read when the configuration sets one.
#[cfg(feature = "client")]
fn ssh_offers(dir: &Path) -> (Vec<String>, usize) {
    let c = config::Layers::load(dir).and_then(|l| l.config()).ok();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    // ssh.config is an absolute path (the configuration refuses any other)
    let file = match c.as_ref().and_then(|c| c.ssh_config.as_deref()) {
        Some(f) => Some(PathBuf::from(f)),
        None => home.map(|h| h.join(".ssh/config")),
    };
    let ssh = file.and_then(|f| ssh_names(&f).ok()).unwrap_or_default();
    let found = here::detect_literals(&daneel_sys::hostname(), &ssh);
    let me = c.as_ref().and_then(|c| c.self_name.clone());
    let known: Vec<&str> = c
        .iter()
        .flat_map(|c| c.hosts.iter().map(|h| h.name.as_str()))
        .collect();
    let mut out: Vec<String> = found
        .hosts
        .iter()
        .filter(|(name, alias)| {
            !known.contains(&name.as_str())
                && me.as_deref() != Some(name)
                && me.as_deref() != Some(alias)
        })
        .map(|(_, alias)| alias.clone())
        .collect();
    // detect's unfit names are cleaned text: only those the configuration would accept as an ssh value
    out.extend(
        found
            .unfit
            .iter()
            .filter(|u| me.as_deref() != Some(u.as_str()) && config::ssh_name_ok(u))
            .cloned(),
    );
    (out, found.not_read)
}

/// Board 42 A: no configuration file at all where it is looked for (not one that is broken, nor one given with --config, nor no HOME).
#[cfg(feature = "client")]
fn first_run(a: &Args, e: &Error) -> bool {
    e.code == Code::ConfigMissing && a.config.is_none() && config::dir().is_some()
}

/// Board 42's setup popup, in this terminal (the panel's popup, or a shell's).
#[cfg(feature = "client")]
fn setup(step: usize) -> Result<Output, Error> {
    let ssh = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".ssh/config"))
        .and_then(|f| ssh_names(&f).ok())
        .unwrap_or_default();
    let found = here::detect_resolving(&daneel_sys::hostname(), &ssh);
    let dir = dir()?;
    // a machine that is configured draws with its theme; one that is not (or whose file does not load) with DARK
    if let Ok(c) = config::Layers::load(&dir).and_then(|l| l.config()) {
        daneel_client::install_theme(&c.theme);
    }
    daneel_client::lang::install_in(&dir);
    daneel_tui::setup_popup(&dir, found, runtime().as_deref(), step)?;
    Ok(Output::ok(String::new(), Value::Null))
}

/// Board 42's `init --detect --write`: the proposal written, every host off, and what to do next.
fn init_write() -> Result<Output, Error> {
    let ssh = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".ssh/config"))
        .and_then(|f| ssh_names(&f).ok())
        .unwrap_or_default();
    let found = here::detect_resolving(&daneel_sys::hostname(), &ssh);
    let file = daneel_core::detect::write(&dir()?, &found)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let shown = |f: &Path| match &home {
        Some(h) if h.is_absolute() && f.starts_with(h) => {
            format!("~/{}", f.strip_prefix(h).unwrap_or(f).display())
        }
        _ => f.display().to_string(),
    };
    let local_file = file.with_file_name("local.toml");
    let next = match found.hosts.first() {
        Some((n, _)) => {
            format!(
                "next: daneel config set hosts.{n}.enabled true --scope shared · then daneel doctor"
            )
        }
        None => "next: add a host with daneel config set hosts.NAME.ssh ALIAS · then daneel doctor"
            .to_owned(),
    };
    let has_local = found.self_name.is_some();
    let json = Value::object([
        ("file", Value::from(file.display().to_string())),
        ("hosts", Value::Int(found.hosts.len() as i64)),
        (
            "local",
            if has_local {
                Value::from(local_file.display().to_string())
            } else {
                Value::Null
            },
        ),
    ]);
    // this machine's name and preset went to local.toml (ANSWER d5d-self-name)
    let mut text = format!("wrote {} · {} · shared\n", shown(&file), found.written());
    if has_local {
        text.push_str(&format!(
            "wrote {} · [self] name · never synced\n",
            shown(&local_file)
        ));
    }
    text.push_str(&next);
    text.push('\n');
    Ok(Output::ok(text, json))
}

/// What cannot be read is as good as not there.
fn detect() -> Output {
    let ssh = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".ssh/config"))
        .and_then(|f| ssh_names(&f).ok())
        .unwrap_or_default();
    let host = daneel_sys::hostname();
    let found = here::detect_resolving(&host, &ssh);
    let toml = found.to_toml();
    let list = |v: Vec<String>| Value::Array(v.into_iter().map(Value::from).collect());
    let hosts = found.hosts.into_iter().map(|(name, alias)| {
        Value::object([("name", Value::from(name)), ("ssh", Value::from(alias))])
    });
    let json = Value::object([
        ("self", found.self_name.map_or(Value::Null, Value::from)),
        ("hosts", Value::Array(hosts.collect())),
        ("unfit", list(found.unfit)),
        (
            "left_out",
            Value::Array(
                found
                    .left_out
                    .iter()
                    .map(|(n, why)| {
                        Value::object([
                            ("name", Value::from(n.as_str())),
                            ("why", Value::from(*why)),
                        ])
                    })
                    .collect(),
            ),
        ),
        ("not_read", Value::Int(found.not_read as i64)),
        ("not_read_files", list(found.not_read_files)),
        ("toml", Value::from(toml.as_str())),
    ]);
    Output::ok(toml, json)
}

fn actions() -> Output {
    let text = ACTIONS
        .iter()
        .map(|a| format!("{}  {}\n", a.id, a.summary))
        .collect();
    let json = ACTIONS
        .iter()
        .map(|a| {
            Value::object([
                ("id", Value::from(a.id)),
                (
                    "args",
                    Value::Array(a.args.iter().map(|&x| Value::from(x)).collect()),
                ),
                ("risk", Value::from(a.risk.name())),
                ("summary", Value::from(a.summary)),
                ("panel", Value::Bool(a.panel)),
            ])
        })
        .collect();
    Output::ok(text, Value::Array(json))
}

fn errors() -> Output {
    let text = Code::ALL
        .iter()
        .map(|c| format!("{}  {}  {}\n", c.exit() as u8, c.name(), c.doc()))
        .collect();
    let json = Code::ALL
        .iter()
        .map(|c| {
            Value::object([
                ("code", Value::from(c.name())),
                ("exit", Value::Int(c.exit() as i64)),
                ("doc", Value::from(c.doc())),
            ])
        })
        .collect();
    Output::ok(text, Value::Array(json))
}

#[cfg(all(test, feature = "client"))]
mod tests {
    use super::*;

    /// The refusal of --dry-run says which commands take it.
    #[test]
    fn a_refused_dry_run_names_the_commands_that_take_it() {
        assert_eq!(
            dry_run_refused(),
            "--dry-run goes with config set, config unset, config import, snooze, unsnooze, new, restart, group send and select send"
        );
        let a = args(["ls", "--dry-run"].map(OsString::from).to_vec()).expect("parsed");
        assert_eq!(run(&a).err().map(|e| e.message), Some(dry_run_refused()));
    }

    /// HELP's usage block has paste and send-file with each of send-file's forms (the audit of the send-file popup found neither).
    #[test]
    fn help_names_paste_and_send_file() {
        let usage = &HELP[..HELP
            .find("\n\n--dry-run")
            .expect("the usage block ends before it")];
        for want in [
            "\n  paste NAME SERVER PANE ",
            "\n  send-file NAME SERVER PANE -- FILE ",
            "--no-paste NAME -- FILE",
            "--popup NAME SERVER PANE, --popup @WINDOW",
        ] {
            assert!(usage.contains(want), "{want:?} not in HELP");
        }
    }

    /// HELP's --dry-run line names each command that takes it, and those only: each one it names is let through, and every other command
    /// of HELP's usage block, wherever it stands in a line, is refused.
    #[test]
    fn help_names_the_commands_that_take_dry_run() {
        let line = HELP
            .split("\n\n")
            .find(|p| p.starts_with("--dry-run goes with "))
            .expect("HELP has the --dry-run line");
        let list =
            &line["--dry-run goes with ".len()..line.find(':').expect("a colon after the list")];
        let named: Vec<Vec<&str>> = list
            .split([',', '\n'])
            .flat_map(|p| p.split(" and "))
            .map(|c| c.split_whitespace().collect::<Vec<_>>())
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(named.len(), 9, "{named:?}");
        for c in &named {
            assert!(
                takes_dry_run(c),
                "HELP names {c:?}, which refuses --dry-run"
            );
        }
        // Both ways, at every word of the usage block, so also a command in the middle of a line (`hide HOST, show HOST`), after a `;` or on
        // a line of its description, each side of a `|` by itself: it takes --dry-run exactly when it begins as one that the line names. A
        // word of prose read as a command does no harm: both sides are asked the same.
        let usage = &HELP[..HELP
            .find("\n\n--dry-run")
            .expect("the usage block ends before it")];
        let mut read: Vec<[&str; 2]> = Vec::new();
        for l in usage.lines() {
            let words: Vec<&str> = l
                .split_whitespace()
                .map(|w| w.trim_matches([',', ';', ':', '.', '(', ')', '[', ']', '`']))
                .collect();
            for (i, w) in words.iter().enumerate() {
                let next = words.get(i + 1).copied().unwrap_or("");
                for first in w.split('|') {
                    read.extend(next.split('|').map(|second| [first, second]));
                }
            }
        }
        for c in &read {
            let said = named.iter().any(|n| c.starts_with(n));
            assert_eq!(
                takes_dry_run(c),
                said,
                "{c:?}: HELP's --dry-run line says {said}"
            );
        }
        for c in [
            ["ls", "--format"],
            ["doctor", "--host"],
            ["seen", "--all"],
            ["config", "get"],
            ["show", "HOST"],
            ["unsnooze", "HOST"],
            ["group", "unfold"],
            ["select", "clear"],
            ["menu", "bar"],
            ["menu", "tab-host"],
            ["version", "help"],
        ] {
            assert!(read.contains(&c), "{c:?} not read from HELP");
        }
    }

    /// `daneel paste NAME`: any NAME of the configuration, this machine's own too; `host` (view, open) still refuses it.
    #[test]
    fn paste_takes_this_machines_own_name_and_refuses_an_unknown_one() {
        let json = br#"{"self":{"name":"host-a"},"hosts":{"host-b":{}}}"#;
        let c = daneel_core::config::from_value(daneel_json::parse_bytes(json).unwrap()).unwrap();
        assert!(any_host(&c, "host-a").is_ok_and(|h| h.local));
        assert!(any_host(&c, "host-b").is_ok_and(|h| !h.local));
        assert!(any_host(&c, "host-z").is_err());
        assert!(host(&c, "host-a").is_err());
    }
}
