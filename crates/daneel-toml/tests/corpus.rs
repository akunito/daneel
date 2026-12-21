//! The toml-test corpus, as data: DANEEL_TOML_TEST is its `tests` directory (set in the devShell and the checks).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_json::Value as Json;
use daneel_toml::{Date, Value, parse_bytes};
use std::path::PathBuf;

fn files(kind: &str) -> Vec<PathBuf> {
    let Some(dir) = std::env::var_os("DANEEL_TOML_TEST").map(PathBuf::from) else {
        // A skip never counts as green.
        assert!(
            std::env::var_os("DANEEL_REQUIRE_TOML_TEST").is_none(),
            "DANEEL_TOML_TEST is not set"
        );
        eprintln!("skipped: DANEEL_TOML_TEST is not set");
        return Vec::new();
    };
    let list = std::fs::read_to_string(dir.join("files-toml-1.0.0")).expect("the list");
    let files: Vec<PathBuf> = list
        .lines()
        .filter(|l| l.starts_with(kind) && l.ends_with(".toml"))
        .map(|l| dir.join(l))
        .collect();
    assert!(files.len() > 100, "{} files", files.len());
    files
}

/// Dates compare by what they say: `T` or a blank, zeros at the end of a fraction.
fn date(s: &str) -> String {
    let s = s.to_uppercase().replace(' ', "T");
    match s.split_once('.') {
        None => s,
        Some((a, b)) => {
            let n = b.bytes().take_while(u8::is_ascii_digit).count();
            let frac = b[..n].trim_end_matches('0');
            let dot = if frac.is_empty() { "" } else { "." };
            format!("{a}{dot}{frac}{}", &b[n..])
        }
    }
}

fn agrees(got: &Value, want: &Json) -> bool {
    if let Value::Table(t) = got {
        let Json::Object(o) = want else { return false };
        return t.entries.len() == o.len()
            && t.entries
                .iter()
                .all(|e| want.get(&e.key).is_some_and(|w| agrees(&e.value, w)));
    }
    if let (Value::Array(a), Json::Array(b)) = (got, want) {
        return a.len() == b.len() && a.iter().zip(b).all(|(a, b)| agrees(a, b));
    }
    let (Some(kind), Some(text)) = (
        want.get("type").and_then(Json::as_str),
        want.get("value").and_then(Json::as_str),
    ) else {
        return false;
    };
    match got {
        Value::Str(s) => kind == "string" && s == text,
        Value::Int(i) => kind == "integer" && text.parse() == Ok(*i),
        Value::Float(f) => {
            let w: f64 = text.parse().expect("a float");
            kind == "float" && (*f == w || f.is_nan() && w.is_nan())
        }
        Value::Bool(b) => kind == "bool" && text == b.to_string(),
        Value::Date(d, s) => {
            let name = match d {
                Date::OffsetDateTime => "datetime",
                Date::LocalDateTime => "datetime-local",
                Date::LocalDate => "date-local",
                Date::LocalTime => "time-local",
            };
            kind == name && date(s) == date(text)
        }
        Value::Array(_) | Value::Table(_) => false,
    }
}

#[test]
fn every_valid_file_reads_as_it_should() {
    let mut wrong = Vec::new();
    for f in files("valid/") {
        let text = std::fs::read(&f).expect("read");
        let want = std::fs::read_to_string(f.with_extension("json")).expect("read");
        let want = daneel_json::parse(&want).expect("JSON");
        match parse_bytes(&text) {
            Ok(t) if agrees(&Value::Table(t.clone()), &want) => {}
            other => wrong.push(format!("{}: {other:?}", f.display())),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn every_invalid_file_is_refused() {
    let mut wrong = Vec::new();
    for f in files("invalid/") {
        if let Ok(t) = parse_bytes(&std::fs::read(&f).expect("read")) {
            wrong.push(format!("{}: {t:?}", f.display()));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
