use crate::{Entry, Kind, Table, Value, parse};
use daneel_json::Value as Json;
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// The text is not valid TOML as it is.
    Syntax(crate::Error),
    /// The path leads to or through something that is not a single value.
    Path(String),
    /// Nothing that could be written here reads back as what was asked.
    Failed,
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::Syntax(e) => e.fmt(f),
            EditError::Path(p) => write!(f, "{p} is not a single value"),
            EditError::Failed => {
                f.write_str("that cannot be changed in the form the file has; edit it")
            }
        }
    }
}

impl std::error::Error for EditError {}

/// The text with one value changed or added. Everything else stays as it is: comments, order, blanks. The result is parsed again and compared, so that
/// a mistake here is an error and not a damaged file.
pub fn set(text: &str, path: &[&str], value: &Value) -> Result<String, EditError> {
    let Some((last, before)) = path.split_last() else {
        return Err(EditError::Path("the whole file".to_owned()));
    };
    let root = parse(text).map_err(EditError::Syntax)?;
    let new = edit(text, &root, path, last, before, &value_text(value))?;
    let mut want = root.to_json();
    put(&mut want, path, value.to_json());
    match parse(&new) {
        Ok(got) if same(&got.to_json(), &want) => Ok(new),
        _ => Err(EditError::Failed),
    }
}

/// The text without one value, or without a table and all that is in it; comments stay.
pub fn remove(text: &str, path: &[&str]) -> Result<String, EditError> {
    let no = || EditError::Path(path.join("."));
    let root = parse(text).map_err(EditError::Syntax)?;
    let (last, before) = path.split_last().ok_or_else(no)?;
    let mut table = &root;
    for k in before {
        match table.get(k) {
            Some(Value::Table(t)) => table = t,
            _ => return Err(no()),
        }
    }
    let e = table.entry(last).ok_or_else(no)?;
    if table.kind == Kind::Inline {
        return Err(EditError::Failed);
    }
    let mut gone = Vec::new();
    lines_of(e, &mut gone);
    let line_end = |at: usize| text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
    let mut gone: Vec<_> = gone
        .into_iter()
        .map(|(from, to)| (text[..from].rfind('\n').map_or(0, |i| i + 1), line_end(to)))
        .collect();
    gone.sort_unstable();
    // A table that goes takes its blank lines with it, but one: those between its own lines, and one of the two around it. Comments stay (a
    // comment between the lines of a table may lead another table that is written in between, as a file may interleave them: it cannot be told).
    if e.span.is_none() {
        let blank = |t: &str| {
            t.split_inclusive('\n')
                .all(|l| l.trim_end_matches(['\r', '\n']).trim().is_empty())
        };
        for i in 1..gone.len() {
            let (end, next) = (gone[i - 1].1, gone[i].0);
            if end < next && blank(&text[end..next]) {
                gone[i - 1].1 = next;
            }
        }
        if let (Some(&(first, _)), Some(&(_, last))) = (gone.first(), gone.last()) {
            let before = &text[..first];
            let blank_before = before
                .strip_suffix('\n')
                .map(|b| b.strip_suffix('\r').unwrap_or(b))
                .and_then(|b| b.strip_suffix('\n'))
                .is_some();
            let rest = &text[last..];
            if first == 0 || blank_before {
                if !rest.is_empty() && blank(rest) {
                    // only blank lines follow: the end of the file is where the table was
                    if let Some(g) = gone.last_mut() {
                        g.1 = text.len();
                    }
                    if first > 0
                        && let Some(g) = gone.first_mut()
                    {
                        g.0 -= if before.ends_with("\r\n") { 2 } else { 1 };
                    }
                } else if let Some(n) = rest
                    .strip_prefix("\r\n")
                    .map(|_| 2)
                    .or_else(|| rest.strip_prefix('\n').map(|_| 1))
                    && let Some(g) = gone.last_mut()
                {
                    g.1 += n;
                } else if rest.is_empty()
                    && first > 0
                    && let Some(g) = gone.first_mut()
                {
                    g.0 -= if before.ends_with("\r\n") { 2 } else { 1 };
                }
            }
        }
    }
    let mut new = String::with_capacity(text.len());
    let mut at = 0;
    for (from, to) in gone {
        new.push_str(&text[at..from]);
        at = to;
    }
    new.push_str(&text[at..]);
    let mut want = root.to_json();
    take(&mut want, path);
    // The tables on the way there may be gone with the last that was in them, if nothing else names them.
    match parse(&new).map(|t| t.to_json()) {
        Ok(mut got) => {
            for v in [&mut got, &mut want] {
                prune(v, before);
            }
            same(&got, &want).then_some(new).ok_or(EditError::Failed)
        }
        Err(_) => Err(EditError::Failed),
    }
}

/// Where the lines of an entry start, and a place in the last line of each.
fn lines_of(e: &Entry, out: &mut Vec<(usize, usize)>) {
    if let Some(s) = &e.span {
        out.push((e.at, s.end));
        return;
    }
    let tables = match &e.value {
        Value::Array(a) => a.as_slice(),
        v => std::slice::from_ref(v),
    };
    for t in tables {
        if let Value::Table(t) = t {
            out.extend(t.head.map(|at| (at, at)));
            t.entries.iter().for_each(|e| lines_of(e, out));
        }
    }
}

fn take(tree: &mut Json, path: &[&str]) {
    let (Json::Object(o), Some((k, rest))) = (tree, path.split_first()) else {
        return;
    };
    if rest.is_empty() {
        o.retain(|(have, _)| have != k);
    } else if let Some((_, v)) = o.iter_mut().find(|(have, _)| have == k) {
        take(v, rest);
    }
}

/// Takes out the tables along the path that are empty.
fn prune(v: &mut Json, path: &[&str]) {
    let (Json::Object(o), Some((k, rest))) = (v, path.split_first()) else {
        return;
    };
    let Some(i) = o.iter().position(|(have, _)| have == k) else {
        return;
    };
    prune(&mut o[i].1, rest);
    if o[i].1.as_object().is_some_and(<[_]>::is_empty) {
        o.remove(i);
    }
}

fn edit(
    text: &str,
    root: &Table,
    path: &[&str],
    last: &str,
    before: &[&str],
    value: &str,
) -> Result<String, EditError> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let with = |at: usize, gone: usize, s: &str| {
        let mut t = String::with_capacity(text.len() + s.len() + 2);
        t.push_str(&text[..at]);
        // The last line of the file may have no end.
        if s.ends_with('\n') && at > 0 && !text[..at].ends_with('\n') {
            t.push_str(eol);
        }
        t.push_str(s);
        t.push_str(&text[at + gone..]);
        t
    };
    // As far as the path leads into tables that exist.
    let (mut table, mut depth, mut span) = (root, 0, None);
    while depth < before.len() {
        match table.entry(before[depth]) {
            Some(e) => match &e.value {
                Value::Table(t) => {
                    span = e.span.clone().or(span);
                    (table, depth) = (t, depth + 1);
                }
                _ => return Err(EditError::Path(path[..=depth].join("."))),
            },
            None => break,
        }
    }
    let rest = &path[depth..];
    if rest.len() == 1
        && let Some(e) = table.entry(last)
    {
        return match &e.span {
            Some(s) => Ok(with(s.start, s.len(), value)),
            None => Err(EditError::Path(path.join("."))),
        };
    }
    if table.kind == Kind::Inline {
        // Tables inside it can be dotted keys without braces; only its own are known.
        let s = match (&span, before.get(depth)) {
            (Some(s), _) => s,
            (None, _) => return Err(EditError::Failed),
        };
        let inner = text[s.start + 1..s.end - 1].trim_end_matches([' ', '\t']);
        let at = s.start + 1 + inner.len();
        let sep = if inner.trim_start().is_empty() {
            " "
        } else {
            ", "
        };
        let line = format!("{sep}{} = {value}", key_text(rest));
        let line = if text[at..].starts_with('}') {
            format!("{line} ")
        } else {
            line
        };
        return Ok(with(at, 0, &line));
    }
    let direct = rest.len() == 1 && depth == before.len();
    match (table.kind, table.tail) {
        (Kind::Header, Some(at)) if direct => Ok(with(
            at,
            0,
            &format!("{} = {value}{eol}", key_text(&[last])),
        )),
        // Its lines name it from the table they are in, which is the nearest one that has a header.
        (Kind::Dotted, Some(at)) => {
            let mut t = root;
            let mut section = 0;
            for (i, k) in path[..depth].iter().enumerate() {
                let Some(Value::Table(inner)) = t.get(k) else {
                    return Err(EditError::Failed);
                };
                if inner.kind != Kind::Dotted {
                    section = i + 1;
                }
                t = inner;
            }
            Ok(with(
                at,
                0,
                &format!("{} = {value}{eol}", key_text(&path[section..])),
            ))
        }
        // A new table at the end of the file.
        _ => {
            let gap = if text.is_empty() { "" } else { eol };
            let line = format!("{} = {value}{eol}", key_text(&[last]));
            let section = if before.is_empty() {
                line
            } else {
                format!("{gap}[{}]{eol}{line}", key_text(before))
            };
            Ok(with(text.len(), 0, &section))
        }
    }
}

/// A dotted key, with quotes where a part needs them.
pub fn key_text(path: &[&str]) -> String {
    let mut out = String::new();
    for (i, k) in path.iter().enumerate() {
        if i > 0 {
            out.push('.');
        }
        let bare = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if !k.is_empty() && k.chars().all(bare) {
            out.push_str(k);
        } else {
            write_str(&mut out, k);
        }
    }
    out
}

/// A value on one line.
pub(crate) fn value_text(v: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, v);
    out
}

fn write_value(out: &mut String, v: &Value) {
    let _ = match v {
        Value::Str(s) => {
            write_str(out, s);
            Ok(())
        }
        Value::Int(i) => write!(out, "{i}"),
        Value::Float(f) if f.is_nan() => write!(out, "nan"),
        Value::Float(f) if f.is_infinite() => write!(out, "{}inf", if *f < 0.0 { "-" } else { "" }),
        Value::Float(f) => write!(out, "{f:?}"),
        Value::Bool(b) => write!(out, "{b}"),
        Value::Date(_, s) => write!(out, "{s}"),
        Value::Array(a) => {
            out.push('[');
            for (i, v) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write_value(out, v);
            }
            out.push(']');
            Ok(())
        }
        Value::Table(t) => {
            out.push('{');
            for (i, e) in t.entries.iter().enumerate() {
                out.push_str(if i > 0 { ", " } else { " " });
                out.push_str(&key_text(&[&e.key]));
                out.push_str(" = ");
                write_value(out, &e.value);
            }
            out.push_str(" }");
            Ok(())
        }
    };
}

/// A string as TOML, with its quotes.
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    write_str(&mut out, s);
    out
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn put(tree: &mut Json, path: &[&str], value: Json) {
    let (Json::Object(o), Some((k, rest))) = (tree, path.split_first()) else {
        return;
    };
    let i = o.iter().position(|(have, _)| have == k).unwrap_or_else(|| {
        o.push(((*k).to_owned(), Json::Object(Vec::new())));
        o.len() - 1
    });
    if rest.is_empty() {
        o[i].1 = value;
    } else {
        put(&mut o[i].1, rest, value);
    }
}

/// Keys in any order; NaN is the same as NaN.
fn same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Object(a), Json::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, v)| b.iter().any(|(l, w)| k == l && same(v, w)))
        }
        (Json::Array(a), Json::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(v, w)| same(v, w))
        }
        (Json::Float(a), Json::Float(b)) => {
            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
        }
        _ => a == b,
    }
}
