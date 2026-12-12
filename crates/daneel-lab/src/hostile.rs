use std::path::Path;

/// Text that a window's owner, another machine or a paste may hold, for every surface that shows it or passes it on: what tmux would read
/// as a command, a format, a style, a target or an option; what a shell would run; what a terminal would act on; what reorders or hides
/// text; long and double-width text; what reads as a path. `canary`: a path that exists afterwards only if something ran one of them.
pub fn hostile(canary: &Path) -> Vec<String> {
    let c = canary.display();
    let mut v = vec![
        format!("$(touch {c}.sh)"),
        format!("`touch {c}.bq`"),
        format!("#(touch {c}.fmt)"),
        format!("x; run-shell 'touch {c}.cmd'"),
        format!("x \\; run-shell 'touch {c}.cmd2'"),
    ];
    for s in [
        "%9",
        "#[bg=red]bold",
        "#{pane_id}",
        "##{?1,a,b}",
        "a\nb",
        "a\tb",
        "\x1f\x1e",
        "\x1b]52;c;Y2FuYXJ5\x07",
        "\x1b[2J\x1b[H",
        "\u{9b}31mC1",
        "\u{202e}txt.exe",
        "\u{2066}iso\u{2069}",
        "zero\u{200b}width",
        "日本語の名前",
        "e\u{301}",
        "-n",
        "--",
        "..",
        "../../etc",
    ] {
        v.push(s.to_owned());
    }
    v.push("x".repeat(300));
    v
}

/// What no line shown to a person may hold: what `hostile` puts there to act on a terminal or to reorder or hide text (daneel_proto's
/// `clean` replaces the same). A line end only between lines.
pub fn acts(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{e0000}'..='\u{e0fff}')
}
