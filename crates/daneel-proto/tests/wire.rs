#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_proto::{FIELDS, MAX_PANES, PROTO, Pane, WireError, agent_constants, nonce, parse};

const AGENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../agent/daneel-agent");
const HEAD: &str = "DANEEL 1 0.0.0 hello,snapshot UP 42 1700000000 3.7b\n";

const N: &str = "0123456789abcdef";

fn read(b: &[u8]) -> Result<daneel_proto::Reply, WireError> {
    parse(b, N)
}

fn line(f: &[&str; 15]) -> String {
    format!("P{N}\u{1f}{}\n", f.join("\u{1f}"))
}

const GOOD: [&str; 15] = [
    "main",
    "1",
    "@2",
    "%3",
    "win",
    "sh",
    "ask",
    "0f-1",
    "",
    "1",
    "0",
    "2",
    "1700000001",
    "/a b/ñ",
    "t|x",
];

fn one(f: &[&str; 15]) -> (Option<Pane>, usize) {
    let mut r = read(format!("{HEAD}{}END {N}\n", line(f)).as_bytes()).expect("parses");
    (r.panes.pop(), r.rejected)
}

/// DANEEL_UPDATE_AGENT=1 rewrites the block.
#[test]
fn agent_script_has_the_generated_formats() {
    let script = std::fs::read_to_string(AGENT).expect("agent script");
    let (begin, end) = ("# BEGIN GENERATED\n", "# END GENERATED\n");
    let a = script.find(begin).expect("begin marker") + begin.len();
    let b = script.find(end).expect("end marker");
    if std::env::var_os("DANEEL_UPDATE_AGENT").is_some() {
        std::fs::write(
            AGENT,
            [&script[..a], &agent_constants(), &script[b..]].concat(),
        )
        .expect("write agent");
        return;
    }
    assert_eq!(
        &script[a..b],
        agent_constants(),
        "run with DANEEL_UPDATE_AGENT=1"
    );
}

/// A loop in a filter of list-panes sorts the array that it is walking: panes twice, panes not at all (lib.rs, PANE_FILTER).
#[test]
fn the_filter_has_no_loop() {
    for l in ["#{P", "#{W", "#{S", "#{L"] {
        let has = |s: &str| [":", "/"].iter().any(|e| s.contains(&format!("{l}{e}")));
        assert!(!has(daneel_proto::PANE_FILTER), "{l}");
        assert!(has(&format!("#{{?{l}:x}},1,}}")) && has(&format!("{l}/i:x}}")));
    }
}

#[test]
fn reads_a_snapshot() {
    let r = read(format!("{HEAD}{}END {N}\n", line(&GOOD)).as_bytes()).expect("parses");
    assert!(r.agent.can("snapshot") && !r.agent.can("snap"));
    let s = r.server.expect("server");
    assert_eq!(
        (s.pid, s.start_time, s.version.as_str()),
        (42, 1_700_000_000, "3.7b")
    );
    let p = &r.panes[0];
    assert_eq!(
        (p.session.as_str(), p.window_index, p.window_id, p.pane_id),
        ("main", 1, 2, 3)
    );
    assert_eq!(
        (p.window_name.as_str(), p.command.as_str(), p.state.as_str()),
        ("win", "sh", "ask")
    );
    assert_eq!(
        (p.claude_session.as_str(), p.opencode_session.as_str()),
        ("0f-1", "")
    );
    assert_eq!(
        (p.window_active, p.pane_active, p.attached, p.activity),
        (true, false, 2, 1_700_000_001)
    );
    assert_eq!((p.path.as_str(), p.title.as_str()), ("/a b/ñ", "t|x"));
}

#[test]
fn reads_a_host_without_server() {
    let r = read(format!("DANEEL 1 0.0.0 hello DOWN\nEND {N}\n").as_bytes()).expect("parses");
    assert!(r.server.is_none() && r.panes.is_empty());
}

#[test]
fn refuses_what_is_not_a_complete_answer() {
    for (text, want) in [
        ("", WireError::NotAgent),
        ("bash: daneel-agent: not found\n", WireError::NotAgent),
        (
            "Welcome!\nDANEEL 1 0.0.0 hello DOWN\nEND\n",
            WireError::NotAgent,
        ),
        ("DANEEL\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 hello\nEND\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 he;llo DOWN\nEND\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 hello DOWN x\nEND\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 hello UP 1 2\nEND\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 hello UP -1 2 3\nEND\n", WireError::NotAgent),
        ("DANEEL +1 0.0.0 hello DOWN\nEND\n", WireError::NotAgent),
        ("DANEEL 2 anything at all\n", WireError::Protocol(2)),
        ("ERR no_tmux\n", WireError::NotAgent),
        ("DANEEL 1 0.0.0 hello DOWN\n", WireError::Truncated),
        ("DANEEL 1 0.0.0 hello DOWN\nEND", WireError::Truncated),
        (
            "DANEEL 1 0.0.0 hello DOWN\nEND\nEND\n",
            WireError::Truncated,
        ),
    ] {
        let want = if text.starts_with("ERR") {
            WireError::Agent("no_tmux".into())
        } else {
            want
        };
        let text = text.replace("END", &format!("END {N}"));
        assert_eq!(read(text.as_bytes()), Err(want), "{text:?}");
    }
    assert_eq!(read(b"ERR \x1b[31m\n"), Err(WireError::NotAgent));
    assert_eq!(PROTO, 1);
}

/// Every prefix of a good answer is refused: a cut connection never looks like a host with fewer panes.
#[test]
fn every_truncation_is_detected() {
    let full = format!("{HEAD}{}{}END {N}\n", line(&GOOD), line(&GOOD));
    assert!(read(full.as_bytes()).is_ok());
    for n in 0..full.len() {
        assert!(read(&full.as_bytes()[..n]).is_err(), "cut at {n}");
    }
}

#[test]
fn bad_records_are_counted_not_guessed() {
    assert_eq!(one(&GOOD).1, 0);
    for (i, bad) in [
        (1, "x"),
        (1, ""),
        (1, "-1"),
        (1, "+1"),
        (1, "99999999999"),
        (2, "2"),
        (2, "@"),
        (2, "%2"),
        (3, "@3"),
        (3, "%x"),
        (3, "%9;kill-server"),
        (9, "2"),
        (9, ""),
        (10, "yes"),
        (11, ""),
        (12, "now"),
        (0, "a\u{1f}b"),
    ] {
        let mut f = GOOD;
        f[i] = bad;
        assert_eq!(one(&f), (None, 1), "field {} = {bad:?}", FIELDS[i]);
    }
}

#[test]
fn hostile_text_is_made_inert() {
    for i in [0, 4, 5, 13, 14] {
        let mut f = GOOD;
        f[i] = "a\u{1b}[31m\u{9b}\u{7f}\u{202e}\u{200b}\r;$(x)é";
        let p = one(&f).0.expect("kept");
        let got = [&p.session, &p.window_name, &p.command, &p.path, &p.title]
            .into_iter()
            .find(|s| s.starts_with("a\u{fffd}"))
            .expect("field");
        assert_eq!(
            got, "a\u{fffd}[31m\u{fffd}\u{fffd}\u{fffd}\u{fffd}\u{fffd};$(x)é",
            "{}",
            FIELDS[i]
        );
    }
    // State and session ids go into commands and comparisons later: a plain word or nothing.
    for i in [6, 7, 8] {
        for bad in [
            "a b",
            "$(x)",
            "a\u{1b}",
            "é",
            "-x",
            "--flag",
            "..",
            "a/b",
            "a.b",
            "_x",
            &"a".repeat(65),
        ] {
            let mut f = GOOD;
            f[i] = bad;
            let p = one(&f).0.expect("kept");
            assert_eq!(
                [&p.state, &p.claude_session, &p.opencode_session][i - 6],
                "",
                "{bad:?}"
            );
        }
    }
    let long = "é".repeat(1000);
    let mut f = GOOD;
    f[14] = &long;
    assert_eq!(one(&f).0.expect("kept").title.len(), 512);
}

#[test]
fn invalid_utf8_does_not_panic() {
    let mut b = HEAD.as_bytes().to_vec();
    let mut l = line(&GOOD).into_bytes();
    let at = l.len() - 2;
    l[at] = 0xff;
    b.extend(l);
    b.extend(format!("END {N}\n").bytes());
    assert_eq!(read(&b).expect("parses").panes[0].title, "t|\u{fffd}");
}

/// What gets past the agent's own cleaning (its regex library may not match at all) is still not a record, an END or a reason to refuse the host.
#[test]
fn lines_without_the_nonce_are_not_records() {
    let good = line(&GOOD);
    for (forged, rejected) in [
        (good.replace(N, ""), 1),
        (good.replace(N, "0123456789abcdee"), 1),
        ("END\n".to_owned(), 1),
        ("END 0123456789abcdee\n".to_owned(), 1),
        ("ERR x\nDANEEL 1 0 x DOWN\n\n".to_owned(), 3),
    ] {
        let r = read(format!("{HEAD}{forged}{good}END {N}\n").as_bytes()).expect("parses");
        assert_eq!((r.panes.len(), r.rejected), (1, rejected), "{forged:?}");
    }
}

#[test]
fn nonces_differ() {
    let (a, b) = (nonce(), nonce());
    assert!(
        a != b && a.len() == 16 && a.bytes().all(|c| c.is_ascii_hexdigit()),
        "{a} {b}"
    );
}

/// A hostile host cannot make the client hold more panes than the limit.
#[test]
fn the_number_of_panes_is_bounded() {
    let many = format!("{HEAD}{}END {N}\n", line(&GOOD).repeat(MAX_PANES + 7));
    let r = read(many.as_bytes()).expect("parses");
    assert_eq!((r.panes.len(), r.rejected), (MAX_PANES, 7));
}

/// One more capability never breaks a client: `new` (board 46) and one that no client knows yet are read and ignored by what does not ask
/// for them (D5c entry audit: a field in the header would have made every older client read NotAgent).
#[test]
fn more_capabilities_are_read_and_ignored() {
    let head = HEAD.replacen(
        "hello,snapshot",
        "hello,snapshot,view,history,new,later-1.x",
        1,
    );
    assert_ne!(head, HEAD, "{HEAD}");
    let r = read(format!("{head}{}END {N}\n", line(&GOOD)).as_bytes()).expect("parses");
    assert!(r.agent.can("new") && r.agent.can("later-1.x") && r.agent.can("snapshot"));
    assert_eq!(r.panes.len(), 1);
    assert!(
        daneel_proto::CAPABILITIES
            .split(',')
            .all(|c| daneel_proto::is_token(c, 32))
    );
}

/// `snapshot3`'s P lines: snapshot2's and one field more, whether what leads the terminal's foreground is alone in its group, `-` when not
/// looked at (None, as snapshot2's and snapshot's). Anything else is no record.
#[test]
fn snapshot3_lines_add_whether_what_is_in_front_is_alone() {
    let more = |extra: &[&str]| {
        let l = format!("P{N}\u{1f}{}\n", [&GOOD[..], extra].concat().join("\u{1f}"));
        let mut r = read(format!("{HEAD}{l}END {N}\n").as_bytes()).expect("parses");
        (
            r.panes
                .pop()
                .map(|p| (p.dead, p.agent_start, p.front_alone)),
            r.rejected,
        )
    };
    assert_eq!(more(&[]), (Some((false, None, None)), 0));
    assert_eq!(more(&["0", "0"]), (Some((false, Some(false), None)), 0));
    assert_eq!(
        more(&["0", "0", "1"]),
        (Some((false, Some(false), Some(true))), 0)
    );
    assert_eq!(
        more(&["0", "1", "0"]),
        (Some((false, Some(true), Some(false))), 0)
    );
    // `-`: not looked at, not said
    assert_eq!(
        more(&["0", "0", "-"]),
        (Some((false, Some(false), None)), 0)
    );
    for bad in [
        &["0", "0", "2"][..],
        &["0", "0", ""],
        &["0", "0", "x"],
        &["0", "0", "--"],
    ] {
        assert_eq!(more(bad), (None, 1), "{bad:?}");
    }
}

/// `snapshot2`'s P lines: the 15 fields and two flags more, a dead pane and an agent in its start command. `snapshot`'s say neither: dead is
/// false and the flag unknown (None), never "no agent". Any other count, or a flag that is not 0 or 1, is no record.
#[test]
fn snapshot2_lines_add_a_dead_pane_and_the_start_flag() {
    let more = |extra: &[&str]| {
        let l = format!("P{N}\u{1f}{}\n", [&GOOD[..], extra].concat().join("\u{1f}"));
        let mut r = read(format!("{HEAD}{l}END {N}\n").as_bytes()).expect("parses");
        (r.panes.pop().map(|p| (p.dead, p.agent_start)), r.rejected)
    };
    assert_eq!(more(&[]), (Some((false, None)), 0));
    assert_eq!(more(&["1", "1"]), (Some((true, Some(true))), 0));
    assert_eq!(more(&["0", "0"]), (Some((false, Some(false))), 0));
    assert_eq!(more(&["0", "1"]), (Some((false, Some(true))), 0));
    // the negatives: one field more alone, six more with a flag that is none (three are snapshot3's, four snapshot4's, five snapshot5's, six
    // snapshot6's), a flag of another form
    for bad in [
        &["1"][..],
        &["1", "1", "x", "x", "1", "y"],
        &["2", "0"],
        &["0", "x"],
        &["", "1"],
    ] {
        assert_eq!(more(bad), (None, 1), "{bad:?}");
    }
}

/// `snapshot6`'s and `snapshot7`'s P lines: snapshot5's and the pane's roles, as they came (the client takes them by its own rules), `Some("")`
/// for none; before snapshot6, `None`: not said. Seven fields more is no record.
#[test]
fn snapshot6_lines_add_the_roles() {
    let roles = |extra: &[&str]| {
        let l = format!("P{N}\u{1f}{}\n", [&GOOD[..], extra].concat().join("\u{1f}"));
        let mut r = read(format!("{HEAD}{l}END {N}\n").as_bytes()).expect("parses");
        (r.panes.pop().map(|p| (p.question, p.roles)), r.rejected)
    };
    assert_eq!(roles(&["0", "1", "-", ""]), (Some((None, None)), 0));
    assert_eq!(roles(&["0", "1", "-", "", ""]), (Some((None, None)), 0));
    assert_eq!(
        roles(&["0", "1", "-", "", "", ""]),
        (Some((None, Some(String::new()))), 0)
    );
    assert_eq!(
        roles(&["0", "1", "-", "", "", "c:abc%17+lead%18-my role"]),
        (Some((None, Some("c:abc%17+lead%18-my role".into()))), 0)
    );
    // as it came: a cut's mark or a `%` that stood for a control character stays, for the client to refuse
    assert_eq!(
        roles(&["0", "1", "-", "", "Allow it?", "c:abc%17+le%ad\u{1}"]),
        (
            Some((Some("Allow it?".into()), Some("c:abc%17+le%ad\u{1}".into()))),
            0
        )
    );
    assert_eq!(roles(&["0", "1", "-", "", "", "", "x"]), (None, 1));
}

/// `snapshot5`'s P lines: snapshot4's and the question an asking pane's agent wrote: cleaned as every text field (control characters, invisible
/// ones), blanks at its ends dropped, at most 120 characters; empty is none. Before snapshot5 there is none.
#[test]
fn snapshot5_lines_add_the_question() {
    let q = |extra: &[&str]| {
        let l = format!("P{N}\u{1f}{}\n", [&GOOD[..], extra].concat().join("\u{1f}"));
        let mut r = read(format!("{HEAD}{l}END {N}\n").as_bytes()).expect("parses");
        (r.panes.pop().map(|p| (p.group, p.question)), r.rejected)
    };
    assert_eq!(
        q(&["0", "1", "-", "g"]),
        (Some((Some("g".into()), None)), 0)
    );
    assert_eq!(
        q(&["0", "1", "-", "", "  Allow Bash: rm -rf build?  "]),
        (
            Some((
                Some(String::new()),
                Some("Allow Bash: rm -rf build?".into())
            )),
            0
        )
    );
    assert_eq!(
        q(&["0", "1", "-", "", ""]),
        (Some((Some(String::new()), None)), 0)
    );
    // what a terminal would act on is never passed as it is: escapes, a bell, a bidi override, a line separator
    let (p, _) = q(&["0", "1", "-", "", "a\u{1b}[31mb\u{7}c\u{202e}d\u{2028}e"]);
    let text = p.and_then(|(_, q)| q).expect("a question");
    assert!(
        !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{202e}' | '\u{2028}')),
        "{text:?}"
    );
    // tmux format text is just text here
    assert_eq!(
        q(&["0", "1", "-", "", "#[fg=red]#{pane_id}"])
            .0
            .and_then(|(_, q)| q)
            .as_deref(),
        Some("#[fg=red]#{pane_id}")
    );
    let long = "x".repeat(300);
    assert_eq!(
        q(&["0", "1", "-", "", &long])
            .0
            .and_then(|(_, q)| q)
            .map(|s| s.chars().count()),
        None,
        "one long word, cut: nothing whole is left"
    );
}

/// A question cut at its bound loses its last word, which may be half a token that no pattern of the redactor knows: cut by the agent (its
/// mark, QUESTION_CUT, never shown) or here, where an agent did not cut it. A word ends at a blank or a wide script's punctuation. Whole
/// questions keep every word; one of exactly the bound may have been cut by the hook that wrote it, so it counts as cut.
#[test]
fn a_cut_question_loses_its_partial_word() {
    let q = |text: &str| {
        let l = format!(
            "P{N}\u{1f}{}\n",
            [&GOOD[..], &["0", "1", "-", "", text]]
                .concat()
                .join("\u{1f}")
        );
        let mut r = read(format!("{HEAD}{l}END {N}\n").as_bytes()).expect("parses");
        assert_eq!(r.rejected, 0);
        r.panes.pop().and_then(|p| p.question)
    };
    // the agent's cut, wherever it fell (its bound is in cells, so a wide text is cut under 120 characters)
    assert_eq!(q("push ghp_abc\u{1}").as_deref(), Some("push"));
    assert_eq!(q("push it \u{1}").as_deref(), Some("push it"));
    assert_eq!(q("push it").as_deref(), Some("push it"));
    assert_eq!(q("oneword\u{1}"), None);
    assert_eq!(q("\u{1}"), None);
    // only the last character is the mark
    assert_eq!(q("a\u{1}b c").as_deref(), Some("a\u{fffd}b c"));
    // cut here
    let fill = |n: usize, tail: &str| format!("{}{tail}", "ab ".repeat(n));
    assert_eq!(
        q(&fill(38, "secrethalf and more")).as_deref(),
        Some(fill(38, "").trim_end())
    );
    assert_eq!(q(&fill(38, "xxxxx")).as_deref(), Some(&*fill(38, "xxxxx")));
    assert_eq!(
        q(&fill(38, "xxxxxx")).as_deref(),
        Some(fill(38, "").trim_end()),
        "exactly the bound"
    );
    // blanks count: a hook that cut at the bound counted them too
    assert_eq!(
        q(&format!("  {}", fill(38, "half"))).as_deref(),
        Some(fill(38, "").trim_end())
    );
    assert_eq!(
        q(&format!("push{}ghp_abc", " ".repeat(109))).as_deref(),
        Some("push")
    );
    let blanks = format!(" {}{}", fill(38, "xxx"), " ".repeat(40));
    assert_eq!(q(&blanks).as_deref(), Some(&*fill(38, "xxx")));
    // an invisible character is dropped, so that it splits no token
    assert_eq!(
        q("ghp_ab\u{200b}cd e\u{202e}f").as_deref(),
        Some("ghp_abcd ef")
    );
    // multi-byte: cut between characters, a wide sentence at its punctuation, one without any gone
    let wide = "\u{8a31}\u{53ef}\u{3002}\u{5b9f}\u{884c}\u{1}";
    assert_eq!(q(wide).as_deref(), Some("\u{8a31}\u{53ef}\u{3002}"));
    assert_eq!(
        q(&"\u{e9}\u{1f600} ".repeat(60)).as_deref(),
        Some("\u{e9}\u{1f600} ".repeat(40).trim_end())
    );
    assert_eq!(q(&"\u{8a31}".repeat(200)), None);
}

/// The `usage` verb's lines: a lowercase UUID and two sums, the 3 h one no larger than the 24 h one; any other shape is rejected whole and
/// counted, never read in part; a DOWN header (the verb runs no tmux) still carries them; at most MAX_USES.
#[test]
fn usage_lines_say_each_sessions_use() {
    const DOWN: &str = "DANEEL 1 0.0.0 hello,usage DOWN\n";
    const A: &str = "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    let read_use = |lines: &str| {
        let r = read(format!("{DOWN}{lines}END {N}\n").as_bytes()).expect("parses");
        (
            r.usage
                .iter()
                .map(|u| (u.session.clone(), u.h3, u.h24))
                .collect::<Vec<_>>(),
            r.rejected,
        )
    };
    assert_eq!(
        read_use(&format!("U{N}\u{1f}{A}\u{1f}100\u{1f}150\n")),
        (vec![(A.to_owned(), 100, 150)], 0)
    );
    for bad in [
        format!("U{N}\u{1f}{}\u{1f}1\u{1f}2\n", A.to_uppercase()),
        format!("U{N}\u{1f}{}\u{1f}1\u{1f}2\n", A.replace('-', "x")),
        format!("U{N}\u{1f}{A}x\u{1f}1\u{1f}2\n"),
        format!("U{N}\u{1f}{A}\u{1f}3\u{1f}2\n"),
        format!("U{N}\u{1f}{A}\u{1f}-1\u{1f}2\n"),
        format!("U{N}\u{1f}{A}\u{1f}1\u{1f}2\u{1f}3\n"),
        format!("U{N}\u{1f}{A}\u{1f}1\n"),
        format!("Uother\u{1f}{A}\u{1f}1\u{1f}2\n"),
    ] {
        assert_eq!(read_use(&bad), (vec![], 1), "{bad:?}");
    }
    // in an answer of a running server (a snapshot) a U line is rejected, as before the verb
    let r =
        read(format!("{HEAD}U{N}\u{1f}{A}\u{1f}1\u{1f}2\nEND {N}\n").as_bytes()).expect("parses");
    assert_eq!((r.usage.len(), r.rejected), (0, 1));
    let many: String = (0..daneel_proto::MAX_USES + 3)
        .map(|_| format!("U{N}\u{1f}{A}\u{1f}1\u{1f}2\n"))
        .collect();
    let (got, rejected) = read_use(&many);
    assert_eq!((got.len(), rejected), (daneel_proto::MAX_USES, 3));
}

/// `usage2`'s `M` line: the plan's limits line as it is, of its own alphabet and at most LIMITS_MOST bytes, once, only in a DOWN answer;
/// anything else rejected and counted, never read in part.
#[test]
fn the_limits_line_is_kept_as_it_is_or_rejected() {
    const DOWN: &str = "DANEEL 1 0.0.0 hello,usage,usage2 DOWN\n";
    let read_lim = |head: &str, lines: &str| {
        let r = read(format!("{head}{lines}END {N}\n").as_bytes()).expect("parses");
        (r.limits, r.rejected)
    };
    let good = "5h 12 1767000000 7d 81.5 1767400000";
    assert_eq!(
        read_lim(DOWN, &format!("M{N}\u{1f}{good}\n")),
        (Some(good.to_owned()), 0)
    );
    assert_eq!(read_lim(DOWN, ""), (None, 0), "none sent");
    for bad in [
        format!("M{N}\u{1f}\n"),
        format!("M{N}\u{1f}5h 12 x\n"),
        format!("M{N}\u{1f}5h 12 1767000000\u{1b}[31m\n"),
        format!("M{N}\u{1f}{}\n", "1".repeat(daneel_proto::LIMITS_MOST + 1)),
        format!("M{N}{good}\n"),
        format!("Mother\u{1f}{good}\n"),
    ] {
        assert_eq!(read_lim(DOWN, &bad), (None, 1), "{bad:?}");
    }
    assert_eq!(
        read_lim(
            DOWN,
            &format!("M{N}\u{1f}{}\n", "1".repeat(daneel_proto::LIMITS_MOST))
        )
        .1,
        0,
        "at the edge"
    );
    // twice: the first kept, the second counted
    assert_eq!(
        read_lim(DOWN, &format!("M{N}\u{1f}{good}\nM{N}\u{1f}7d 1 2\n")),
        (Some(good.to_owned()), 1)
    );
    // in an answer of a running server: rejected
    assert_eq!(read_lim(HEAD, &format!("M{N}\u{1f}{good}\n")), (None, 1));
}

/// `find`'s lines: a lowercase UUID, a timestamp of its own characters or none, a folder, the window's flags and its two halves, cleaned; `L`
/// says what was not read. Only in a DOWN answer (that verb runs no tmux), as `usage`'s; any other shape is rejected and counted, never read
/// in part.
#[test]
fn find_lines_say_each_conversation_and_what_was_not_read() {
    const DOWN: &str = "DANEEL 1 0.0.0 hello,find DOWN\n";
    const A: &str = "3f8e2c1a-9b3d-4e5f-a6b7-c8d9e0f1a2b3";
    const T: &str = "2026-12-27T08:00:00.000Z";
    let long = "x".repeat(16 * 1024);
    let r = read(
        format!("{DOWN}F{N}\u{1f}{A}\u{1f}{T}\u{1f}/w/p\u{1f}sk\u{1f}{long}\u{1f}the parked\u{1b}[31m host\u{1e}on \nEND {N}\n")
            .as_bytes(),
    )
    .expect("parses");
    assert_eq!((r.found.len(), r.rejected, r.unread), (1, 0, None));
    let f = &r.found[0];
    assert_eq!(
        (f.session.as_str(), f.time.as_str(), f.folder.as_str()),
        (A, T, "/w/p")
    );
    let w = &f.window;
    assert_eq!((w.cut_start, w.cut_end, w.in_key), (true, false, true));
    assert_eq!(w.before, long, "a window is longer than a text field");
    assert_eq!(w.rest, "the parked\u{fffd}[31m host\non ");
    let r = read(
        format!("{DOWN}F{N}\u{1f}{A}\u{1f}\u{1f}\u{1f}\u{1f}\u{1f}x\nL{N}\u{1f}228\u{1f}596\u{1f}20\u{1f}1\nEND {N}\n")
            .as_bytes(),
    )
    .expect("parses");
    assert_eq!(
        (r.found.len(), r.rejected, r.unread),
        (
            1,
            0,
            Some(daneel_proto::Unread {
                read: 228,
                all: 596,
                ends: 20,
                more: true
            })
        )
    );
    for bad in [
        format!(
            "F{N}\u{1f}{}\u{1f}\u{1f}d\u{1f}\u{1f}b\u{1f}c",
            A.to_uppercase()
        ),
        format!("F{N}\u{1f}{A}\u{1f}now\u{1f}d\u{1f}\u{1f}b\u{1f}c"),
        format!("F{N}\u{1f}{A}\u{1f}\u{1f}d\u{1f}x\u{1f}b\u{1f}c"),
        format!("F{N}\u{1f}{A}\u{1f}\u{1f}d\u{1f}\u{1f}c"),
        format!("F{N}\u{1f}{A}\u{1f}\u{1f}d\u{1f}\u{1f}b\u{1f}c\u{1f}more"),
        format!("F{N}\u{1f}{A}\u{1f}\u{1f}d\u{1f}\u{1f}{long}x\u{1f}c"),
        format!("Fother\u{1f}{A}\u{1f}\u{1f}d\u{1f}\u{1f}b\u{1f}c"),
        format!("L{N}"),
        format!("L{N}\u{1f}5\u{1f}4\u{1f}0\u{1f}0"),
        format!("L{N}\u{1f}4\u{1f}5\u{1f}0\u{1f}2"),
        format!("L{N}\u{1f}4\u{1f}5\u{1f}0"),
    ] {
        let r = read(format!("{DOWN}{bad}\nEND {N}\n").as_bytes()).expect("parses");
        assert_eq!(
            (r.found.len(), r.unread, r.rejected),
            (0, None, 1),
            "{:?}",
            &bad[..bad.len().min(200)]
        );
    }
    // not from an answer of a running server
    let up = format!(
        "DANEEL 1 0.0.0 hello,find UP 1 2 3.8a\nF{N}\u{1f}{A}\u{1f}\u{1f}d\u{1f}\u{1f}b\u{1f}c\nL{N}\u{1f}1\u{1f}2\u{1f}0\u{1f}0\nEND {N}\n"
    );
    let r = read(up.as_bytes()).expect("parses");
    assert_eq!((r.found.len(), r.unread, r.rejected), (0, None, 2));
}
