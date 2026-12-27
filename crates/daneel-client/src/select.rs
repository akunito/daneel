//! Choosing several tabs on the bar (nix/tmux/select.nix binds the clicks and draws them): `daneel select`.
//!
//! **The interface for what acts on a selection.** A client's selection is in the server's hidden variable `DANEEL_SEL`, records ` NAME@ID`
//! (a chosen tab), ` NAME^ID` (where a range begins) and ` NAME~HOST/SERVER/PANE` (another machine's session, a remote pill: remote.rs `key`),
//! NAME being `#{client_name}`, the whole value ending in a blank. Two ways to read it,
//! one call each: the format `#{E:@daneel_chosen}` (1 where the window it is expanded for is chosen by the client it is expanded for: a menu,
//! `#{W:…}`), and `daneel select ls CLIENT SESSION`, which prints the chosen windows of that session, one `@ID` a line, in the bar's order
//! (`ids` of `--json`). `daneel select clear CLIENT` ends it. A tab that was closed leaves a record that nothing matches. While any client
//! has something chosen, Escape is bound in the root table (select.nix says when not): whatever else writes `DANEEL_SEL` must end with
//! `ESC_OFF`'s condition, as `daneel select` does.
//! While it is bound, prefix then Esc from a client with nothing chosen reaches the pane's program, where tmux would drop it: a key that the
//! prefix table lacks is looked up in root (measured on 3.8a).
//!
//! Per client, measured on tmux 3.8a: there are no client options (server, session, window, pane), a format cannot build an option's name,
//! and a `client-detached` hook knows `#{hook_client}` (the name) but neither `client_pid` nor `client_created`: hence one variable, records
//! by name, and a hook that takes the name's records out. A variable and not an option: an option redraws every client (drag.nix's measure).
//! Each write is a format that the server evaluates against the value as it is then (`set-environment -F`), taking out this client's records
//! and adding its new ones: another client's click or detach in between is not undone. One client's clicks come one after another, as the
//! binding's `run-shell` without `-b` holds its queue (measured).

use daneel_core::{Code, Error};
use daneel_transport::{local_tmux_at, tmux_inside};
use std::fmt::Write as _;
use std::time::Duration;

const VAR: &str = "DANEEL_SEL";
const DEADLINE: Duration = Duration::from_secs(3);

/// One tab, adding or taking it out; or every tab from the last chosen to this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    One,
    Range,
}

/// What was clicked: a tab, or a group's name (its ordinal on the bar, `user|gN`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Tab(u32),
    Group(u32),
}

/// A tab of the session as the bar has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u32,
    pub index: u32,
    /// `@daneel_gi`: the group's place on the bar; none with no group, or with `bar.groups` off.
    pub group: Option<u32>,
    pub current: bool,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Selection {
    pub chosen: Vec<u32>,
    /// The last tab that was chosen one by one: a range begins there.
    pub anchor: Option<u32>,
    /// Other machines' sessions, `HOST/SERVER/PANE` (remote.rs `key`), each checked as it is read. Kept by every click on a tab; a range is
    /// of tabs alone.
    pub remote: Vec<String>,
}

/// The selection after a click on a remote pill whose key is `key`: Ctrl's or Alt's one takes it in or out again, a range's adds it (the bar's
/// order between tabs and other machines' pills is the layout's, which no click reads).
pub fn click_remote(sel: &Selection, how: How, key: &str) -> Selection {
    let mut next = sel.clone();
    match (how, next.remote.iter().position(|k| k == key)) {
        (How::One, Some(at)) => {
            next.remote.remove(at);
        }
        (_, Some(_)) => {}
        (_, None) => next.remote.push(key.to_owned()),
    }
    next
}

/// The bar's order: tabs of no group first, then each group, all by their number.
fn order(rows: &[Row]) -> Vec<u32> {
    let mut all: Vec<(u32, u32, u32)> = rows
        .iter()
        .map(|r| (r.group.map_or(0, |g| g.saturating_add(1)), r.index, r.id))
        .collect();
    all.sort_unstable();
    all.into_iter().map(|r| r.2).collect()
}

/// The selection after a click.
pub fn click(sel: &Selection, how: How, on: On, rows: &[Row]) -> Selection {
    let order = order(rows);
    let place = |id: u32| order.iter().position(|&o| o == id);
    let group: Vec<u32>;
    let targets: &[u32] = match on {
        On::Tab(id) if place(id).is_some() => &[id],
        On::Tab(_) => &[],
        On::Group(n) => {
            group = order
                .iter()
                .copied()
                .filter(|&id| rows.iter().any(|r| r.id == id && r.group == Some(n)))
                .collect();
            &group
        }
    };
    let mut next = sel.clone();
    let Some(&first) = targets.first() else {
        return next;
    };
    match how {
        How::One => {
            if targets.iter().all(|id| next.chosen.contains(id)) {
                next.chosen.retain(|id| !targets.contains(id));
            } else {
                add(&mut next.chosen, targets);
            }
            next.anchor = Some(first);
        }
        How::Range => {
            // nothing chosen, or the tab it began at is gone: from the current one
            let from = next
                .anchor
                .filter(|&a| !next.chosen.is_empty() && place(a).is_some())
                .or_else(|| rows.iter().find(|r| r.current).map(|r| r.id))
                .unwrap_or(first);
            let mut lo = place(from).unwrap_or(usize::MAX);
            let mut hi = place(from).unwrap_or(0);
            for n in targets.iter().filter_map(|&id| place(id)) {
                lo = lo.min(n);
                hi = hi.max(n);
            }
            add(&mut next.chosen, order.get(lo..=hi).unwrap_or(targets));
            next.anchor = Some(from);
        }
    }
    // a closed tab's id, or one of a session that the client has left: nothing shows it, and it would keep Escape bound
    next.chosen.retain(|&id| rows.iter().any(|r| r.id == id));
    if next.chosen.is_empty() {
        next.anchor = None;
    }
    next
}

fn add(chosen: &mut Vec<u32>, ids: &[u32]) {
    for &id in ids {
        if !chosen.contains(&id) {
            chosen.push(id);
        }
    }
}

/// This client's records in the variable's value.
pub fn parse(value: &str, client: &str) -> Selection {
    let mut sel = Selection::default();
    for record in value.split(' ') {
        let Some(rest) = record.strip_prefix(client) else {
            continue;
        };
        let id = |mark| rest.strip_prefix(mark).and_then(|n: &str| n.parse().ok());
        if let Some(chosen) = id('@') {
            sel.chosen.push(chosen);
        } else if let Some(anchor) = id('^') {
            sel.anchor = Some(anchor);
        } else if let Some(key) = rest.strip_prefix('~')
            && crate::remote::key_parts(key).is_some()
            && !sel.remote.iter().any(|k| k == key)
        {
            sel.remote.push(key.to_owned());
        }
    }
    sel
}

/// The value for `set-environment -F`: what is there less this client's records, then its new ones. A record's rest is digits or a remote key
/// (lower-case letters, digits, `-` and `/`), never a blank: the class stops at the next record (measured on 3.8a, a client `/dev/pts/1`
/// beside `/dev/pts/12`: only the first's records went).
fn written(client: &str, sel: &Selection) -> String {
    let name = client.replace('.', "[.]");
    let mut value = format!("#{{?#{{{VAR}}},#{{s| {name}[@^~][0-9a-z/-]*||:{VAR}}}, }}");
    if !sel.chosen.is_empty() {
        for id in &sel.chosen {
            let _ = write!(value, "{client}@{id} ");
        }
        if let Some(anchor) = sel.anchor {
            let _ = write!(value, "{client}^{anchor} ");
        }
    }
    for key in &sel.remote {
        let _ = write!(value, "{client}~{key} ");
    }
    value
}

/// A client's name as it can stand in a format and in the variable: a tty's path, or a control client's name.
pub(crate) fn checked(client: &str) -> Result<(), Error> {
    let ok = !client.is_empty()
        && client
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(Error::new(Code::Usage, "not a tmux client's name"))
    }
}

/// The server this runs in, and no other: a selection is a matter of the bar that was clicked.
fn here(args: &[&str]) -> Result<String, Error> {
    let socket = std::env::var_os("TMUX")
        .as_deref()
        .and_then(tmux_inside)
        .ok_or_else(|| Error::new(Code::Unknown, "not inside tmux"))?;
    local_tmux_at(&socket, args, DEADLINE)
        .ok_or_else(|| Error::new(Code::Unknown, "tmux did not answer"))
}

/// Unbinds Escape where it is ours (DANEEL_ESC 1; 0 is false) and no client has anything chosen (select.nix).
const ESC_OFF: &str = "#{&&:#{==:#{DANEEL_SEL},},#{DANEEL_ESC}}";

/// A root Escape that is not the selection's, from `list-keys -T root`.
fn foreign_escape(out: &str) -> bool {
    out.lines().any(|line| {
        line.starts_with("bind-key")
            && line.split_whitespace().skip_while(|w| *w != "root").nth(1) == Some("Escape")
            && !line.contains("@daneel_chosen")
    })
}

/// The variable's value and the session's tabs, in one call, and the root table where Escape is not ours (declined before too: a person may
/// have taken theirs back since). A blank between fields: a client with no UTF-8 locale gets a tab printed as _.
/// The last field is empty for a view that the bar leaves out (hidden: it has no line); such a tab is in no range.
fn read(session: &str) -> Result<(String, Vec<Row>, bool), Error> {
    let (value, rows, foreign, _) = read_all(session)?;
    Ok((value, rows, foreign))
}

/// `read`, and `DANEEL_RMT` too (remote.rs: the other machines' sessions on the bar), for a click on a remote pill.
fn read_all(session: &str) -> Result<(String, Vec<Row>, bool, String), Error> {
    let out = here(&[
        "display-message",
        "-p",
        "R#{DANEEL_RMT}",
        ";",
        "display-message",
        "-p",
        "S#{DANEEL_SEL}",
        ";",
        "list-windows",
        "-t",
        session,
        "-F",
        "W #{window_id} #{window_index} #{window_active} #{@daneel_gi} #{?#{@daneel_host},#{@daneel_gline},1}",
        ";",
        "if-shell",
        "-F",
        "#{!=:#{DANEEL_ESC},1}",
        "list-keys -T root",
    ])?;
    let (value, rows) = rows(&out);
    let rmt = out
        .lines()
        .find_map(|l| l.strip_prefix('R'))
        .unwrap_or("")
        .to_owned();
    Ok((value, rows, foreign_escape(&out), rmt))
}

fn rows(out: &str) -> (String, Vec<Row>) {
    let mut value = String::new();
    let mut rows = Vec::new();
    for line in out.lines() {
        if let Some(v) = line.strip_prefix('S') {
            v.clone_into(&mut value);
            continue;
        }
        if line.starts_with('R') {
            continue;
        }
        let mut f = line.split(' ').skip(1);
        let id = f.next().and_then(|w| w.strip_prefix('@')?.parse().ok());
        let index = f.next().and_then(|w| w.parse().ok());
        let (Some(id), Some(index)) = (id, index) else {
            continue;
        };
        let current = f.next() == Some("1");
        let group = f.next().and_then(|w| w.parse().ok());
        if f.next().is_some_and(|drawn| !drawn.is_empty()) {
            rows.push(Row {
                id,
                index,
                group,
                current,
            });
        }
    }
    (value, rows)
}

/// `free`: whether Escape is the selection's to bind if something is chosen after this; `None` after a `clear`, which has not read it. Where it
/// is a person's own, DANEEL_ESC 0 says so to what has no key table to read: a load of the bar's lines (bar.nix) binds only where it is unset.
fn write_back(client: &str, sel: &Selection, free: Option<bool>) -> Result<(), Error> {
    let value = written(client, sel);
    let (mark, on) = match free {
        // a mark of before is out, so that @daneel_esc_on, which asks for unset, binds
        Some(true) => (
            "if-shell -F '#{==:#{DANEEL_ESC},0}' 'set-environment -gu DANEEL_ESC'",
            "#{@daneel_esc_on}",
        ),
        Some(false) => ("set-environment -gh DANEEL_ESC 0", ""),
        None => ("", ""),
    };
    here(&[
        "set-environment",
        "-ghF",
        VAR,
        &value,
        ";",
        "if-shell",
        "-F",
        "#{==:#{DANEEL_SEL}, }",
        "set-environment -gu DANEEL_SEL",
        ";",
        "run-shell",
        "-C",
        mark,
        ";",
        "run-shell",
        "-C",
        on,
        ";",
        "if-shell",
        "-F",
        ESC_OFF,
        "unbind-key -q -n Escape ; set-environment -gu DANEEL_ESC",
        ";",
        // nothing chosen: no mark either
        "if-shell",
        "-F",
        "#{==:#{DANEEL_SEL},}",
        "set-environment -gu DANEEL_ESC",
        ";",
        "refresh-client",
        "-S",
        "-t",
        client,
    ])
    .map(|_| ())
}

/// A click that chooses: `range` is `#{mouse_status_range}` (`window`, `gN` on a group's name, `oI` on another machine's session: `hosts`
/// are the configuration's other machines, whose records alone are taken), `window` the one clicked.
pub fn clicked(
    how: How,
    client: &str,
    session: &str,
    range: &str,
    window: &str,
    hosts: &[&str],
) -> Result<(), Error> {
    checked(client)?;
    if let Some(id) = range.strip_prefix('o') {
        let (value, _, foreign, rmt) = read_all(session)?;
        let r = crate::remote::find(&rmt, id, hosts).map_err(|m| Error::new(Code::PaneGone, m))?;
        let next = click_remote(&parse(&value, client), how, &crate::remote::key(&r));
        return write_back(client, &next, Some(!foreign));
    }
    let number = |s: &str, sign| s.strip_prefix(sign).and_then(|n: &str| n.parse().ok());
    let on = if range == "window" {
        number(window, '@').map(On::Tab)
    } else {
        number(range, 'g').map(On::Group)
    };
    let Some(on) = on else {
        return Err(Error::new(Code::Usage, "neither a tab nor a group"));
    };
    let (value, rows, foreign) = read(session)?;
    let next = click(&parse(&value, client), how, on, &rows);
    write_back(client, &next, Some(!foreign))
}

/// The other machines' sessions that the client has chosen, `HOST/SERVER/PANE`, in the order they were chosen.
pub fn chosen_remote(client: &str) -> Result<Vec<String>, Error> {
    checked(client)?;
    let value = here(&["display-message", "-p", "#{DANEEL_SEL}"])?;
    Ok(parse(value.trim_end_matches('\n'), client).remote)
}

/// `chosen` and the other machines' sessions (`chosen_remote`), in one call.
pub fn chosen_both(client: &str, session: &str) -> Result<(Vec<String>, Vec<String>), Error> {
    checked(client)?;
    let (value, rows, _) = read(session)?;
    let sel = parse(&value, client);
    let tabs = order(&rows)
        .into_iter()
        .filter(|id| sel.chosen.contains(id))
        .map(|id| format!("@{id}"))
        .collect();
    Ok((tabs, sel.remote))
}

/// The windows of that session that the client has chosen, `@ID`, in the bar's order.
pub fn chosen(client: &str, session: &str) -> Result<Vec<String>, Error> {
    checked(client)?;
    let (value, rows, _) = read(session)?;
    let sel = parse(&value, client);
    Ok(order(&rows)
        .into_iter()
        .filter(|id| sel.chosen.contains(id))
        .map(|id| format!("@{id}"))
        .collect())
}

/// Ends the client's selection.
pub fn clear(client: &str) -> Result<(), Error> {
    checked(client)?;
    write_back(client, &Selection::default(), None)?;
    redraw()
}

/// The layout once more, for a change of DANEEL_SEL that is not a click: no hook fires on a variable, and the picture draws the chosen pills
/// (select.nix `redraw`, which a click's binding runs itself).
pub fn redraw() -> Result<(), Error> {
    here(&[
        "if-shell",
        "-F",
        "#{@daneel_rows}",
        "run-shell -b \"#{@daneel_rows} wheel\"",
    ])
    .map(|_| ())
}

/// The records ` NAME~KEY` of `value` (DANEEL_SEL as the layout read it) that `keep` does not keep: each `(NAME, KEY)`, once. `keep` is
/// given the client's name and the key's checked parts.
pub(crate) fn far_dropped(
    value: &str,
    mut keep: impl FnMut(&str, (&str, &str, u32)) -> bool,
) -> Vec<(&str, &str)> {
    let mut out: Vec<(&str, &str)> = Vec::new();
    for record in value.split(' ') {
        let Some((client, key)) = record.split_once('~') else {
            continue;
        };
        let Some(parts) = crate::remote::key_parts(key) else {
            continue;
        };
        if checked(client).is_ok() && !out.contains(&(client, key)) && !keep(client, parts) {
            out.push((client, key));
        }
    }
    out
}

/// At most this many records a layout takes out at once: the rest go at the next one.
const DROPS_MAX: usize = 32;

/// The layout's write of R6 (plans' B4): those records out of DANEEL_SEL, one `set-environment -F` each, a format that the server evaluates
/// against the value as it is then (a click in between is not undone: only the one record goes, never the client's whole set), then
/// what a click's write ends with: no variable where nothing is left, and Escape unbound where no client has anything chosen (ESC_OFF).
/// One command list, never split. Empty where nothing goes: a layout writes only on change. Measured on 3.8a (a lab server, 2026-12-27):
/// ` /dev/pts/1~host-b/100-200/7 ` taken out of ` /dev/pts/1~host-b/100-200/7 /dev/pts/1~host-b/100-200/70 /dev/pts/1@3
/// /dev/pts/12~host-b/100-200/7 ` left the other three as they were; with the rest taken out the variable, DANEEL_ESC and Escape were gone.
pub(crate) fn far_pruned(drops: &[(&str, &str)]) -> Vec<String> {
    let mut words: Vec<String> = Vec::with_capacity(drops.len().min(DROPS_MAX) * 5 + 14);
    for (client, key) in drops.iter().take(DROPS_MAX) {
        let name = client.replace('.', "[.]");
        words.extend([
            "set-environment".to_owned(),
            "-ghF".to_owned(),
            VAR.to_owned(),
            format!("#{{s| {name}~{key} | :{VAR}}}"),
            ";".to_owned(),
        ]);
    }
    if words.is_empty() {
        return words;
    }
    words.extend(
        [
            "if-shell",
            "-F",
            "#{||:#{==:#{DANEEL_SEL}, },#{==:#{DANEEL_SEL},}}",
            "set-environment -gu DANEEL_SEL",
            ";",
            "if-shell",
            "-F",
            ESC_OFF,
            "unbind-key -q -n Escape ; set-environment -gu DANEEL_ESC",
            ";",
            "if-shell",
            "-F",
            "#{==:#{DANEEL_SEL},}",
            "set-environment -gu DANEEL_ESC",
        ]
        .map(str::to_owned),
    );
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_keeps_only_the_tabs_that_are_there() {
        let was = Selection {
            chosen: vec![99, 4],
            anchor: Some(99),
            ..Selection::default()
        };
        let next = click(&was, How::One, On::Tab(5), &rows());
        assert_eq!(next.chosen, [4, 5]);
        assert_eq!(next.anchor, Some(5));
        // taken out again, nothing is left of the one that closed
        let was = Selection {
            chosen: vec![99],
            anchor: Some(99),
            ..Selection::default()
        };
        let out = click(
            &click(&was, How::One, On::Tab(5), &rows()),
            How::One,
            On::Tab(5),
            &rows(),
        );
        assert_eq!(out, Selection::default());
    }

    /// In the pattern a `.` would match any character, and so another client's record.
    #[test]
    fn a_dot_in_a_clients_name_is_only_a_dot() {
        let value = written("a.b", &Selection::default());
        assert!(value.contains("a[.]b[@^~]"), "{value}");
    }

    #[test]
    fn an_escape_that_is_not_the_selections_is_told() {
        let line = |key: &str, run: &str| format!("bind-key    -T root {key}  {run}\n");
        assert!(!foreign_escape("S \nW @1 0 1 0 1\n"));
        assert!(!foreign_escape(&line(
            "Escape",
            "if-shell -F \"#{W:#{E:@daneel_chosen}}\""
        )));
        assert!(foreign_escape(&line("Escape", "display-message Escape")));
        assert!(foreign_escape(
            &line("-r Escape", "display-message Escape").replace("-T root -r", "-r -T root")
        ));
        // another key that names it, or a command that says Escape
        assert!(!foreign_escape(&line("M-x", "display-message Escape")));
    }

    /// On the bar: 4 and 5 of no group, then group 0 (1, 2), then group 1 (3, 6): not the order of their numbers. 2 is current.
    const ROWS: [(u32, u32, Option<u32>); 6] = [
        (1, 0, Some(0)),
        (2, 1, Some(0)),
        (3, 2, Some(1)),
        (4, 3, None),
        (5, 4, None),
        (6, 5, Some(1)),
    ];

    fn rows() -> Vec<Row> {
        ROWS.iter()
            .map(|&(id, index, group)| Row {
                id,
                index,
                group,
                current: id == 2,
            })
            .collect()
    }

    fn sel(chosen: &[u32], anchor: Option<u32>) -> Selection {
        Selection {
            chosen: chosen.to_vec(),
            anchor,
            remote: Vec::new(),
        }
    }

    #[test]
    fn a_click_adds_a_tab_and_again_takes_it_out() {
        let rows = rows();
        let one = click(&Selection::default(), How::One, On::Tab(3), &rows);
        assert_eq!(one, sel(&[3], Some(3)));
        let two = click(&one, How::One, On::Tab(1), &rows);
        assert_eq!(two, sel(&[3, 1], Some(1)));
        assert_eq!(click(&two, How::One, On::Tab(3), &rows), sel(&[1], Some(3)));
        // the last one out: nothing is left, no place for a range to begin either
        assert_eq!(
            click(&one, How::One, On::Tab(3), &rows),
            Selection::default()
        );
    }

    #[test]
    fn a_range_goes_from_the_last_chosen_across_lines_and_groups() {
        let rows = rows();
        let from = sel(&[5], Some(5));
        // the bar's order is 4 5 | 1 2 | 3 6
        let got = click(&from, How::Range, On::Tab(3), &rows);
        assert_eq!(got, sel(&[5, 1, 2, 3], Some(5)));
        // backwards, and again from the same place: added to what there is
        let back = click(&got, How::Range, On::Tab(4), &rows);
        assert_eq!(back, sel(&[5, 1, 2, 3, 4], Some(5)));
    }

    #[test]
    fn a_range_with_nothing_chosen_begins_at_the_current_tab() {
        let got = click(&Selection::default(), How::Range, On::Tab(5), &rows());
        assert_eq!(got, sel(&[5, 1, 2], Some(2)));
        // and so does one whose place was closed
        let gone = sel(&[9], Some(9));
        let got = click(&gone, How::Range, On::Tab(1), &rows());
        assert_eq!(got, sel(&[1, 2], Some(2)));
    }

    #[test]
    fn a_header_takes_its_group_in_and_out() {
        let rows = rows();
        let some = sel(&[4, 6], Some(6));
        let all = click(&some, How::One, On::Group(1), &rows);
        assert_eq!(all, sel(&[4, 6, 3], Some(3)));
        assert_eq!(
            click(&all, How::One, On::Group(1), &rows),
            sel(&[4], Some(3))
        );
        // a group that is not there changes nothing
        assert_eq!(click(&some, How::One, On::Group(7), &rows), some);
    }

    #[test]
    fn a_range_to_a_header_takes_the_whole_group() {
        let got = click(&sel(&[5], Some(5)), How::Range, On::Group(1), &rows());
        assert_eq!(got, sel(&[5, 1, 2, 3, 6], Some(5)));
    }

    #[test]
    fn the_read_takes_the_tabs_the_bar_draws() {
        let out = "S a@1 \nW @1 0 1  1\nW @2 1 0 0 1\nW @3 2 0 1 \n";
        let (value, got) = super::rows(out);
        assert_eq!(value, " a@1 ");
        let row = |id, index, group, current| Row {
            id,
            index,
            group,
            current,
        };
        assert_eq!(got, [row(1, 0, None, true), row(2, 1, Some(0), false)]);
    }

    #[test]
    fn the_records_are_this_clients_alone() {
        let value = " /dev/pts/1@3 /dev/pts/12@4 /dev/pts/1^3 /dev/pts/1@7 ";
        assert_eq!(parse(value, "/dev/pts/1"), sel(&[3, 7], Some(3)));
        assert_eq!(parse(value, "/dev/pts/12"), sel(&[4], None));
        assert_eq!(parse("", "/dev/pts/1"), Selection::default());
    }

    /// Another machine's session is a record of its own, ` NAME~HOST/SERVER/PANE`, taken only whole and checked (remote.rs `key_parts`): one that
    /// anything on the server forged is nothing. A click on a tab keeps it, and a write puts it back. Negative: with the check in `parse`
    /// taken out, the forged keys below were taken.
    #[test]
    fn a_remote_session_is_a_record_of_its_own() {
        let value = " /dev/pts/1@3 /dev/pts/1~host-b/100-200/7 /dev/pts/12~host-c/1-2/3 /dev/pts/1~host-b/1#{pid}-2/7 /dev/pts/1~Host/1-2/3 /dev/pts/1~host-b/100-200/7 /dev/pts/1~a;b/1-2/3 ";
        let sel = parse(value, "/dev/pts/1");
        assert_eq!(sel.chosen, [3]);
        assert_eq!(sel.remote, ["host-b/100-200/7"]);
        assert_eq!(parse(value, "/dev/pts/12").remote, ["host-c/1-2/3"]);
        // a click on a tab keeps it
        let after = click(&sel, How::One, On::Tab(5), &rows());
        assert_eq!(after.remote, ["host-b/100-200/7"]);
        let w = written("/dev/pts/1", &after);
        assert!(
            w.ends_with("/dev/pts/1@3 /dev/pts/1@5 /dev/pts/1^5 /dev/pts/1~host-b/100-200/7 "),
            "{w}"
        );
        // Ctrl's click takes it out again, Shift's only adds
        let out = click_remote(&sel, How::One, "host-b/100-200/7");
        assert!(out.remote.is_empty() && out.chosen == [3]);
        assert_eq!(
            click_remote(&sel, How::Range, "host-b/100-200/7").remote,
            sel.remote
        );
        assert_eq!(
            click_remote(&out, How::Range, "host-c/1-2/3").remote,
            ["host-c/1-2/3"]
        );
        // remote alone is a selection: written, and cleared
        let only = click_remote(&Selection::default(), How::One, "host-c/1-2/3");
        assert!(written("/dev/pts/1", &only).ends_with(" }/dev/pts/1~host-c/1-2/3 "));
    }

    #[test]
    fn a_write_takes_out_this_clients_records_and_clearing_adds_none() {
        let keeps = "#{?#{DANEEL_SEL},#{s| /dev/pts/1[@^~][0-9a-z/-]*||:DANEEL_SEL}, }";
        assert_eq!(
            written("/dev/pts/1", &sel(&[3, 7], Some(3))),
            format!("{keeps}/dev/pts/1@3 /dev/pts/1@7 /dev/pts/1^3 ")
        );
        assert_eq!(written("/dev/pts/1", &Selection::default()), keeps);
    }
}
