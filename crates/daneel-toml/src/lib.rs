//! TOML 1.0: a complete parser, and changes of single values that leave every other byte of the file as it was.

mod edit;
mod parse;

pub use edit::{EditError, key_text, quote, remove, set};
pub use parse::{Error, MAX_DEPTH, parse, parse_bytes, parse_key, parse_value};

use daneel_json::Value as Json;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    /// As it is written.
    Date(Date, String),
    Array(Vec<Value>),
    Table(Table),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Date {
    OffsetDateTime,
    LocalDateTime,
    LocalDate,
    LocalTime,
}

/// Keys in the order they first appear.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub entries: Vec<Entry>,
    pub(crate) kind: Kind,
    /// Where another line for this table can go: after the last one it has.
    pub(crate) tail: Option<usize>,
    /// Where its `[x]` is.
    pub(crate) head: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub value: Value,
    /// Where the line that first names it starts naming it.
    pub(crate) at: usize,
    /// Where the value is written; `None` for a table with lines of its own.
    pub(crate) span: Option<Range<usize>>,
}

/// How a table came to be, which decides what may be added to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Named only on the way to another one.
    Implicit,
    /// `[x]`, or the document itself.
    Header,
    /// `x.y = …`
    Dotted,
    /// `{ … }`
    Inline,
}

impl Table {
    pub(crate) fn new(kind: Kind) -> Self {
        Table {
            entries: Vec::new(),
            kind,
            tail: None,
            head: None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entry(key).map(|e| &e.value)
    }

    pub(crate) fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// The line, from 1, that names what is at the path first. `text` is what this was parsed from.
    pub fn line(&self, text: &str, path: &[&str]) -> Option<usize> {
        let (last, before) = path.split_last()?;
        let table = before.iter().try_fold(self, |t, k| match t.get(k)? {
            Value::Table(t) => Some(t),
            _ => None,
        })?;
        let at = table.entry(last)?.at;
        Some(
            text.as_bytes()[..at]
                .iter()
                .filter(|&&c| c == b'\n')
                .count()
                + 1,
        )
    }

    /// The same data as JSON; dates become strings.
    pub fn to_json(&self) -> Json {
        Json::Object(
            self.entries
                .iter()
                .map(|e| (e.key.clone(), e.value.to_json()))
                .collect(),
        )
    }
}

impl Value {
    pub fn to_json(&self) -> Json {
        match self {
            Value::Str(s) | Value::Date(_, s) => Json::Str(s.clone()),
            Value::Int(i) => Json::Int(*i),
            Value::Float(f) => Json::Float(*f),
            Value::Bool(b) => Json::Bool(*b),
            Value::Array(a) => Json::Array(a.iter().map(Value::to_json).collect()),
            Value::Table(t) => t.to_json(),
        }
    }
}
