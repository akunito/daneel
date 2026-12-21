#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]
use daneel_toml::{EditError, Table, Value, parse, parse_bytes, parse_value, remove, set};
use std::path::PathBuf;

fn int(i: i64) -> Value {
    Value::Int(i)
}

const FILE: &str = "\
# Mine.
top = 1   # kept

[poll]   # the poller
interval_ms = 2000  # two seconds
timeout_ms=5000

  [hosts.host-a]
  ssh = 'a'   # literal

[hosts]
host-b.ssh = \"b\"
host-c = { ssh = \"c\" }
host-d = {}

[[list]]
x = 1
";

#[test]
fn one_value_changes_and_nothing_else() {
    let s = |t: &str| Value::Str(t.to_owned());
    for (path, value, from, to) in [
        // A value that is there.
        (&["top"][..], int(2), "top = 1   # kept", "top = 2   # kept"),
        (
            &["poll", "interval_ms"],
            int(500),
            "interval_ms = 2000  #",
            "interval_ms = 500  #",
        ),
        (
            &["poll", "timeout_ms"],
            int(1),
            "timeout_ms=5000",
            "timeout_ms=1",
        ),
        (
            &["hosts", "host-a", "ssh"],
            s("q\"\\\n"),
            "ssh = 'a'   #",
            "ssh = \"q\\\"\\\\\\n\"   #",
        ),
        (
            &["hosts", "host-b", "ssh"],
            s("x"),
            "host-b.ssh = \"b\"",
            "host-b.ssh = \"x\"",
        ),
        (
            &["hosts", "host-c", "ssh"],
            s("x"),
            "{ ssh = \"c\" }",
            "{ ssh = \"x\" }",
        ),
        // A new one in a table that is there.
        (&["new"], int(9), "# kept\n", "# kept\nnew = 9\n"),
        (
            &["poll", "a b"],
            int(9),
            "timeout_ms=5000\n",
            "timeout_ms=5000\n\"a b\" = 9\n",
        ),
        (
            &["hosts", "host-a", "enabled"],
            Value::Bool(false),
            "# literal\n",
            "# literal\nenabled = false\n",
        ),
        (
            &["hosts", "host-b", "agent"],
            s("x"),
            "host-b.ssh = \"b\"\n",
            "host-b.ssh = \"b\"\nhost-b.agent = \"x\"\n",
        ),
        (
            &["hosts", "host-c", "agent"],
            s("x"),
            "{ ssh = \"c\" }",
            "{ ssh = \"c\", agent = \"x\" }",
        ),
        (
            &["hosts", "host-d", "ssh"],
            s("x"),
            "host-d = {}",
            "host-d = { ssh = \"x\" }",
        ),
        // A new table.
        (
            &["hosts", "host-e", "ssh"],
            s("x"),
            "x = 1\n",
            "x = 1\n\n[hosts.host-e]\nssh = \"x\"\n",
        ),
        (
            &["ssh", "config"],
            s("/x"),
            "x = 1\n",
            "x = 1\n\n[ssh]\nconfig = \"/x\"\n",
        ),
    ] {
        assert!(FILE.matches(from).count() == 1, "{from}");
        assert_eq!(
            set(FILE, path, &value).as_deref(),
            Ok(FILE.replace(from, to).as_str()),
            "{path:?}"
        );
    }
}

#[test]
fn files_of_every_shape() {
    for (text, path, want) in [
        ("", &["a"][..], "a = 7\n"),
        ("", &["a", "b", "c"], "[a.b]\nc = 7\n"),
        // No end to the last line.
        ("a = 1", &["b"], "a = 1\nb = 7\n"),
        ("[t]", &["t", "b"], "[t]\nb = 7\n"),
        (
            "# only a comment",
            &["t", "b"],
            "# only a comment\n\n[t]\nb = 7\n",
        ),
        ("a = 1\r\n", &["b"], "a = 1\r\nb = 7\r\n"),
        // Before the first table, where the file's own keys have to be.
        ("[t]\nx = 1\n", &["b"], "b = 7\n[t]\nx = 1\n"),
        // But after what the file starts with.
        (
            "#:schema x\n\n# Mine.\n[t]\nx = 1\n",
            &["b"],
            "#:schema x\n\n# Mine.\nb = 7\n[t]\nx = 1\n",
        ),
        // Only named so far, by a table inside it.
        (
            "[a.b]\nx = 1\n",
            &["a", "y"],
            "[a.b]\nx = 1\n\n[a]\ny = 7\n",
        ),
        ("a = \"\"\"\nlong\n\"\"\" # c\n", &["a"], "a = 7 # c\n"),
        ("a = [\n 1, # one\n 2,\n]\n", &["a"], "a = 7\n"),
        ("a.b.c = 1\n", &["a", "b", "d"], "a.b.c = 1\na.b.d = 7\n"),
        (
            "[t]\na.b.c = 1\nz = 1\n",
            &["t", "a", "d"],
            "[t]\na.b.c = 1\na.d = 7\nz = 1\n",
        ),
    ] {
        assert_eq!(set(text, path, &int(7)).as_deref(), Ok(want), "{text:?}");
    }
}

#[test]
fn one_value_goes() {
    for (text, path, want) in [
        ("a = 1\nb = 2 # c\nc = 3", &["b"][..], "a = 1\nc = 3"),
        ("a = 1", &["a"], ""),
        ("[t]\n  x = [\n1,\n]\ny = 2\n", &["t", "x"], "[t]\ny = 2\n"),
        ("a.b = 1\na.c = 2\n", &["a", "b"], "a.c = 2\n"),
        ("a.b = 1\nz = 1\n", &["a", "b"], "z = 1\n"),
        // A table, with all that is in it wherever it is.
        (
            "[t.u]\nx = 1\n\n[z]\ny = 1\n# c\n[t]\nv.v = 1\n[t.w]\n[[t.l]]\nx = [\n1]\n",
            &["t"],
            "\n[z]\ny = 1\n# c\n",
        ),
        ("[h.a]\nx = 1\n[h.b]\n", &["h", "a"], "[h.b]\n"),
        ("[h.a]\n[h.b]\n", &["h", "b"], "[h.a]\n"),
        ("[h.a]\nx = 1\n", &["h", "a", "x"], "[h.a]\n"),
        ("[h]\na.x = 1\na.y = 1\n", &["h", "a"], "[h]\n"),
        ("[[a]]\nb = 1\n[[a]]\n", &["a"], ""),
    ] {
        assert_eq!(remove(text, path).as_deref(), Ok(want), "{text:?}");
    }
    for (text, path) in [
        ("a = 1\n", &["b"][..]),
        ("a = { b = 1 }\n", &["a", "b"]),
        ("[[a]]\nb = 1\n", &["a", "b"]),
    ] {
        assert!(remove(text, path).is_err(), "{text:?}");
    }
}

#[test]
fn lines_are_found() {
    let t = parse(FILE).expect("valid");
    for (path, line) in [
        (&["top"][..], Some(2)),
        (&["poll"], Some(4)),
        (&["poll", "timeout_ms"], Some(6)),
        (&["hosts"], Some(8)),
        (&["hosts", "host-a", "ssh"], Some(9)),
        (&["hosts", "host-b", "ssh"], Some(12)),
        (&["hosts", "host-c", "ssh"], Some(13)),
        (&["nothing"], None),
        (&["top", "x"], None),
    ] {
        assert_eq!(t.line(FILE, path), line, "{path:?}");
    }
}

#[test]
fn what_cannot_be_set_is_an_error() {
    for (text, path) in [
        ("[t]\nx = 1\n", &["t"][..]),
        ("[[t]]\nx = 1\n", &["t", "x"]),
        ("t = 1\n", &["t", "x"]),
        ("a = 1\n", &[]),
    ] {
        assert!(
            matches!(set(text, path, &int(7)), Err(EditError::Path(_))),
            "{text:?}"
        );
    }
    // Where it would have to go is not worked out; what matters is that it is not put somewhere else.
    assert_eq!(
        set("h = { b.x = 1 }\n", &["h", "b", "y"], &int(7)),
        Err(EditError::Failed)
    );
    assert!(parse_value("1e999").is_err() && parse_value("inf").is_ok());
    assert!(matches!(
        set("a = ", &["a"], &int(7)),
        Err(EditError::Syntax(_))
    ));
}

#[test]
fn values_read_back() {
    for text in [
        "1",
        "-1",
        "true",
        "1.5",
        "1e300",
        "inf",
        "-inf",
        "nan",
        "\"a\\u0001\\\"\"",
        "[1, [2, \"x\"], { a = 1, \"b c\" = [] }]",
        "1979-05-27",
        "07:32:00",
        "{ }",
    ] {
        let v = parse_value(text).expect(text);
        let new = set("k = 0\n", &["k"], &v).expect(text);
        let got = parse(&new).expect(text).to_json();
        let want = v.to_json();
        assert_eq!(
            got.get("k").map(|j| format!("{j:?}")),
            Some(format!("{want:?}")),
            "{new}"
        );
    }
    for bad in [
        "",
        " 1",
        "1 ",
        "1\n",
        "x",
        "1, 2",
        "01",
        "\"a",
        "2024-02-30",
    ] {
        assert!(parse_value(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn errors_say_where() {
    let e = parse("a = 1\nb = [1,\n  ?]\n").expect_err("bad");
    assert_eq!((e.line, e.column), (3, 3), "{e}");
    let e = parse_bytes(b"a = \"\xff\"").expect_err("bad");
    assert_eq!((e.what, e.line, e.column), ("invalid UTF-8", 1, 6));
}

#[test]
fn nesting_is_bounded() {
    for (open, close) in [("[", "]"), ("{a=", "}")] {
        let deep = |n: usize| format!("k = {}1{}", open.repeat(n), close.repeat(n));
        assert!(parse(&deep(60)).is_ok());
        for n in [200, 100_000] {
            assert_eq!(parse(&deep(n)).expect_err("deep").what, "nested too deeply");
        }
    }
    let dots = vec!["a"; 100_000].join(".");
    for text in [format!("{dots} = 1"), format!("[{dots}]")] {
        assert_eq!(parse(&text).expect_err("deep").what, "nested too deeply");
    }
}

fn corpus() -> Vec<String> {
    let Some(dir) = std::env::var_os("DANEEL_TOML_TEST").map(PathBuf::from) else {
        assert!(std::env::var_os("DANEEL_REQUIRE_TOML_TEST").is_none());
        eprintln!("skipped: DANEEL_TOML_TEST is not set");
        return Vec::new();
    };
    let list = std::fs::read_to_string(dir.join("files-toml-1.0.0")).expect("the list");
    list.lines()
        .filter(|l| l.ends_with(".toml"))
        .filter_map(|l| std::fs::read_to_string(dir.join(l)).ok())
        .collect()
}

/// Every path in the tables of a document, to single values and to tables.
fn paths(t: &Table, at: &[String], values: &mut Vec<Vec<String>>, tables: &mut Vec<Vec<String>>) {
    tables.push(at.to_vec());
    for e in &t.entries {
        let mut p = at.to_vec();
        p.push(e.key.clone());
        match &e.value {
            Value::Table(t) => paths(t, &p, values, tables),
            Value::Array(a) if a.iter().any(|v| matches!(v, Value::Table(_))) => {}
            _ => values.push(p),
        }
    }
}

/// `set` checks its own result, so here it is enough that it succeeds: always for a value that is there, nearly always for a new one.
#[test]
fn the_whole_corpus_can_be_edited() {
    let (mut sets, mut adds, mut failed) = (0, 0, 0);
    for text in corpus() {
        let Ok(t) = parse(&text) else { continue };
        let (mut values, mut tables) = (Vec::new(), Vec::new());
        paths(&t, &[], &mut values, &mut tables);
        for p in values {
            let p: Vec<&str> = p.iter().map(String::as_str).collect();
            let r = set(&text, &p, &Value::Str("new".into()));
            assert!(r.is_ok(), "{p:?}: {r:?}\n{text}");
            sets += 1;
        }
        for mut p in tables {
            p.push("daneel-new".into());
            let p: Vec<&str> = p.iter().map(String::as_str).collect();
            match set(&text, &p, &int(7)) {
                Ok(_) => adds += 1,
                Err(EditError::Failed) => failed += 1,
                Err(e) => panic!("{p:?}: {e:?}\n{text}"),
            }
        }
    }
    eprintln!("{sets} set, {adds} added, {failed} refused");
    assert!(sets == 0 || sets > 300 && adds > 300 && failed * 20 < adds);
}

/// Damaged files: an error or a table, never a panic.
#[test]
fn damaged_files_do_not_panic() {
    let mut x = 0x9E37_79B9_7F4A_7C15_u64;
    let mut random = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    for text in corpus() {
        for _ in 0..40 {
            let mut b = text.clone().into_bytes();
            for _ in 0..=random(3) {
                let i = random(b.len() + 1);
                match random(3) {
                    0 if i < b.len() => {
                        b.remove(i);
                    }
                    1 if i < b.len() => b[i] = random(256) as u8,
                    _ => b.insert(i, b"[]{}\"'=.,#\n\\ 1aT:-"[random(18)]),
                }
            }
            let _ = parse_bytes(&b);
            if let Ok(s) = String::from_utf8(b) {
                let _ = set(&s, &["a", "b"], &int(1));
            }
        }
    }
}

/// A table between blank lines leaves one blank line, not two (settings › hosts, X and Apply left an extra one).
#[test]
fn a_removed_table_takes_one_blank_line_with_it() {
    for (text, path, want) in [
        (
            "a = 1\n\n[hosts.x]\nssh = \"x\"\n\n[hosts.y]\nssh = \"y\"\n",
            &["hosts", "x"][..],
            "a = 1\n\n[hosts.y]\nssh = \"y\"\n",
        ),
        (
            "a = 1\n\n[hosts.x]\nssh = \"x\"\n\n[hosts.y]\nssh = \"y\"\n",
            &["hosts", "y"],
            "a = 1\n\n[hosts.x]\nssh = \"x\"\n",
        ),
        ("[h.a]\nx = 1\n\n[h.b]\n", &["h", "a"], "[h.b]\n"),
        // a value is not a table: its blank lines stay
        ("x = 1\n\ny = 2\n\nz = 3\n", &["y"], "x = 1\n\n\nz = 3\n"),
    ] {
        assert_eq!(remove(text, path).as_deref(), Ok(want), "{text:?}");
    }
}

/// Blank lines inside the removed table go too, with one of the two around it; CRLF counts as a line end; blanks at the end of the file go.
#[test]
fn a_removed_table_takes_its_inner_blank_lines_and_crlf_counts() {
    for (text, path, want) in [
        (
            "z=0\n\n[x]\na=1\n\nb=2\n\n[y]\n",
            &["x"][..],
            "z=0\n\n[y]\n",
        ),
        (
            "z=0\r\n\r\n[x]\r\na=1\r\n\r\nb=2\r\n\r\n[y]\r\n",
            &["x"],
            "z=0\r\n\r\n[y]\r\n",
        ),
        // the end: the blank before it goes (and any after)
        ("z=0\n\n[x]\na=1\n", &["x"], "z=0\n"),
        ("z=0\r\n\r\n[x]\r\na=1\r\n", &["x"], "z=0\r\n"),
        ("z=0\n\n[x]\na=1\n\n", &["x"], "z=0\n"),
        // a comment may belong to the table written after it: it stays
        ("[x]\na=1\n# c\n\nb=2\n[y]\n", &["x"], "# c\n\n[y]\n"),
    ] {
        assert_eq!(remove(text, path).as_deref(), Ok(want), "{text:?}");
    }
}
