use daneel_json::{ErrorKind, MAX_DEPTH, Value, parse, parse_bytes};

fn kind(s: &str) -> ErrorKind {
    match parse(s) {
        Ok(v) => panic!("accepted {s:?} as {v:?}"),
        Err(e) => e.kind,
    }
}

#[test]
fn accepts_valid_documents() {
    for (text, want) in [
        (" null\r\n\t", Value::Null),
        ("true", Value::Bool(true)),
        ("0", Value::Int(0)),
        ("9223372036854775807", Value::Int(i64::MAX)),
        ("-9223372036854775808", Value::Int(i64::MIN)),
        ("9223372036854775808", Value::Float(9223372036854775808.0)),
        ("1.0", Value::Float(1.0)),
        ("-1.5E+2", Value::Float(-150.0)),
        (
            r#""é😀\/\b\f\n\r\t\"\\""#,
            Value::from("é😀/\u{8}\u{c}\n\r\t\"\\"),
        ),
        (
            concat!(
                '"',
                "\\u00e9\\ud83d\\ude00\\uDBFF\\uDFFF\\ud800\\udc00",
                '"'
            ),
            Value::from("é\u{1f600}\u{10ffff}\u{10000}"),
        ),
        (r#""\u0000""#, Value::from("\0")),
        ("[]", Value::Array(vec![])),
        (
            "[ 1 , [ ] ]",
            Value::Array(vec![Value::Int(1), Value::Array(vec![])]),
        ),
        ("{}", Value::Object(vec![])),
        (
            r#"{"b":1,"a":{"":null}}"#,
            Value::Object(vec![
                ("b".into(), Value::Int(1)),
                ("a".into(), Value::Object(vec![("".into(), Value::Null)])),
            ]),
        ),
    ] {
        assert_eq!(parse(text), Ok(want), "{text}");
    }
}

#[test]
fn rejects_invalid_documents() {
    use ErrorKind::*;
    for (text, want) in [
        ("", Eof),
        ("  ", Eof),
        ("tru", Eof),
        ("trux", Unexpected),
        ("nul1", Unexpected),
        ("[1,]", Unexpected),
        ("[1", Eof),
        ("[1 2]", Unexpected),
        ("[,1]", Unexpected),
        (r#"{"a":1,}"#, Unexpected),
        (r#"{"a"}"#, Unexpected),
        (r#"{a:1}"#, Unexpected),
        (r#"{"a":1"#, Eof),
        (r#"{"a":1,"a":2}"#, DuplicateKey),
        (r#"{"a":1,"\u0061":2}"#, DuplicateKey),
        ("1 2", Trailing),
        ("01", Number),
        ("-", Number),
        ("+1", Unexpected),
        (".5", Unexpected),
        ("1.", Number),
        ("1e", Number),
        ("1e+", Number),
        ("1e999", Number),
        ("0x1", Trailing),
        ("NaN", Unexpected),
        ("'a'", Unexpected),
        ("\"a", Eof),
        ("\"a\nb\"", Control),
        ("\"\\", Eof),
        (r#""\x""#, Escape),
        (r#""\u12""#, Escape),
        (r#""\u+123""#, Escape),
        (r#""\ud800""#, Escape),
        (r#""\ud800\u0041""#, Escape),
        (r#""\udc00""#, Escape),
        (r#""\ud800\ud800""#, Escape),
        (r#""\ud800x""#, Escape),
        (r#""\ud800\ue000""#, Escape),
        (r#""\udfff""#, Escape),
        ("\u{feff}1", Unexpected),
        ("// c\n1", Unexpected),
        ("\u{a0}1", Unexpected),
    ] {
        assert_eq!(kind(text), want, "{text:?}");
    }
    assert_eq!(parse_bytes(b"\"\xff\"").unwrap_err().kind, Utf8);
}

#[test]
fn duplicate_keys_are_found_past_the_linear_limit() {
    let doc = |last: &str| {
        let mut s = String::from("{");
        for i in 0..100 {
            s.push_str(&format!("\"k{i}\":0,"));
        }
        s.push_str(&format!("\"{last}\":0}}"));
        s
    };
    assert!(parse(&doc("new")).is_ok());
    for k in ["k0", "k31", "k32", "k33", "k99"] {
        assert_eq!(kind(&doc(k)), ErrorKind::DuplicateKey, "{k}");
    }
}

#[test]
fn depth_is_bounded() {
    let nest = |n: usize| "[".repeat(n) + &"]".repeat(n);
    assert!(parse(&nest(MAX_DEPTH)).is_ok());
    assert_eq!(kind(&nest(MAX_DEPTH + 1)), ErrorKind::Depth);
    assert_eq!(kind(&"[".repeat(1_000_000)), ErrorKind::Depth);
    assert_eq!(kind(&"{\"a\":".repeat(1_000_000)), ErrorKind::Depth);
}

#[test]
fn errors_are_located() {
    let e = parse("{\n  \"a\": 1,\n  \"b\": ?\n}").unwrap_err();
    assert_eq!((e.line, e.column, e.offset), (3, 8, 19));
    assert_eq!(e.to_string(), "unexpected character at line 3, column 8");
}

#[test]
fn writer_escapes_everything_a_terminal_could_act_on() {
    let v = Value::from("a\"\\\n\u{1b}\u{7f}\u{9b}é\u{a0}😀");
    assert_eq!(
        v.to_string(),
        "\"a\\\"\\\\\\n\\u001b\\u007f\\u009bé\u{a0}😀\""
    );
    assert_eq!(Value::Float(f64::NAN).to_string(), "null");
    assert_eq!(Value::Float(1.0).to_string(), "1.0");
}

/// xorshift64*; a failing seed is printed, add it to SEEDS.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 32) % n
    }

    fn string(&mut self) -> String {
        (0..self.below(8))
            .map(|_| {
                let max = [0x20, 0x80, 0x100, 0x3000, 0x11_0000][self.below(5) as usize];
                char::from_u32(self.below(max) as u32).unwrap_or('\u{fffd}')
            })
            .collect()
    }

    fn value(&mut self, depth: u32) -> Value {
        match self.below(if depth == 0 { 5 } else { 7 }) {
            0 => Value::Null,
            1 => Value::Bool(self.below(2) == 0),
            2 => Value::Int((self.next() >> self.below(64)) as i64),
            3 => {
                let f = f64::from_bits(self.next());
                Value::Float(if f.is_finite() { f } else { -0.0 })
            }
            4 => Value::Str(self.string()),
            5 => Value::Array((0..self.below(5)).map(|_| self.value(depth - 1)).collect()),
            _ => {
                let mut o: Vec<(String, Value)> = Vec::new();
                for _ in 0..self.below(5) {
                    let k = self.string();
                    if o.iter().all(|(have, _)| *have != k) {
                        o.push((k, self.value(depth - 1)));
                    }
                }
                Value::Object(o)
            }
        }
    }
}

const SEEDS: &[u64] = &[];

fn seeds() -> impl Iterator<Item = u64> {
    SEEDS
        .iter()
        .copied()
        .chain((1..=5000).map(|i: u64| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
}

#[test]
fn property_written_values_read_back_identical() {
    for seed in seeds() {
        let v = Rng(seed).value(4);
        let text = v.to_string();
        let back = parse(&text).unwrap_or_else(|e| panic!("seed {seed:#x}: {e}: {text}"));
        // Text comparison too: PartialEq says -0.0 == 0.0.
        assert!(
            back == v && back.to_string() == text,
            "seed {seed:#x}: {text}"
        );
    }
}

/// Damaged documents: never a panic, the error is inside the input, and whatever is accepted reads back from its own output.
#[test]
fn property_mutated_documents_never_panic() {
    let (mut accepted, mut rejected) = (0, 0);
    for seed in seeds() {
        let mut r = Rng(seed);
        let mut b = r.value(3).to_string().into_bytes();
        for _ in 0..=r.below(3) {
            let at = r.below(b.len() as u64) as usize;
            let c = br#"{}[]",:\u0-9e.tn "#[r.below(17) as usize];
            match r.below(4) {
                0 => b[at] = c,
                1 => b.insert(at, c),
                2 => b[at] = r.next() as u8,
                _ => b.truncate(at.max(1)),
            }
        }
        match parse_bytes(&b) {
            Ok(v) => {
                accepted += 1;
                assert_eq!(parse(&v.to_string()).as_ref(), Ok(&v), "seed {seed:#x}");
            }
            Err(e) => {
                rejected += 1;
                assert!(e.offset <= b.len(), "seed {seed:#x}");
            }
        }
    }
    assert!(
        accepted > 100 && rejected > 100,
        "accepted {accepted}, rejected {rejected}"
    );
}
