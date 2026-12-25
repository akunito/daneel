//! A menu as `capture-pane -p` shows it: its rows, read between its borders.
#![allow(dead_code, reason = "each test file uses its own part")]

/// The menu whose top border holds `title`: each row's item without its key (`-` for a rule), and whether its bottom border is on the screen.
pub fn rows(seen: &str, title: &str) -> (Vec<String>, bool) {
    let lines: Vec<&str> = seen.lines().collect();
    let Some((top, left)) = lines.iter().enumerate().find_map(|(y, l)| {
        let at = l.find('╭')?;
        l[at..]
            .contains(title)
            .then(|| (y, l[..at].chars().count()))
    }) else {
        panic!("no menu titled {title:?}:\n{seen}");
    };
    let mut items = Vec::new();
    for l in &lines[top + 1..] {
        let row: String = l.chars().skip(left).collect();
        if row.starts_with('╰') {
            return (items, true);
        }
        if row.starts_with('├') {
            items.push("-".to_owned());
            continue;
        }
        let Some(inner) = row.strip_prefix('│') else {
            break;
        };
        let inner = inner.split('│').next().unwrap_or("").trim();
        // tmux writes an item's key after it, in brackets
        let label = match inner.rfind(" (") {
            Some(at) if inner.ends_with(')') => inner[..at].trim_end(),
            _ => inner,
        };
        items.push(label.to_owned());
    }
    (items, false)
}
