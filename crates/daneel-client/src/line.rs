//! What a shell or tmux reads as a command, and text that tmux shows: made here and nowhere else (audit of 2026-12-21, R3: quotes glued by hand
//! ran what was in a folder's name in fish, and tmux expanded what was in an alias). Whoever opens a popup or a menu takes a `ShellLine` or a
//! `TmuxLine`; the one way to make either from a string is `of_the_bar`, for the commands that the bar's own configuration has in its options.
//! Not made here: what nix/tmux writes, the hooks of agent/daneel-agent (ids only), own.rs `seen`'s set-option for if-shell (an id), a host's command
//! line for ssh (daneel-core's quote.rs).
//!
//! Measured on tmux 3.8, with `a#b c##d e#[bg=red]f g##[h #{pid} i###j k###[l` arriving whole each time:
//! - an expansion halves a run of `#`, but leaves one directly before `[` as it is, whatever its length;
//! - what tmux draws (a menu's labels and title, a message, a prompt's -p) has one more reading, in which `#[` is a style and every run of
//!   `#` is halved; `display-message -l` is not expanded, but drawn all the same;
//! - an argv of display-popup is not expanded, one of run-shell (-C or not) once; a menu's item is expanded once before it is parsed, and a
//!   run-shell in it once more; command-prompt expands -I and -p once, and as a date
//!   too: `%H` is the hour in them and `%%` a %.

use daneel_core::quote;
use std::fmt::Write as _;

/// `s` as it is after `n` expansions.
fn expanded(s: &str, n: u32) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    let mut rest = s;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        let run = rest[at..].bytes().take_while(|b| *b == b'#').count();
        rest = &rest[at + run..];
        let times = if rest.starts_with('[') { run } else { run << n };
        out.extend(std::iter::repeat_n('#', times));
    }
    out.push_str(rest);
    out
}

/// `s` as plain text in what tmux draws after `n` expansions.
pub(crate) fn drawn(s: &str, n: u32) -> String {
    expanded(&s.replace('#', "##"), n)
}

/// One word of a tmux command: between "…", where \, ", $ and a first ~ are read (~ is a home directory there: cmd-parse.y, 3.7b; audit D4e:
/// `~dev` failed to parse, `~` became $HOME).
fn word(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    out.push('"');
    for c in s.chars() {
        // after a newline in "…" tmux drops the blanks and takes a # for a comment (cmd-parse.y, 3.8; audit of R3)
        if c == '\n' {
            out.push_str("\\n");
            continue;
        }
        if matches!(c, '\\' | '"' | '$' | '~') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The bar's picture for one client and its record (bar_layout.rs), as the command list that the layout's `if-shell -F "#{@daneel_rows}"`
/// runs: each value one word.
pub(crate) fn picture(client: &str, file: &str, option: &str, value: &str) -> String {
    format!(
        "refresh-client -t {} -P {} ; set-option -gq {} {}",
        word(client),
        word(file),
        word(option),
        word(value)
    )
}

/// A list of commands as one argument of `if-shell`, `;` between two left to separate them: onto `out`.
pub(crate) fn list(out: &mut String, words: &[String]) {
    for w in words {
        if !out.is_empty() {
            out.push(' ');
        }
        if w == ";" {
            out.push(';');
        } else {
            out.push_str(&word(w));
        }
    }
}

/// A command line for the shell that tmux starts (default-shell: sh, bash, zsh or fish), each word quoted for all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ShellLine(String);

impl ShellLine {
    pub(crate) fn new<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        ShellLine(quote::join(words))
    }

    /// The words that run `words` with `vars` (`NAME=value`) set, through `env`: env takes every word with a `=` before the program for one
    /// more variable, a program's path too (measured: a path with `=` in it ran nothing), so the program goes after `sh -c 'exec "$0" "$@"'`.
    pub(crate) fn env_words<'a>(vars: &[&'a str], words: &[&'a str]) -> Vec<&'a str> {
        let mut out = Vec::with_capacity(vars.len() + words.len() + 4);
        out.push("env");
        out.extend_from_slice(vars);
        out.extend(["sh", "-c", "exec \"$0\" \"$@\""]);
        out.extend_from_slice(words);
        out
    }

    /// `words` with nothing printed, whatever it prints or says on stderr, `fallback` where it fails, and a success whatever happens, for
    /// run-shell: tmux shows what a run-shell prints, and a failing one's command line, in view mode over the pane (audit: it took the person's
    /// keys). The whole in braces, the one form the run-shell guard (`quiet_enough`) takes; run-shell runs default-shell, and that form
    /// (braces, then the redirection and `|| :`) is silent and runs its fallback in sh, bash, zsh and fish 4.8.1 (measured, audit; tests:
    /// everything_arrives_whole, each shell).
    pub(crate) fn quiet<'a>(
        words: impl IntoIterator<Item = &'a str>,
        fallback: impl IntoIterator<Item = &'a str>,
    ) -> QuietLine {
        QuietLine(format!(
            "{{ {} || {} ; }} >/dev/null 2>&1 || :",
            quote::join(words),
            quote::join(fallback)
        ))
    }

    /// As an argument of display-popup, which expands nothing in it.
    pub(crate) fn into_arg(self) -> String {
        self.0
    }
}

/// A shell line that prints nothing and never fails, made only by `ShellLine::quiet`: what a run-shell whose command is built at run time may run
/// (`TmuxLine::shell_replacing`), which the run-shell guard (`every_run_shell_of_the_code_is_quiet`) cannot read in the source.
pub(crate) struct QuietLine(String);

#[cfg(test)]
impl QuietLine {
    /// A line as it is, for the test that shows a loud one takes the pane.
    pub(crate) fn loud(l: ShellLine) -> Self {
        QuietLine(l.0)
    }
}

/// What a variable of a line in the background is set to.
#[derive(Clone, Copy)]
pub(crate) enum Value<'a> {
    Text(&'a str),
    /// A format, expanded where the item or the prompt is chosen: what it gives is a client's name or number, which has nothing to quote.
    Format(&'static str),
}

/// What a Close or a Restart does to a tab once it is checked (bar_menu/close.rs), and the panel's Swap the two (group.rs `swap_on`): ids
/// only, nothing of anybody's text.
#[derive(Clone, Copy)]
pub(crate) enum Checked {
    Close {
        session: u32,
        window: u32,
    },
    Restart {
        pane: u32,
    },
    /// Swap two windows of a session, then select the one that was current.
    Swap {
        session: u32,
        one: u32,
        other: u32,
        current: u32,
    },
}

/// A command that tmux parses, escaped for the way it goes there: a menu's item, or the argument of `run-shell -C` in an argv.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TmuxLine(String);

impl TmuxLine {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The bar's own command for a popup, as its option has it: tmux's text, to be parsed as it stands after the item's expansion.
    /// ` @ARGS@` in it is where the panel's arguments go.
    pub(crate) fn of_the_bar(option: &str, args: PanelArgs) -> Self {
        let args = match args {
            PanelArgs::None => String::new(),
            PanelArgs::Asks => " asks".to_owned(),
            PanelArgs::Keys => " --keys".to_owned(),
            PanelArgs::Missed => " --missed".to_owned(),
            PanelArgs::Host(at) => format!(" --host @{at}"),
        };
        TmuxLine(expanded(&option.replace(" @ARGS@", &args), 1))
    }

    /// The branch of the `if-shell` whose check held. `ran` first: what the call prints says that it was this one.
    pub(crate) fn checked(act: Checked) -> Self {
        let mut s = String::from("display-message -p ran ; ");
        // writing into a String cannot fail
        let _ = match act {
            Checked::Close { session, window } => {
                write!(s, "kill-window -t '${session}:@{window}'")
            }
            Checked::Restart { pane } => write!(
                s,
                "kill-pane -a -t '%{pane}' ; respawn-pane -k -t '%{pane}' ; set-option -w -t '%{pane}' pane-border-status off"
            ),
            Checked::Swap {
                session,
                one,
                other,
                current,
            } => write!(
                s,
                "swap-window -d -s '${session}:@{one}' -t '${session}:@{other}' ; select-window -t '${session}:@{current}'"
            ),
        };
        TmuxLine(s)
    }

    /// `line` in the background, from a menu's item. Nothing of what it prints, nor a failure's status, reaches tmux: run-shell shows those over
    /// the active pane in view mode (hand check D4: an export's path took over an agent's pane).
    pub(crate) fn background(env: &[(&str, Value)], line: &ShellLine) -> Self {
        TmuxLine(format!("run-shell -b {}", word(&quiet(env, line, 2))))
    }

    /// A popup from a menu's item. Through run-shell -C, as display-popup does not expand #{client_name} (measured).
    pub(crate) fn popup(p: &Popup) -> Self {
        // its own words are read once more by tmux: within run-shell's
        TmuxLine(format!(
            "run-shell -C {}",
            word(&p.command("#{client_name}", None, 2))
        ))
    }

    /// `shell` run by the shell once the client's popup is gone (`display-popup -C`), for `run-shell -C` in an argv: that expands it once, and
    /// its inner run-shell the shell line once more (tests: everything_arrives_whole, "a shell later").
    pub(crate) fn shell_replacing(client: &str, shell: &QuietLine) -> Self {
        TmuxLine(format!(
            "display-popup -C -c {} ; run-shell -b {}",
            word(&expanded(client, 1)),
            word(&expanded(&shell.0, 2))
        ))
    }

    /// The same popup, for `run-shell -C` in an argv, on the client named.
    /// A popup on that client, in the place of its popup if one is there: on 3.8a display-popup on a client with a popup only changes that one's
    /// title and style (popup_present, cmd-display-menu.c), and `display-popup -C` first closes it; with none there it does nothing (measured).
    /// `columns`: that client's, read by the caller: a format here is expanded for run-shell's client, the most recently active one, which a
    /// narrower other client is now and then (audit of Peek's panel; tests: a_popup_later_is_as_wide_as_its_own_client).
    pub(crate) fn popup_replacing(p: &Popup, client: &str, columns: u32) -> Self {
        let who = expanded(client, 1);
        let mut s = format!("display-popup -C -c {} ; ", word(&who));
        s.push_str(&p.command(&who, Some(columns), 1));
        TmuxLine(s)
    }

    /// tmux's prompt with `shown` in it. What is typed goes into the variable `into` as it is (%%% quotes it for "…": measured on 3.7b and 3.8a,
    /// `a"b $(id) c;d \e ~f 'g' #{h}` arrived whole), and `line` runs in the background and takes it from there: no shell reads it.
    /// `client`: whose prompt, for `run-shell -C` in an argv; None in a menu's item, which is expanded as often and runs for its client.
    pub(crate) fn prompt(
        client: Option<&str>,
        (shown, asks): (&str, &str),
        into: (&str, Value),
        env: &[(&str, Value)],
        line: &ShellLine,
    ) -> Self {
        let shown = expanded(&shown.replace('%', "%%"), PROMPT_EXPANSIONS);
        Self::prompt_with(client, (&shown, asks), into, env, line)
    }

    /// A menu item's `prompt` with the group of the window `@window` already typed: a format reads it as the prompt opens, so no name is in
    /// the command.
    pub(crate) fn prompt_group(
        window: u32,
        asks: &str,
        into: (&str, Value),
        env: &[(&str, Value)],
        line: &ShellLine,
    ) -> Self {
        let name = format!("#{{W:#{{?#{{==:#{{window_id}},@{window}}},#{{@daneel_group}},}}}}");
        // the item's expansion leaves it for the prompt's own
        Self::prompt_with(None, (&expanded(&name, 1), asks), into, env, line)
    }

    /// `shown`: as tmux is to get it.
    fn prompt_with(
        client: Option<&str>,
        (shown, asks): (&str, &str),
        into: (&str, Value),
        env: &[(&str, Value)],
        line: &ShellLine,
    ) -> Self {
        // the prompt's own expansion of -I and -p, and that of the way to it; its template has none of its own, but its run-shell has
        let n = PROMPT_EXPANSIONS;
        let mut name = into.0.to_owned();
        match into.1 {
            Value::Text(t) => name.push_str(t),
            Value::Format(f) => name.push_str(f),
        }
        // the template as one "…" string, not a { } block: tmux keeps a block as its commands printed again, which lost the quotes around
        // %%% (measured on 3.7b: `a"b $(id) c` came to set-environment as three words, and daneel never saw it). A % of the line's own is not
        // one of the prompt's (%1, %%): in quotes as every word with a % is, they are closed and opened again after it.
        let run = quiet(env, line, n).replace('%', "%''");
        let template = format!(
            "set-environment -gh {name} \"%%%\" ; run-shell -b {}",
            word(&run)
        );
        let mut s = "command-prompt ".to_owned();
        if let Some(c) = client {
            let _ = write!(s, "-t {} ", word(&expanded(c, 1)));
        }
        // -l: -I is not cut at a comma (audit D4e)
        let _ = write!(
            s,
            "-l -I {} -p {} {}",
            word(shown),
            word(&drawn(&asks.replace('%', "%%"), n)),
            word(&template)
        );
        TmuxLine(s)
    }
}

/// How often a prompt's -I and -p are expanded on their way to the screen.
const PROMPT_EXPANSIONS: u32 = 2;

/// `NAME='…' … LINE`, silent, and never a failure to tmux; its text expanded `n` times, a format in it by the first.
fn quiet(env: &[(&str, Value)], line: &ShellLine, n: u32) -> String {
    let mut s = String::new();
    for (name, v) in env {
        let _ = match v {
            Value::Text(t) => write!(s, "{name}={} ", expanded(&quote::join([*t]), n)),
            Value::Format(f) => write!(s, "{name}='{f}' "),
        };
    }
    s.push_str(&expanded(&line.0, n));
    s.push_str(" >/dev/null 2>&1 || :");
    s
}

/// `line` in the background from an argv's `run-shell -b`, which expands its command once: what a menu's item of `TmuxLine::background`
/// runs, for a program that is not a menu (the long question's popup).
pub(crate) fn background_arg(env: &[(&str, Value)], line: &ShellLine) -> String {
    quiet(env, line, 1)
}

/// What the panel's popup command of the bar can be given.
#[derive(Clone, Copy)]
pub(crate) enum PanelArgs {
    None,
    Asks,
    Keys,
    /// On its missed list (the counts menu's Notifications…).
    Missed,
    /// The host at that place on the bar, 1 first.
    Host(usize),
}

/// A popup as the bar's (bar.nix `popup`), in the theme's colours.
pub(crate) struct Popup {
    /// -E -E: it closes with its program, unless that fails, to say why. Without, it stays when the program ends, and Escape or C-c closes it.
    pub(crate) closes: bool,
    /// In percent of the client; all of it under 80 columns (board 48).
    pub(crate) wide: u8,
    pub(crate) height: u32,
    /// Plain text, drawn as it is: a `#` of it is no format (Peek's names a window of another machine).
    pub(crate) title: Option<std::borrow::Cow<'static, str>>,
    /// DANEEL_CLIENT is set for its program.
    pub(crate) named: bool,
    pub(crate) line: ShellLine,
}

impl Popup {
    /// Its options but for the client's, each as it is to arrive after `n` expansions before display-popup's own.
    fn options(&self, width: String, n: u32) -> Vec<(&'static str, String)> {
        use daneel_core::theme;
        let c = |v: u32| format!("#{v:06x}");
        let mut a = vec![
            ("-b", "rounded".to_owned()),
            (
                "-S",
                format!("fg={},bg={}", c(theme::ui()), c(theme::panel())),
            ),
            (
                "-s",
                format!("bg={},fg={}", c(theme::panel()), c(theme::text())),
            ),
        ];
        a.push(("-w", width));
        a.push(("-h", format!("{}%", self.height)));
        // -T is a format, and then drawn, which reads a ## as one # once more (measured on 3.8a: `##{x` came as `#{x` at one expansion)
        if let Some(t) = &self.title {
            a.push(("-T", format!(" {} ", drawn(t, n + 1))));
        }
        a
    }

    /// display-popup's own arguments, for a client named, with a width in percent: a format there is "width invalid" (measured on 3.8).
    pub(crate) fn argv(self, client: &str, pane: Option<&str>, width: u32) -> Vec<String> {
        let mut a = vec![
            "display-popup".to_owned(),
            "-c".to_owned(),
            client.to_owned(),
        ];
        if let Some(p) = pane {
            a.extend(["-t".to_owned(), p.to_owned()]);
        }
        if self.closes {
            a.extend(["-E".to_owned(), "-E".to_owned()]);
        }
        for (flag, v) in self.options(format!("{width}%"), 0) {
            a.extend([flag.to_owned(), v]);
        }
        if self.named {
            a.extend(["-e".to_owned(), format!("DANEEL_CLIENT={client}")]);
        }
        a.push(self.line.into_arg());
        a
    }

    /// As a command that is expanded `n` times before display-popup has it. `who`: the client, ready for that.
    /// `columns`: of the client named (`-c who`), or none for a menu item's own client, whose width the format reads.
    fn command(&self, who: &str, columns: Option<u32>, n: u32) -> String {
        let mut s = "display-popup ".to_owned();
        if columns.is_some() {
            let _ = write!(s, "-c {} ", word(who));
        }
        if self.closes {
            s.push_str("-E -E ");
        }
        // measured on 3.7b: a client of 70 columns got a popup of 70, one of 100 got the percentage; a menu item's own client is the format's
        let wide = match columns {
            Some(columns) => format!("{}%", if columns < 80 { 100 } else { self.wide }),
            None => format!("#{{?#{{e|<|:#{{client_width}},80}},100%,{}%}}", self.wide),
        };
        for (flag, v) in self.options(wide, n) {
            // the first expansion is for the width; a colour's # is before no letter that tmux knows
            let _ = write!(s, "{flag} {} ", word(&v));
        }
        if self.named {
            let _ = write!(s, "-e {} ", word(&format!("DANEEL_CLIENT={who}")));
        }
        s.push_str(&word(&expanded(&self.line.0, n)));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use daneel_lab::Server;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// Each thing that a shell, fish or tmux reads as more than itself.
    const HOSTILE: &str =
        "a'b\"c$HOME`id`\\d\\'e;f #{pid} #[bg=red]g ##{x ##[y #(id) %1 %H %% %%% ~ {z} \\";

    /// tmux reads what comes after a newline between quotes in its own way.
    const LINES: &str = "a\n  b\n#c\n#[d\n\n\te";

    #[test]
    fn what_the_rules_make() {
        assert_eq!(expanded("a#b ##{ #[ ###[x #", 1), "a##b ####{ #[ ###[x ##");
        assert_eq!(expanded("a#b #[", 2), "a####b #[");
        assert_eq!(drawn("#b #[x", 0), "##b ##[x");
        assert_eq!(drawn("#b #[x", 1), "####b ##[x");
        assert_eq!(word("~dev"), r#""\~dev""#);
        assert_eq!(word(r#"a"b $x\"#), r#""a\"b \$x\\""#);
    }

    /// The lines of a source with a command for tmux to parse in a string: its name (or, with an option after it, its short one) at the start of
    /// a string, or after `;`, `{` or a quote in one. An argv has the name alone in its string.
    fn glued(source: &str) -> Vec<&str> {
        const NAMES: [&str; 23] = [
            "pipe-pane ",
            "rename-window ",
            "rename-session ",
            "set-option ",
            "set-environment ",
            "display-message ",
            "kill-window ",
            "kill-pane ",
            "kill-session ",
            "new-session ",
            "bind-key ",
            "send-keys ",
            "switch-client ",
            "run-shell ",
            "display-popup ",
            "display-menu ",
            "command-prompt ",
            "confirm-before ",
            "if-shell ",
            "new-window ",
            "split-window ",
            "respawn-pane ",
            "set-hook ",
        ];
        const SHORT: [&str; 9] = [
            "run '",
            "run {",
            "run -",
            "popup -",
            "menu -",
            "confirm -",
            "if -",
            "neww -",
            "splitw -",
        ];
        let code = source
            .split("#[cfg(test)]\nmod tests")
            .next()
            .unwrap_or(source);
        let has = |l: &str| {
            NAMES.iter().chain(&SHORT).any(|n| {
                l.match_indices(n).any(|(at, _)| {
                    let before = l[..at].trim_end_matches(' ');
                    before.ends_with(['"', ';', '{', '\''])
                })
            })
        };
        let lines = code.lines().filter(|l| !l.trim_start().starts_with("//"));
        lines.filter(|l| has(l)).collect()
    }

    fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for f in std::fs::read_dir(dir).expect("a directory") {
            let f = f.expect("a file").path();
            if f.is_dir() {
                sources(&f, out);
            } else if f.extension().is_some_and(|e| e == "rs") {
                out.push(f);
            }
        }
    }

    /// R3: such a command is made in this file only. It sees the names above at a command's place in one string; not another command's name, nor
    /// what is put together from pieces.
    #[test]
    fn no_other_file_builds_a_command() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for c in std::fs::read_dir(&crates).expect("crates") {
            let c = c.expect("a crate").path();
            // the lab is for tests
            if c.join("src").is_dir() && !c.ends_with("daneel-lab") {
                sources(&c.join("src"), &mut files);
            }
        }
        assert!(files.len() > 60, "{} files read", files.len());
        for f in files
            .iter()
            .filter(|f| !f.ends_with("daneel-client/src/line.rs"))
        {
            let text = std::fs::read_to_string(f).expect("read");
            let mut found = glued(&text);
            // constants of the bar's (bar.rs: two, and SEEN_HOOKS, which is what nix/tmux loads), and `seen` and `unseen` with an id (own.rs)
            let known = [
                r##""run-shell -b \"#{@daneel_rows}\"","##,
                // remote.rs, a remote mark changed: the layout, the same constant as a String
                r##""run-shell -b \"#{@daneel_rows}\"".to_owned(),"##,
                // group.rs, after its move: the bar's saver, no data in it
                r##""run-shell -b \"#{@daneel_save}\"","##,
                r##"const LAYOUT: &str = "run-shell -b \"#{@daneel_rows}\"";"##,
                r#""set-environment -gu DANEEL_FRAME","#,
                // bar.rs, HOVER_RUN: runs the hover's bind or unbind list from its option by name, a constant
                r##""run-shell -C \"#{?#{DANEEL_HOVER},#{@daneel_hv_bind},#{@daneel_hv_unbind}}\"";"##,
                // select.rs, the value of its if-shell: a constant
                r#""set-environment -gu DANEEL_SEL","#,
                // bar_menu.rs, open_rename's if-shell: a constant
                r#""set-environment -gu DANEEL_RENAMES","#,
                // select.rs, `clear`: the layout for the picture, a constant
                r##""run-shell -b \"#{@daneel_rows} wheel\"","##,
                r#""unbind-key -q -n Escape ; set-environment -gu DANEEL_ESC","#,
                // select.rs, DANEEL_ESC's marks: constants
                r#""if-shell -F '#{==:#{DANEEL_ESC},0}' 'set-environment -gu DANEEL_ESC'","#,
                r#"Some(false) => ("set-environment -gh DANEEL_ESC 0", ""),"#,
                r#""set-environment -gu DANEEL_ESC","#,
                r#""set-hook -g '","#,
                // bar.rs, SEEN_HOOKS and wclaude_sync: the most urgent pane state, written from constants and pane ids only
                r####"r##"if -F "#{!=:#{E:@daneel_tab_urgent},#{@daneel_wclaude}}" { if -F "#{E:@daneel_tab_urgent}" { set -wF @daneel_wclaude "#{E:@daneel_tab_urgent}" } { set -wu @daneel_wclaude } }"##"####,
                r####"r##"[13]' 'if -F "#{?#{==:#{window_panes},1},#{==:#{@claude},done},#{m:*done*,#{P:#{@claude} }}}" { if -F "#{&&:#{!:#{@daneel_host}},#{&&:#{!:#{m:*daneel* view *,#{pane_start_command}}},"##,"####,
                r####"r##"#{L:#{?#{&&:#{==:#{client_session},#{session_name}},#{&&:#{!:#{client_control_mode}},#{m:*focused*,#{client_flags}}}},1,}}}}" { run-shell -C "#{P:#{?#{&&:#{==:#{@claude},done},#{&&:#{||:#{pane_active},#{!:#{window_zoomed_flag}}},#{!:#{m:*daneel* view *,#{pane_start_command}}}}},set -p -t #{pane_id} @claude idle ; ,}}" ; "##,"####,
                r#"let idle = format!("set-option -p -t {id} @claude idle");"#,
                r#"let set = format!("set-option -p -t {id} @claude done ; display-message -p UNSEEN-SET");"#,
                // the paste (own.rs): a buffer's name, a pane id and this call's nonce, never the text, which goes on stdin
                // split in two: whole, it is a key press to tests/guards.rs (a_new_key_press_names_its_screen)
                concat!(
                    r#"let paste = format!("paste"#,
                    r#"-buffer -d -p -b {b} -t {id} ; display-message -p PASTED-{k}");"#
                ),
                // prefix_keys.rs: `keys apply` sources bind-key lines into the prefix table. A key is one of keymap::tmux_key's words
                // (escaped_key for tmux's own), a note goes through `quoted`, a command is tmux's own printing of it or the bar's
                // `@daneel_key_*_cmd`, and `_was` runs from its option by name: no text of a pane or a host in any of them
                r#"l.push_str("bind-key ");"#,
                r##"let _ = writeln!(l, "run-shell -C \"#{{{}}}\"", option(a, "was"));"##,
                r#"let _ = writeln!(l, "bind-key -T prefix {key} {{ {} }}", o.cmd);"#,
                // prefix_keys.rs: prefixes that the old bar's lines and a `_was` are matched with, which build nothing
                r#"let mut r = was.strip_prefix("bind-key ")?;"#,
                r##"let popup = "if-shell -F \"#{e|<|:#{client_width},140}\" { run-shell -C \"display-popup -E -E -b rounded ";"##,
                r#"if let Some(rest) = command.strip_prefix("run-shell -b \"DANEEL_CLIENT='#{client_name}' ") {"#,
                r##"let menu = "set-environment -Fgh DANEEL_TAB \"#{window_id}\" \\; display-menu -O ";"##,
                // doctor.rs held_line: a line for the person to read and type, never run here; pane ids, the agent's own words and the socket
                r####"format!("set-option -pu -t %{pane} remain-on-exit")"####,
                r####"format!("set-option -p -t %{pane} remain-on-exit {own}")"####,
                r####""warn  hold: pane %{pane} keeps remain-on-exit on after a restart or move whose end was not answered or did not end in its wait, so that its Claude, should it end later, leaves the pane and its text; once you have seen it, give it back: {tmux} {back} \\; set-option -pu -t %{pane} @daneel_hold_exit""####,
            ];
            found.retain(|l| !known.contains(&l.trim()));
            assert!(found.is_empty(), "{}: {found:?}", f.display());
        }
        for by_hand in [
            r#"format!("run-shell -b '{p}'")"#,
            r#"format!("popup -E '{p}'")"#,
            r#"format!("if-shell -F 1 \"run-shell '{p}'\"")"#,
            r#"format!("set -g x y ; run-shell '{p}'")"#,
            r#"format!("confirm-before {p}")"#,
            r#"format!("new-window -n '{p}'")"#,
            r#"format!("pipe-pane '{p}'")"#,
            r#"format!("run '{p}'")"#,
            r#"format!("set-option -g @x '{p}'")"#,
            r#"format!("bind-key x '{p}'")"#,
        ] {
            assert_eq!(glued(by_hand).len(), 1, "{by_hand}");
        }
        assert!(glued("[\"run-shell\", \"-b\", x]\n// \"run-shell y\"").is_empty());
    }

    /// A run-shell's command that runs a program, quiet as tmux sees it: what such a program prints, or its failure, tmux puts over the active
    /// pane in view mode, which takes the keys typed next (measured on 3.8a; nix/tmux/bar.nix `guarded`). The rule of bar-check.sh's
    /// `unquiet` for the configuration: a guarded option's call, `{ … ; } >/dev/null 2>&1 || :`, or one simple command and that tail.
    fn quiet_enough(c: &str) -> bool {
        const TAIL: &str = " >/dev/null 2>&1 || :";
        let guarded = ["#{@daneel_rows}", "#{@daneel_save}", "#{@daneel_away}"];
        if guarded
            .iter()
            .any(|g| c == *g || c.strip_prefix(g).is_some_and(|r| r.starts_with(' ')))
        {
            return true;
        }
        let Some(head) = c.strip_suffix(TAIL) else {
            return false;
        };
        if head.starts_with("{ ") && head.ends_with(" ; }") {
            return true;
        }
        // formats and '…' out: what is left is the shell's
        let mut s = head.to_owned();
        while let Some(at) = s.find("#{") {
            let mut depth = 0;
            let mut end = None;
            for (i, ch) in s[at..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(at + i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { return false };
            s.replace_range(at..=end, "F");
        }
        let mut plain = String::new();
        let mut inside = false;
        let mut chars = s.chars();
        while let Some(ch) = chars.next() {
            if ch == '\'' {
                inside = !inside;
            } else if !inside && ch == '\\' {
                // \' between two quoted parts: a quote, no shell
                chars.next();
            } else if !inside {
                plain.push(ch);
            }
        }
        !inside && !plain.contains([';', '&', '|', '`']) && !plain.contains("$(")
    }

    #[test]
    fn the_quiet_rule_tells_them_apart() {
        for ok in [
            "#{@daneel_rows}",
            "#{@daneel_rows} wheel",
            "#{@daneel_save}",
            "{ echo a; false ; } >/dev/null 2>&1 || :",
            "DANEEL_CLIENT='#{client_name}' /x/daneel seen '#{s|;|x:a}' >/dev/null 2>&1 || :",
        ] {
            assert!(quiet_enough(ok), "{ok}");
        }
        for bad in [
            "/x/daneel next",
            "/x/daneel next >/dev/null",
            "echo a; false >/dev/null 2>&1 || :",
            "echo a && true >/dev/null 2>&1 || :",
            "x | y >/dev/null 2>&1 || :",
            "x $(y) >/dev/null 2>&1 || :",
            "#{@daneel_rowsx}",
        ] {
            assert!(!quiet_enough(bad), "{bad}");
        }
        // quiet(): its words are quoted, so a ; or | in one is no command of its own
        let line = ShellLine::new(["/x/daneel", "a;b", "c|d", "it's"]);
        let q = quiet(&[("DANEEL_CLIENT", Value::Text("c 1"))], &line, 1);
        assert!(quiet_enough(&q), "{q}");
    }

    /// The run-shell on `lines[i]`: of tmux commands (-C), of a guarded option, made by `quiet`, or only matched against.
    fn known_run_shell(lines: &[&str], i: usize) -> bool {
        let t = lines[i].trim();
        let next = lines[i..(i + 4).min(lines.len())].join(" ");
        let before = lines[i.saturating_sub(8)..i].join(" ");
        let tmux = t.contains("run-shell -C") || next.contains("\"-C\"");
        // the command of `run-shell -b \"…\"` in a string, or of an argv's next word
        let literal = t
            .split_once("run-shell -b \\\"")
            .and_then(|(_, r)| r.split_once("\\\""))
            .map(|(c, _)| c.to_owned())
            .or_else(|| {
                next.split_once("\"-b\", \"")
                    .and_then(|(_, r)| r.split_once('"'))
                    .map(|(c, _)| c.to_owned())
            });
        let made_quiet = t.contains("quiet(")
            || (t.contains("run-shell -b {}") && before.contains("&QuietLine"))
            || (t.contains("run-shell -b {}") && before.contains("quiet("))
            || (t.contains("&arg") && before.contains("background_arg("));
        let matched = t.contains("strip_prefix(");
        tmux || matched || made_quiet || literal.as_deref().is_some_and(quiet_enough)
    }

    #[test]
    fn an_unknown_run_shell_is_seen() {
        for bad in [
            r#"tmux(config, &["run-shell", "-b", "/x/daneel next"])"#,
            r#"const X: &str = "run-shell -b \"/x/daneel next\"";"#,
            r#"let c = format!("run-shell -b '{p}'");"#,
        ] {
            assert!(!known_run_shell(&[bad], 0), "{bad}");
        }
        for good in [
            r##""run-shell -b \"#{@daneel_rows} wheel\"","##,
            r##"&["run-shell", "-b", "#{@daneel_rows}"],"##,
        ] {
            assert!(known_run_shell(&[good], 0), "{good}");
        }
    }

    /// Every run-shell of the workspace's code runs tmux commands (-C), a guarded option, or what `quiet` makes; one this test does not know
    /// is a failure until it is told here.
    #[test]
    fn every_run_shell_of_the_code_is_quiet() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for c in std::fs::read_dir(&crates).expect("crates") {
            let c = c.expect("a crate").path();
            if c.join("src").is_dir() && !c.ends_with("daneel-lab") {
                sources(&c.join("src"), &mut files);
            }
        }
        let mut seen = 0;
        for f in files
            .iter()
            .filter(|f| !f.to_string_lossy().ends_with("_tests.rs"))
        {
            let text = std::fs::read_to_string(f).expect("read");
            let code = text.split("#[cfg(test)]").next().unwrap_or(&text);
            let lines: Vec<&str> = code.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                let t = l.trim();
                if t.starts_with("//") || !t.contains("run-shell") {
                    continue;
                }
                seen += 1;
                assert!(
                    known_run_shell(&lines, i),
                    "{}:{}: a run-shell that may print or fail: {t}",
                    f.display(),
                    i + 1
                );
            }
        }
        assert!(seen > 15, "{seen} run-shell lines read");
    }

    /// The parts of the two ways to a client that is named: without them tmux takes the one used last (seen with two, audit of R3).
    #[test]
    fn a_client_that_is_named_is_named() {
        let p = Popup {
            closes: true,
            wide: 80,
            height: 60,
            title: None,
            named: true,
            line: ShellLine::new(["x"]),
        };
        let on = TmuxLine::popup_replacing(&p, "/dev/pts/7", 200);
        assert!(
            on.as_str().starts_with(
                "display-popup -C -c \"/dev/pts/7\" ; display-popup -c \"/dev/pts/7\" -E -E "
            ),
            "{on:?}"
        );
        assert!(
            on.as_str().contains("-e \"DANEEL_CLIENT=/dev/pts/7\""),
            "{on:?}"
        );
        let pid = ("X_", Value::Text("7"));
        let ask = TmuxLine::prompt(
            Some("/dev/pts/7"),
            ("a", "b"),
            pid,
            &[],
            &ShellLine::new(["x"]),
        );
        assert!(
            ask.as_str()
                .starts_with("command-prompt -t \"/dev/pts/7\" -l "),
            "{ask:?}"
        );
        let a = p.argv("/dev/pts/7", Some("%1"), 90);
        assert_eq!(
            a[..7],
            ["display-popup", "-c", "/dev/pts/7", "-t", "%1", "-E", "-E"]
        );
    }

    #[test]
    fn what_the_bars_panel_is_given() {
        let made = |a| TmuxLine::of_the_bar("P @ARGS@ #{x}", a).0;
        assert_eq!(made(PanelArgs::None), "P ##{x}");
        assert_eq!(made(PanelArgs::Asks), "P asks ##{x}");
        assert_eq!(made(PanelArgs::Keys), "P --keys ##{x}");
        assert_eq!(made(PanelArgs::Missed), "P --missed ##{x}");
        assert_eq!(made(PanelArgs::Host(3)), "P --host @3 ##{x}");
    }

    /// A server, and a client of it in the pane of another one: menus, popups and prompts need somebody who looks.
    struct Seen {
        t: Server,
        eyes: Server,
        client: String,
    }

    impl Seen {
        fn new(name: &str, shell: &Path) -> Self {
            let t = Server::start(name);
            let eyes = Server::start(&format!("{name}e"));
            t.ok(&[
                "set-option",
                "-g",
                "default-shell",
                &shell.to_string_lossy(),
            ]);
            t.ok(&["set-option", "-g", "display-time", "4000"]);
            eyes.ok(&["resize-window", "-t", "lab:0", "-x", "200", "-y", "50"]);
            let attach = format!(
                "env -u TMUX TERM=xterm-256color tmux -u -S {} attach",
                t.sock()
            );
            eyes.ok(&["respawn-pane", "-k", "-t", "lab:0", &attach]);
            let client = t.wait(&["list-clients", "-F", "#{client_name}"], |c| {
                !c.trim().is_empty()
            });
            let client = client.trim().to_owned();
            Seen { t, eyes, client }
        }

        fn screen(&self, what: &str) -> String {
            let see = ["capture-pane", "-p", "-t", "lab:0"];
            self.eyes.wait(&see, |s| s.contains(what))
        }

        fn keys(&self, keys: &[&str]) {
            self.eyes
                .ok(&[&["send-keys", "-t", "lab:0"], keys].concat());
        }

        /// Nothing over the pane any more: a program is done before its popup goes, and tmux opens none over one that is there, without a word
        /// (6 of 20 slowed rounds).
        fn clear(&self) {
            let see = ["capture-pane", "-p", "-t", "lab:0"];
            self.eyes.wait(&see, |s| !s.contains(['╭', '┌']));
        }

        /// The item chosen from a menu of its own.
        fn choose(&self, run: &TmuxLine) {
            self.clear();
            let label = drawn(&format!("choose {HOSTILE}"), 1);
            let menu = [
                "display-menu",
                "-c",
                &self.client,
                &label,
                "x",
                run.as_str(),
            ];
            let mut c = self.t.command();
            let mut c = c.args(menu).spawn().expect("tmux");
            self.screen(&format!("choose {HOSTILE}"));
            self.keys(&["Enter"]);
            c.wait().expect("the menu to close");
        }
    }

    /// What the program was given: its client, then each argument.
    fn given(out: &Path, how: &str) -> Vec<String> {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(s) = std::fs::read_to_string(out)
                && let Some(s) = s.strip_suffix("end\0")
            {
                std::fs::remove_file(out).expect("remove");
                return s.split_terminator('\0').map(str::to_owned).collect();
            }
            assert!(Instant::now() < end, "{how}: the program did not run");
            std::thread::sleep(Duration::from_millis(10)); // sleep: a poll for the program's file
        }
    }

    /// A popup later is as wide as its own client is: 80 % of a client of 200 columns, with a client of 60 the most recently active (audit of
    /// Peek's panel: the width was read for run-shell's client, the most recently active one, and the wide client got 100 %).
    #[test]
    fn a_popup_later_is_as_wide_as_its_own_client() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let s = Seen::new("pwide", Path::new("/bin/sh"));
        let attach = format!(
            "env -u TMUX TERM=xterm-256color tmux -u -S {} attach",
            s.t.sock()
        );
        s.eyes.ok(&["new-window", "-d", "-t", "lab:1", &attach]);
        s.eyes
            .ok(&["resize-window", "-t", "lab:1", "-x", "60", "-y", "30"]);
        let names = s.t.wait(&["list-clients", "-F", "#{client_name}"], |c| {
            c.lines().count() == 2
        });
        let narrow = names
            .lines()
            .find(|c| *c != s.client)
            .expect("the other client")
            .to_owned();
        // the narrow one is the most recently active: a key of its own
        daneel_lab::until(
            "the narrow client the current one",
            Duration::from_secs(5),
            Duration::from_millis(50),
            || {
                s.eyes.press_when("lab:1", "$", &[" "]);
                let now = s.t.ok(&["display-message", "-p", "#{client_name}"]);
                if now.trim() == narrow {
                    Ok(())
                } else {
                    Err(now)
                }
            },
        );
        let p = Popup {
            closes: false,
            wide: 80,
            height: 50,
            title: Some("wide".into()),
            named: false,
            line: ShellLine::new(["true"]),
        };
        let on = TmuxLine::popup_replacing(&p, &s.client, 200);
        s.t.ok(&["run-shell", "-b", "-C", on.as_str()]);
        let seen = s.screen("wide");
        let top = seen.lines().find(|l| l.contains('╭')).expect("its border");
        // ╭ to ╮: the window's dots of the other client's size go on after it
        let from = top.chars().position(|c| c == '╭').expect("╭");
        let to = top.chars().position(|c| c == '╮').expect("╮");
        let w = to + 1 - from;
        assert_eq!(w, 160, "80 % of 200:\n{seen}");
        s.eyes.press_when("lab:0", "wide", &["Escape"]);
        s.clear();
    }

    /// R3: a program and an argument with everything in their names, by each way there is, for each shell.
    #[test]
    fn everything_arrives_whole() {
        if !daneel_lab::tmux_present() {
            return;
        }
        let path = std::env::var_os("PATH").expect("PATH");
        for shell in ["sh", "bash", "zsh", "fish"] {
            let found = std::env::split_paths(&path)
                .map(|p| p.join(shell))
                .find(|p| p.exists());
            let Some(shell_at) = found else {
                assert!(
                    std::env::var_os("DANEEL_REQUIRE_SHELLS").is_none(),
                    "no {shell} on PATH"
                );
                continue;
            };
            arrives(shell, &shell_at);
        }
    }

    fn arrives(shell: &str, at: &Path) {
        let s = Seen::new(&format!("line{shell}"), at);
        let (dir, out) = (s.t.root().join(HOSTILE), s.t.root().join("out"));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let program = dir.join("say");
        let text = format!(
            "#!/bin/sh\n[ \"$1\" = ask ] && set -- \"$@\" \"$(tmux -S '{}' show-environment -gh TYPED_7)\"\nprintf '%s\\0' \"$DANEEL_CLIENT\" \"$@\" end >'{1}.new'\nmv '{1}.new' '{1}'\n",
            s.t.sock(),
            out.display()
        );
        daneel_lab::write_program(&program, &text);
        let program = program.to_str().expect("UTF-8");
        let line = || ShellLine::new([program, "arg", HOSTILE, LINES]);
        let popup = || Popup {
            closes: true,
            wide: 80,
            height: 60,
            title: Some("t".into()),
            named: true,
            line: line(),
        };
        let client = s.client.as_str();
        let want = [client, "arg", HOSTILE, LINES];
        let who = [("DANEEL_CLIENT", Value::Format("#{client_name}"))];

        s.choose(&TmuxLine::background(&who, &line()));
        assert_eq!(given(&out, "an item"), want, "{shell}: an item");
        s.choose(&TmuxLine::background(
            &[("DANEEL_CLIENT", Value::Text(HOSTILE))],
            &line(),
        ));
        assert_eq!(
            given(&out, "an item's variable"),
            [HOSTILE, "arg", HOSTILE, LINES],
            "{shell}"
        );
        s.choose(&TmuxLine::popup(&popup()));
        assert_eq!(
            given(&out, "an item's popup"),
            want,
            "{shell}: an item's popup"
        );
        s.clear();
        let on = TmuxLine::popup_replacing(&popup(), client, 200);
        s.t.ok(&["run-shell", "-b", "-C", on.as_str()]);
        assert_eq!(given(&out, "a popup later"), want, "{shell}: a popup later");
        s.clear();
        let argv = popup().argv(client, None, 80);
        s.t.ok(&argv.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(given(&out, "a popup"), want, "{shell}: a popup");

        // a shell line later, as the panel's Close… asks (own::ask_later): quiet, its fallback where it fails, and nothing over the pane
        // either way; the same line not quiet takes the pane (the check can fail)
        let env = format!("DANEEL_CLIENT={client}");
        let later = |l: &QuietLine| {
            s.clear();
            let on = TmuxLine::shell_replacing(client, l);
            s.t.ok(&["run-shell", "-b", "-C", on.as_str()]);
        };
        let quiet = ShellLine::env_words(&[&env], &[program, "arg", HOSTILE, LINES]);
        later(&ShellLine::quiet(quiet, ["false"]));
        assert_eq!(given(&out, "a shell later"), want, "{shell}: a shell later");
        let in_mode = ["display-message", "-p", "-t", "lab:0", "#{pane_in_mode}"];
        let fails = ["sh", "-c", "echo out; echo err >&2; exit 2"];
        later(&ShellLine::quiet(fails, [program, "fell", HOSTILE]));
        assert_eq!(
            given(&out, "its fallback"),
            ["", "fell", HOSTILE],
            "{shell}"
        );
        later(&ShellLine::quiet(fails, ["false"]));
        later(&QuietLine::loud(ShellLine::new([program, "last"])));
        assert_eq!(given(&out, "after"), ["", "last"], "{shell}");
        std::thread::sleep(Duration::from_millis(300)); // sleep: what must not come, view mode from the line before
        assert_eq!(
            s.t.ok(&in_mode).trim(),
            "0",
            "{shell}: a quiet line took the pane"
        );
        later(&QuietLine::loud(ShellLine::new(fails)));
        s.t.wait(&in_mode, |m| m.trim() == "1");
        s.t.ok(&["copy-mode", "-q", "-t", "lab:0"]);

        // a popup in the place of one that is there (the panel's, not gone yet): on 3.8a display-popup alone only retitled that one, and
        // what was asked for never ran (audit of Peek's panel)
        let lingers = Popup {
            title: Some("lingers".into()),
            line: ShellLine::new(["sleep", "100"]),
            ..popup()
        };
        s.clear();
        let argv = lingers.argv(client, None, 80);
        let mut gone = s.t.command().args(&argv).spawn().expect("spawn tmux");
        s.screen("lingers");
        let on = TmuxLine::popup_replacing(&popup(), client, 200);
        s.t.ok(&["run-shell", "-b", "-C", on.as_str()]);
        assert_eq!(
            given(&out, "a popup in the place of one"),
            want,
            "{shell}: a popup in the place of one"
        );
        let _ = gone.wait();

        // a title is plain text, a format or a style of it drawn as it is, both ways (Peek's names a window of another machine)
        const TITLE: &str = "T #{pid} ##{x #[bg=red] %H $HOME";
        // its program writes nothing: `out` is the next step's
        let titled = || Popup {
            closes: false,
            title: Some(TITLE.into()),
            line: ShellLine::new(["true"]),
            ..popup()
        };
        s.clear();
        let on = TmuxLine::popup_replacing(&titled(), client, 200);
        s.t.ok(&["run-shell", "-b", "-C", on.as_str()]);
        s.eyes.press_when("lab:0", TITLE, &["Escape"]);
        s.clear();
        // display-popup from an argv waits for its popup to go, which this one does by Escape only
        let argv = titled().argv(client, None, 80);
        let mut waits = s.t.command().args(&argv).spawn().expect("spawn tmux");
        s.eyes.press_when("lab:0", TITLE, &["Escape"]);
        assert!(waits.wait().expect("wait").success());

        // a prompt: what is in it, and what is typed
        let asks = ShellLine::new([program, "ask", HOSTILE, LINES]);
        for later in [false, true] {
            let how = if later {
                "a prompt later"
            } else {
                "an item's prompt"
            };
            let named = [("DANEEL_CLIENT", Value::Text(client))];
            let shown = HOSTILE.replace("$HOME", "$H");
            let p = TmuxLine::prompt(
                later.then_some(client),
                (&shown, "ask #{pid} #[bg=red] %H %%:"),
                ("TYPED_", Value::Text("7")),
                if later { &named } else { &who },
                &asks,
            );
            s.clear();
            if later {
                s.t.ok(&["run-shell", "-b", "-C", p.as_str()]);
            } else {
                s.choose(&p);
            }
            let all = format!("ask #{{pid}} #[bg=red] %H %%:{shown}");
            s.screen(&all);
            s.keys(&["Enter"]);
            let typed = format!("TYPED_7={shown}");
            assert_eq!(
                given(&out, how),
                [client, "ask", HOSTILE, LINES, &typed],
                "{shell}: {how}"
            );
        }

        // what tmux draws
        s.clear();
        s.t.ok(&[
            "display-message",
            "-c",
            client,
            "-l",
            "--",
            &drawn(HOSTILE, 0),
        ]);
        s.screen(HOSTILE);
    }
}
