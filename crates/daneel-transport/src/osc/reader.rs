//! What tmux takes from the filter's output, read from tmux's own parser tables rather than written by hand: data/tmux-input.table is
//! input.c's 17 state tables of the supported tmux, made by `table_of` below and checked against that input.c by
//! `the_table_is_the_supported_tmuxs` (DANEEL_TMUX_INPUT_C, set by the flake). The hand-written reader it replaces shared the filter's own
//! blind spot: it took every byte after an ESC that was not `]` or `P` back to text, so neither found that tmux stays in esc_enter over a C0
//! byte (an OSC 52 after `ESC 0x01` wrote this server's clipboard, measured 2026-12-25).

use std::sync::OnceLock;

const STAY: u8 = 255;
/// The table's file, as committed.
const FILE: &str = include_str!("../../data/tmux-input.table");

/// One state: its name, what its enter and exit run, and for each byte the next state (STAY: none) and the handler's index.
pub(super) struct State {
    name: String,
    enter: String,
    exit: String,
    next: [u8; 256],
    handler: [u8; 256],
}

pub(super) struct Table {
    handlers: Vec<String>,
    states: Vec<State>,
}

impl Table {
    fn index(&self, name: &str) -> u8 {
        let i = self.states.iter().position(|s| s.name == name);
        u8::try_from(i.unwrap_or_else(|| panic!("no state {name} in the table")))
            .expect("17 states")
    }
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| parse_file(FILE).expect("data/tmux-input.table"))
}

/// What tmux would do that the filter promises it does not: enter a DCS (every DCS goes, the passthrough among them), an APC, PM, SOS or
/// screen's rename string, or run an OSC whose number is 52. Read as one stream from ground; an ESC or an OSC that could still become 52
/// left open at the end counts (the next stream into the pane goes on from there), and so does one over tmux's buffer limit (tmux discards
/// it: reading more is the safe side).
pub(super) fn forbidden(out: &[u8]) -> Option<&'static str> {
    let t = table();
    let (osc, input) = (
        t.index("osc_string"),
        t.handlers.iter().position(|h| h == "input_input"),
    );
    let dcs = t.index("dcs_enter");
    let strings = [
        t.index("apc_string"),
        t.index("rename_string"),
        t.index("consume_st"),
    ];
    let mut s = t.index("ground");
    let mut buf: Vec<u8> = Vec::new();
    for &b in out {
        let st = &t.states[usize::from(s)];
        let (next, h) = (st.next[usize::from(b)], st.handler[usize::from(b)]);
        assert!(
            !t.handlers[usize::from(h)].ends_with('!'),
            "{} may keep tmux in {}: not read here",
            t.handlers[usize::from(h)],
            st.name
        );
        if s == osc && Some(usize::from(h)) == input {
            buf.push(b);
        }
        if next == STAY {
            continue;
        }
        if st.exit == "input_exit_osc" && is_52(&buf) {
            return Some("an OSC 52");
        }
        s = next;
        let st = &t.states[usize::from(s)];
        if st.enter == "input_enter_osc" {
            buf.clear();
        }
        if s == dcs {
            return Some("a DCS");
        }
        if strings.contains(&s) {
            return Some("a string");
        }
    }
    // the end is not an end for tmux: the next stream into the pane goes on from here. An ESC still open can begin an OSC, and an OSC whose
    // text is digits so far (or nothing) can still become 52, the number wrapping (audit: ESC ]5, ESC ], x ESC and x ESC 0x01, each with
    // its rest after, set a buffer on 3.8a)
    let open_52 = s == osc && (is_52(&buf) || buf.iter().all(u8::is_ascii_digit));
    (open_52 || s == t.index("esc_enter")).then_some("an OSC 52")
}

/// input_exit_osc's reading: a digit first, the number as a u_int (wrapping), then `;` or the end.
fn is_52(buf: &[u8]) -> bool {
    let n = buf.iter().take_while(|b| b.is_ascii_digit()).count();
    if n == 0 || !matches!(buf.get(n), None | Some(b';')) {
        return false;
    }
    let v = buf[..n].iter().fold(0u32, |v, d| {
        v.wrapping_mul(10).wrapping_add(u32::from(d - b'0'))
    });
    v == 52
}

/// The committed text: `tmux VERSION`, `handlers NAME…`, then for each state `state NAME ENTER EXIT` and `next` with 256 `NEXT,HANDLER`.
fn parse_file(text: &str) -> Result<Table, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    let _version = lines.next().ok_or("no version line")?;
    let handlers: Vec<String> = lines
        .next()
        .and_then(|l| l.strip_prefix("handlers "))
        .ok_or("no handlers line")?
        .split(' ')
        .map(str::to_owned)
        .collect();
    let mut states = Vec::new();
    while let Some(head) = lines.next() {
        let w: Vec<&str> = head.split(' ').collect();
        let ["state", name, enter, exit] = w[..] else {
            return Err(format!("not a state line: {head}"));
        };
        let row = lines
            .next()
            .and_then(|l| l.strip_prefix("next "))
            .ok_or("no next line")?;
        let (mut next, mut handler) = ([STAY; 256], [0u8; 256]);
        let cells: Vec<&str> = row.split(' ').collect();
        if cells.len() != 256 {
            return Err(format!("{name}: {} cells", cells.len()));
        }
        for (i, c) in cells.iter().enumerate() {
            let (n, h) = c.split_once(',').ok_or("a cell without a comma")?;
            next[i] = n.parse().map_err(|_| format!("{name}: {c}"))?;
            handler[i] = h.parse().map_err(|_| format!("{name}: {c}"))?;
        }
        states.push(State {
            name: name.to_owned(),
            enter: enter.to_owned(),
            exit: exit.to_owned(),
            next,
            handler,
        });
    }
    Ok(Table { handlers, states })
}

/// input.c's tables as the committed text, INPUT_STATE_ANYWHERE where a table names it. Entries that overlap are refused. A handler that can return non-zero (tmux then keeps its state) is marked `!` (3.8a: input_dcs_dispatch, inside a DCS).
fn table_of(src: &str, version: &str) -> Result<String, String> {
    // comments go first: one sits inside a state's definition (consume_st's, 3.8a)
    let src = &without_comments(src);
    let anywhere = src
        .split_once("#define INPUT_STATE_ANYWHERE \\\n")
        .and_then(|(_, r)| r.split_once("\n\n"))
        .ok_or("no INPUT_STATE_ANYWHERE")?
        .0
        .replace('\\', "");
    // the state definitions, in their order: name, enter, exit
    let mut defs: Vec<(String, String, String)> = Vec::new();
    for part in src
        .split("static const struct input_state input_state_")
        .skip(1)
    {
        let Some((head, body)) = part.split_once(" = {\n") else {
            continue;
        };
        let body = body.split_once("};").ok_or("a state without its end")?.0;
        let words: Vec<&str> = body
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|w| !w.is_empty())
            .collect();
        let [quoted, enter, exit, table] = words[..] else {
            return Err(format!("state {head}: {words:?}"));
        };
        if quoted.trim_matches('"') != head || table != format!("input_state_{head}_table") {
            return Err(format!("state {head}: {words:?}"));
        }
        defs.push((head.to_owned(), enter.to_owned(), exit.to_owned()));
    }
    if defs.len() != 17 {
        return Err(format!("{} states, not 17", defs.len()));
    }
    let names: Vec<&str> = defs.iter().map(|d| d.0.as_str()).collect();
    let mut handlers = vec!["NULL".to_owned()];
    let mut out = format!(
        "# input.c's state tables of tmux {version}: the next state of each byte (255: none) and its handler; made and checked by \
         crates/daneel-transport/src/osc/reader.rs (DANEEL_WRITE_TABLE=1 writes it again)\ntmux {version}\n"
    );
    let mut rows = String::new();
    for (name, enter, exit) in &defs {
        let marker =
            format!("static const struct input_transition input_state_{name}_table[] = {{\n");
        let body = src
            .split_once(marker.as_str())
            .and_then(|(_, r)| r.split_once("\n};"))
            .ok_or(format!("no table for {name}"))?
            .0
            .replace("INPUT_STATE_ANYWHERE,", &anywhere);
        let (mut next, mut handler): ([Option<u8>; 256], [u8; 256]) = ([None; 256], [0; 256]);
        for entry in body.split('{').skip(1) {
            let entry = entry
                .split_once('}')
                .ok_or(format!("{name}: an entry without its end"))?
                .0;
            let f: Vec<&str> = entry.split(',').map(str::trim).collect();
            let [first, last, h, st] = f[..] else {
                return Err(format!("{name}: {entry}"));
            };
            if first == "-1" {
                continue;
            }
            let num = |s: &str| {
                u16::from_str_radix(s.trim_start_matches("0x"), 16)
                    .map_err(|_| format!("{name}: {s}"))
            };
            let (first, last) = (num(first)?, num(last)?);
            if h != "NULL" && !handlers.iter().any(|x| x.trim_end_matches('!') == h) {
                // marked: tmux may keep its state there, which the next state does not say (the reader stops before one)
                handlers.push(if can_keep_state(src, h)? {
                    format!("{h}!")
                } else {
                    h.to_owned()
                });
            }
            let hi = u8::try_from(
                handlers
                    .iter()
                    .position(|x| x.trim_end_matches('!') == h)
                    .expect("pushed"),
            )
            .map_err(|_| "too many handlers")?;
            let to = match st.strip_prefix("&input_state_") {
                None if st == "NULL" => STAY,
                None => return Err(format!("{name}: {st}")),
                Some(n) => u8::try_from(
                    names
                        .iter()
                        .position(|x| *x == n)
                        .ok_or(format!("{name}: {n}"))?,
                )
                .expect("17"),
            };
            for b in first..=last.min(255) {
                let b = usize::from(b);
                // input_parse keeps the transition it found last while the state stays, not the first that matches: with entries that
                // overlap, the table would not say what tmux does (audit). None in 3.8a.
                if next[b].is_some() {
                    return Err(format!("{name}: two entries hold {b:#04x}"));
                }
                next[b] = Some(to);
                handler[b] = hi;
            }
        }
        let _ = writeln!(rows, "state {name} {enter} {exit}");
        rows.push_str("next");
        for (b, n) in next.iter().enumerate() {
            let n = n.ok_or(format!("{name}: no entry for {b:#04x}"))?;
            let _ = write!(rows, " {n},{}", handler[b]);
        }
        rows.push('\n');
    }
    let _ = writeln!(out, "handlers {}", handlers.join(" "));
    out.push_str(&rows);
    Ok(out)
}

use std::fmt::Write as _;

/// The source without its `/* … */` comments.
fn without_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("*/").map_or("", |j| &rest[i + j + 2..]);
    }
    out.push_str(rest);
    out
}

/// Whether the handler's body has a `return` of anything but 0.
fn can_keep_state(src: &str, h: &str) -> Result<bool, String> {
    let head = format!("\n{h}(struct input_ctx *ictx)\n{{");
    let body = src
        .split_once(head.as_str())
        .and_then(|(_, r)| r.split_once("\n}\n"))
        .ok_or(format!("no body for {h}"))?
        .0;
    // the word, not a name that holds it (screen_write_carriagereturn)
    let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_');
    Ok(body.match_indices("return").any(|(i, _)| {
        let rest = &body[i + "return".len()..];
        if word(i.checked_sub(1).map(|j| body.as_bytes()[j])) || word(rest.bytes().next()) {
            return false;
        }
        let value = rest[..rest.find(';').unwrap_or(rest.len())].trim();
        !matches!(value, "(0)" | "0" | "")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The committed table is the supported tmux's input.c, exactly. DANEEL_TMUX_INPUT_C and DANEEL_TMUX_VERSION come from the flake
    /// (tmuxSupported's source); DANEEL_WRITE_TABLE=1 writes the file again (after scripts/tmux-upgrade).
    #[test]
    fn the_table_is_the_supported_tmuxs() {
        let (Some(path), Some(version)) = (
            std::env::var_os("DANEEL_TMUX_INPUT_C"),
            std::env::var("DANEEL_TMUX_VERSION").ok(),
        ) else {
            assert!(
                std::env::var_os("DANEEL_REQUIRE_TMUX_SRC").is_none(),
                "DANEEL_TMUX_INPUT_C or DANEEL_TMUX_VERSION is not set"
            );
            eprintln!("skipped: DANEEL_TMUX_INPUT_C or DANEEL_TMUX_VERSION is not set");
            return;
        };
        let src = std::fs::read_to_string(&path).expect("input.c");
        let made = table_of(&src, &version).expect("input.c's tables");
        if std::env::var_os("DANEEL_WRITE_TABLE").is_some() {
            std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/data/tmux-input.table"),
                &made,
            )
            .expect("write");
            return;
        }
        assert!(
            made == FILE,
            "data/tmux-input.table is not input.c of tmux {version}: DANEEL_WRITE_TABLE=1 writes it again"
        );
        // and the check can fail: one entry of input.c moved, or another version, or two entries over one byte
        let changed = src.replacen(
            "{ 0x00, 0x17, input_c0_dispatch,  NULL },",
            "{ 0x00, 0x17, input_c0_dispatch,  &input_state_ground },",
            1,
        );
        assert_ne!(changed, src, "the entry is in input.c");
        assert!(table_of(&changed, &version).expect("still a table") != FILE);
        assert!(table_of(&src, "0.0").expect("a table") != FILE);
        let overlap = src.replacen(
            "{ 0x00, 0x17, input_c0_dispatch,  NULL },",
            "{ 0x00, 0x18, input_c0_dispatch,  NULL },",
            1,
        );
        assert_ne!(overlap, src);
        assert!(
            table_of(&overlap, &version)
                .unwrap_err()
                .contains("two entries")
        );
    }

    /// The parser refuses what it cannot read rather than guessing, and a handler that may keep tmux in its state.
    #[test]
    fn the_parser_refuses_what_it_does_not_know() {
        assert!(table_of("", "x").is_err());
        let one = "#define INPUT_STATE_ANYWHERE \\\n\t{ 0x1b, 0x1b, NULL, &input_state_a }\n\n";
        assert!(
            table_of(one, "x").unwrap_err().contains("not 17"),
            "a lone state"
        );
        let body = "\nh(struct input_ctx *ictx)\n{\n\tif (x)\n\t\treturn (1);\n\treturn (0);\n}\n";
        assert_eq!(can_keep_state(body, "h"), Ok(true));
        let body = "\nh(struct input_ctx *ictx)\n{\n\treturn (0);\n}\n";
        assert_eq!(can_keep_state(body, "h"), Ok(false));
        let body =
            "\nh(struct input_ctx *ictx)\n{\n\tscreen_write_carriagereturn(s);\n\treturn (0);\n}\n";
        assert_eq!(
            can_keep_state(body, "h"),
            Ok(false),
            "a name that holds the word"
        );
    }

    /// tmux stays in esc_enter over a C0 byte that is not CAN or SUB, and over 0x7f-0xff: the byte the hand-written reader got wrong.
    #[test]
    fn after_an_esc_a_control_byte_keeps_the_escape() {
        let t = table();
        let esc = &t.states[usize::from(t.index("esc_enter"))];
        for b in [
            0x00usize, 0x01, 0x07, 0x0a, 0x17, 0x19, 0x1c, 0x1f, 0x7f, 0x80, 0xff,
        ] {
            assert_eq!(esc.next[b], STAY, "{b:#04x}");
        }
        assert_eq!(esc.next[0x18], t.index("ground"), "CAN");
        assert_eq!(esc.next[usize::from(b']')], t.index("osc_string"));
        assert_eq!(forbidden(b"\x1b\x01]52;c;WA==\x07"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b\x80]52;c;WA==\x07"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b\x01Ptmux;hi\x1b\\"), Some("a DCS"));
        // and nothing in plain text, a title, a link
        assert_eq!(
            forbidden(b"hello \x1b]0;title\x07 \x1b]8;;http://example.org\x1b\\x\x1b]8;;\x1b\\"),
            None
        );
        // an OSC 52 left open at the end: the next stream could end it
        assert_eq!(forbidden(b"\x1b]52"), Some("an OSC 52"));
        // and what the next stream can finish: an OSC of digits so far, an ESC (audit, measured on 3.8a)
        assert_eq!(forbidden(b"\x1b]5"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b]"), Some("an OSC 52"));
        assert_eq!(forbidden(b"x\x1b"), Some("an OSC 52"));
        assert_eq!(forbidden(b"x\x1b\x01"), Some("an OSC 52"));
        assert_eq!(forbidden(b"\x1b]5x"), None);
        assert_eq!(forbidden(b"\x1b]5\x07"), None);
        // PM, SOS, screen's rename, and the number wrapping (L4: these went unseen by every test)
        assert_eq!(forbidden(b"\x1b^x"), Some("a string"));
        assert_eq!(forbidden(b"\x1bXx"), Some("a string"));
        assert_eq!(forbidden(b"\x1bkx"), Some("a string"));
        assert_eq!(forbidden(b"\x1b]4294967348;c;WA==\x07"), Some("an OSC 52"));
    }
}
