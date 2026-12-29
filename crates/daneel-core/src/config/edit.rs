//! Changes of the configuration: in `local.toml`, the layer that goes before every other one, unless a scope says `config.toml` (shared) or its
//! `[machine.<self.name>]` table (machine).

use super::keys::{Kind, Scope};
use super::layers::{Layer, Layers, parse_key, with_layer};
use crate::error::{Code, Error};
use daneel_i18n::errors as words;
use daneel_json::Value as Json;
use daneel_toml::{EditError, Value};
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A change that has been checked and not made yet.
#[derive(Debug)]
pub struct Change {
    pub file: PathBuf,
    pub text: String,
    before: Option<String>,
    /// Held until the change is made: nobody else changes it meanwhile.
    _lock: Option<File>,
}

/// `key = value` in `local.toml`; the value as in TOML, or plain text where the key wants text. `dry`: it will not be made.
pub fn set(dir: &Path, key: &str, value: &str, dry: bool) -> Result<Change, Error> {
    set_in(dir, Scope::Local, key, value, dry)
}

/// `key = value` in the file of a scope.
pub fn set_in(
    dir: &Path,
    scope: Scope,
    key: &str,
    value: &str,
    dry: bool,
) -> Result<Change, Error> {
    let text = || Value::Str(value.to_owned());
    match daneel_toml::parse_value(value) {
        Err(_) => change(dir, scope, key, Some(&text()), dry),
        Ok(v) => change(dir, scope, key, Some(&v), dry).or_else(|e| {
            // `123` can be meant as text, `[1]` is a mistake.
            let plain = !matches!(v, Value::Str(_) | Value::Array(_) | Value::Table(_));
            let again = e.code == Code::ConfigInvalid && plain;
            match again.then(|| change(dir, scope, key, Some(&text()), dry)) {
                Some(Ok(c)) => Ok(c),
                // Why it cannot be what it looks like says more.
                _ => Err(e),
            }
        }),
    }
}

/// Several keys of one scope's file in one change, checked as a whole: all of them or none (the settings popup's Apply, D6). Each text is typed by
/// its key's kind (`typed`); `None` unsets.
pub fn set_many(
    dir: &Path,
    scope: Scope,
    edits: &[(String, Option<String>)],
    dry: bool,
) -> Result<Change, Error> {
    if edits.is_empty() {
        return Err(Error::new(Code::Usage, "nothing to change"));
    }
    let edits: Vec<(String, Option<Value>)> = edits
        .iter()
        .map(|(k, v)| (k.clone(), v.as_deref().map(|t| typed(k, t))))
        .collect();
    change_many(dir, scope, &edits, dry)
}

/// One file's keys and their new texts (`None`: unset).
pub type Edits = Vec<(String, Option<String>)>;

/// Changes of several files made as one (the settings popup's Apply, D6): every file's new text, checked together, under one lock.
#[derive(Debug)]
pub struct Planned {
    pub changes: Vec<Change>,
    /// Held until the plan is dropped: nobody else changes the configuration meanwhile.
    _lock: Option<File>,
}

impl Planned {
    /// Each file in turn, each atomically. An error with how many files were written before it (re-review 3: their changes are made, the
    /// rest are not).
    pub fn write(&self) -> Result<(), (usize, Error)> {
        for (n, c) in self.changes.iter().enumerate() {
            c.write().map_err(|e| (n, e))?;
        }
        Ok(())
    }
}

/// Every scope's keys at once (DECISION d6-write): `config.toml` takes the shared and the machine ones in one text, `local.toml` the local
/// ones; the whole configuration is checked with every new text in place, so changes that are only wrong together are refused, and nothing
/// is written unless all of it is right. The machine table is the one of the `self.name` this plan sets, if it sets one.
pub fn set_plan(dir: &Path, plan: &[(Scope, Edits)], dry: bool) -> Result<Planned, Error> {
    if plan.iter().all(|(_, e)| e.is_empty()) {
        return Err(Error::new(Code::Usage, "nothing to change"));
    }
    let lock = if dry { None } else { Some(lock(dir)?) };
    let named = plan
        .iter()
        .filter(|(s, _)| *s == Scope::Local)
        .flat_map(|(_, e)| e)
        .rev()
        .find(|(k, _)| k == "self.name")
        .map(|(_, v)| v.clone());
    let mut files: Vec<(PathBuf, bool, Option<String>, String)> = Vec::new();
    for (scope, edits) in plan.iter().filter(|(_, e)| !e.is_empty()) {
        let local = *scope == Scope::Local;
        let file = dir.join(if local { "local.toml" } else { "config.toml" });
        let at = match files.iter().position(|(f, ..)| *f == file) {
            Some(at) => at,
            None => {
                let first = &edits[0].0;
                let before = current(dir, &file, &Fix::Popup).map_err(|e| e.at(first.clone()))?;
                let text = before.clone().unwrap_or_default();
                files.push((file.clone(), local, before, text));
                files.len() - 1
            }
        };
        let prefix: Vec<String> = match (scope, &named) {
            (Scope::Machine, Some(Some(n))) => vec!["machine".to_owned(), n.clone()],
            // re-review 2: the old name's table would be ignored once the name goes
            (Scope::Machine, Some(None)) => {
                return Err(Error::new(
                    Code::Usage,
                    "this change unsets self.name: the machine table has no name to go under",
                )
                .says(&words::MACHINE_KEYS_FIRST, &[]));
            }
            // the popup's words where it has no name; a configuration that does not load says its own
            (Scope::Machine, _) => machine_prefix(dir, &words::NAME_THIS_MACHINE)?,
            _ => Vec::new(),
        };
        let mut text = std::mem::take(&mut files[at].3);
        for (key, value) in edits {
            if *scope == Scope::Shared
                && value.is_some()
                && super::keys::find(key).is_some_and(|r| r.scope == Scope::Local)
            {
                return Err(Error::new(
                    Code::Usage,
                    format!("{key} is this machine's: it goes in local.toml, never in the config.toml that machines share"),
                )
                .at(key.clone()));
            }
            let own = parse_key(key)?;
            let path: Vec<&str> = prefix
                .iter()
                .chain(own.iter())
                .map(String::as_str)
                .collect();
            let value = value.as_deref().map(|t| typed(key, t));
            let empty = matches!(&value, Some(Value::Table(t)) if t.entries.is_empty());
            text = match &value {
                Some(_) if empty && path_in(&text, &path) => Ok(text),
                Some(v) => daneel_toml::set(&text, &path, v),
                None => daneel_toml::remove(&text, &path).and_then(|t| emptied(t, &path)),
            }
            .map_err(|e| {
                let m = match (&value, &e) {
                    (None, EditError::Path(_)) => format!("not set in {}", files[at].0.display()),
                    _ => e.to_string(),
                };
                Error::new(Code::ConfigInvalid, m).at(key.clone())
            })?;
        }
        files[at].3 = text;
    }
    let mut layers = Layers::load_any(dir)?;
    for (file, local, _, text) in &files {
        with_layer(&mut layers, Layer::parse(file, text.as_bytes(), *local)?);
    }
    if let Err(mut e) = layers.config() {
        // a line of what is not written yet
        let ours = plan.iter().flat_map(|(_, e)| e).any(|(k, _)| {
            e.path
                .as_deref()
                .is_some_and(|p| k.starts_with(p) || p.starts_with(k.as_str()))
        });
        if ours {
            e.file = None;
        }
        return Err(e);
    }
    Ok(Planned {
        changes: files
            .into_iter()
            .map(|(file, _, before, text)| Change {
                file,
                text,
                before,
                _lock: None,
            })
            .collect(),
        _lock: lock,
    })
}

/// Whose words `current` says what to do in: the settings popup's (release check of f893cde: "use --scope local" means nothing in a popup),
/// the command line's with the line Home Manager would need, or a write's, which no longer knows whose it is.
enum Fix<'a> {
    Popup,
    Cli(&'a dyn Fn() -> String),
    Write,
}

/// Whether a scope's file may be written here, as set and Apply would find it: an error that says why not (Home Manager's link, a .json
/// beside it), with what to do instead. The settings popup marks those fields read-only before anything is typed.
pub fn writable(dir: &Path, scope: Scope) -> Result<(), Error> {
    let name = if scope == Scope::Local {
        "local"
    } else {
        "config"
    };
    current(dir, &dir.join(format!("{name}.toml")), &Fix::Popup).map(|_| ())
}

/// The line Home Manager needs for a key set to a text (the settings popup's y, D6): `programs.daneel.settings.KEY = VALUE;`, typed by kind.
pub fn nix_setting(key: &str, text: &str) -> String {
    let v = match typed(key, text) {
        Value::Str(s) => nix_str(&s),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Bool(b) => b.to_string(),
        // Nix's list has no commas (audit D6a 7)
        Value::Array(a) => {
            let items: Vec<String> = a
                .iter()
                .map(|v| match v {
                    Value::Str(s) => nix_str(s),
                    Value::Int(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => "…".to_owned(),
                })
                .collect();
            format!("[ {} ]", items.join(" "))
        }
        _ => format!("{text} /* by hand: a table */"),
    };
    format!("programs.daneel.settings.{key} = {v};")
}

/// A registry default as a file writes it (`"ssh"`) to what a person types (`ssh`).
pub fn default_text(written: &str) -> String {
    match daneel_toml::parse_value(written) {
        Ok(Value::Str(s)) => s,
        _ => written.to_owned(),
    }
}

/// A text as a key of its kind wants it: what can only be text stays text (an alias `true`, a level `debug`); numbers and booleans as TOML reads
/// them; a list only when written as one. Text when it is not TOML: the check then says what is wrong with it.
pub fn typed(key: &str, text: &str) -> Value {
    let as_text = || Value::Str(text.to_owned());
    let toml = || daneel_toml::parse_value(text).unwrap_or_else(|_| as_text());
    match super::keys::find(key).map(|k| k.kind) {
        Some(
            Kind::Enum(_)
            | Kind::Name
            | Kind::Label
            | Kind::Program
            | Kind::Path
            | Kind::Url
            | Kind::Conversation
            | Kind::Role
            | Kind::Holder
            | Kind::Mark
            | Kind::Text
            | Kind::Hours
            | Kind::Colour
            | Kind::Size(..)
            | Kind::PrefixKey,
        ) => as_text(),
        Some(Kind::Keys) if !text.trim_start().starts_with('[') => as_text(),
        // a list typed bare (audit D6a 7): words by commas or spaces, folders by commas only (a folder may have a space in its name)
        Some(Kind::Words(_) | Kind::Paths | Kind::Names | Kind::Groups)
            if !text.trim_start().starts_with('[') =>
        {
            // a group's name may hold a space, as a folder's
            let paths = matches!(
                super::keys::find(key).map(|k| k.kind),
                Some(Kind::Paths | Kind::Groups)
            );
            let items = text
                .split(|c: char| c == ',' || (!paths && c.is_whitespace()))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| Value::Str(s.to_owned()))
                .collect();
            Value::Array(items)
        }
        _ => toml(),
    }
}

/// The keys a `panel.keys.*` text says, read as TOML reads it: a bare word is one key, `['a', \"b\"]` a list.
pub fn key_values(key: &str, text: &str) -> Vec<String> {
    match typed(key, text) {
        Value::Str(s) if s.is_empty() => Vec::new(),
        Value::Str(s) => vec![s],
        Value::Array(a) => a
            .into_iter()
            .filter_map(|v| match v {
                Value::Str(s) => Some(s),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `key = "text"`: text whatever it looks like (an alias may be `[x]` or `true`).
pub fn set_text_in(
    dir: &Path,
    scope: Scope,
    key: &str,
    text: &str,
    dry: bool,
) -> Result<Change, Error> {
    change(dir, scope, key, Some(&Value::Str(text.to_owned())), dry)
}

/// After an unset: the tables it left empty go too, from the key's own up (hand check D4, round 3: `[hosts.host-b]` left alone still
/// declares the host). An empty table that was there before stays: it says something (`[hosts.host-a]` is a host by its own name).
fn emptied(mut text: String, path: &[&str]) -> Result<String, EditError> {
    let mut at = path.len() - 1;
    while at > 0 {
        let table = &path[..at];
        let root = daneel_toml::parse(&text).map_err(EditError::Syntax)?;
        let mut t = &root;
        for k in table {
            match t.get(k) {
                Some(Value::Table(n)) => t = n,
                _ => return Ok(text),
            }
        }
        if !t.entries.is_empty() {
            break;
        }
        text = daneel_toml::remove(&text, table)?;
        at -= 1;
    }
    Ok(text)
}

pub fn unset(dir: &Path, key: &str, dry: bool) -> Result<Change, Error> {
    unset_in(dir, Scope::Local, key, dry)
}

pub fn unset_in(dir: &Path, scope: Scope, key: &str, dry: bool) -> Result<Change, Error> {
    change(dir, scope, key, None, dry)
}

/// A JSON value as TOML: what an imported `.json` says. `None` for `null`, which TOML has not.
pub fn toml_value(v: &Json) -> Option<Value> {
    Some(match v {
        Json::Null => return None,
        Json::Bool(b) => Value::Bool(*b),
        Json::Int(n) => Value::Int(*n),
        Json::Float(f) => Value::Float(*f),
        Json::Str(s) => Value::Str(s.clone()),
        Json::Array(a) => Value::Array(a.iter().map(toml_value).collect::<Option<_>>()?),
        // A table with nothing in it says something too: `[hosts.host-a]` is a host by its own name.
        Json::Object(o) if o.is_empty() => daneel_toml::parse_value("{}").ok()?,
        Json::Object(_) => return None,
    })
}

/// Every leaf of a tree with its path; a list is a leaf.
pub fn leaves(tree: &Json) -> Vec<(Vec<String>, &Json)> {
    fn walk<'v>(v: &'v Json, path: &mut Vec<String>, out: &mut Vec<(Vec<String>, &'v Json)>) {
        match v {
            Json::Object(o) if !o.is_empty() => {
                for (k, v) in o {
                    path.push(k.clone());
                    walk(v, path, out);
                    path.pop();
                }
            }
            v => out.push((path.clone(), v)),
        }
    }
    let mut out = Vec::new();
    walk(tree, &mut Vec::new(), &mut out);
    out
}

/// `config import`: every key of a tree into the file of a scope, in one change that is checked as a whole: all of them or none. With the keys
/// whose value in that file is not what it was.
pub fn import(
    dir: &Path,
    scope: Scope,
    tree: &Json,
    dry: bool,
) -> Result<(Change, Vec<String>), Error> {
    let mut edits = Vec::new();
    for (path, v) in leaves(tree) {
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        let key = daneel_toml::key_text(&refs);
        if refs.first() == Some(&"machine") {
            return Err(Error::new(
                Code::Usage,
                "an import has no machine table: import it with --scope machine on that machine",
            )
            .at(key));
        }
        let v = toml_value(v)
            .ok_or_else(|| Error::new(Code::ConfigInvalid, "must be a value, not null").at(&key))?;
        edits.push((key, Some(v)));
    }
    if edits.is_empty() {
        return Err(Error::new(Code::Usage, "the file sets no key"));
    }
    let c = change_many(dir, scope, &edits, dry)?;
    let tree_of = |text: Option<&str>| {
        text.and_then(|t| Layer::parse(&c.file, t.as_bytes(), false).ok())
            .map_or(Json::Null, |l| l.tree)
    };
    let (old, new) = (tree_of(c.before.as_deref()), tree_of(Some(&c.text)));
    let prefix: Vec<String> = match scope {
        Scope::Machine => machine_prefix(dir, &words::SET_NAME_OR_SCOPE)?,
        _ => Vec::new(),
    };
    let at = |t: &Json, k: &str| -> Option<Json> {
        let p = parse_key(k).ok()?;
        prefix
            .iter()
            .chain(p.iter())
            .try_fold(t, |v, k| v.get(k))
            .cloned()
    };
    let changed = edits
        .into_iter()
        .map(|(k, _)| k)
        .filter(|k| at(&old, k) != at(&new, k))
        .collect();
    Ok((c, changed))
}

/// `config export`: what the configuration sets (every layer, this machine's table merged), under a section or all of it, as a TOML text and as a
/// tree. Keys of the local scope (self.name, paths of this machine) are this machine's only: never in an export (settings catalogue).
pub fn export(layers: &Layers, section: Option<&str>) -> Result<(String, Json), Error> {
    let mut text = String::new();
    let mut tree = Json::Object(Vec::new());
    // board 38: `keys`, not a key of the configuration, is the settings popup's Keys section (DECISION d6b-section)
    let explained = match section {
        Some("keys") => {
            let mut all = layers.explain(Some("panel.preset"))?;
            all.extend(layers.explain(Some("panel.keys"))?);
            all.extend(layers.explain(Some("keys"))?);
            all
        }
        s => layers.explain(s)?,
    };
    for e in explained {
        let Some(v) = &e.value else { continue };
        // A host with nothing set is a key-less table, which goes too (audit M1); anything else is a key of the registry.
        let empty = v.as_object().is_some_and(<[_]>::is_empty);
        match super::keys::find(&e.key) {
            Some(k) if k.scope != Scope::Local => {}
            None if empty => {}
            _ => continue,
        }
        let path = parse_key(&e.key)?;
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        if let Some(t) = toml_value(v) {
            text = daneel_toml::set(&text, &refs, &t)
                .map_err(|x| Error::new(Code::ConfigInvalid, x.to_string()).at(&e.key))?;
        }
        let mut at = &mut tree;
        for (i, part) in refs.iter().enumerate() {
            let Json::Object(o) = at else { break };
            let n = match o.iter().position(|(k, _)| k == part) {
                Some(n) => n,
                None => {
                    let leaf = if i + 1 == refs.len() {
                        v.clone()
                    } else {
                        Json::Object(Vec::new())
                    };
                    o.push(((*part).to_owned(), leaf));
                    o.len() - 1
                }
            };
            at = &mut o[n].1;
        }
    }
    Ok((text, tree))
}

/// Whether a TOML text has a table or a key at this path.
fn path_in(text: &str, path: &[&str]) -> bool {
    let Ok(t) = daneel_toml::parse(text) else {
        return false;
    };
    let tree = t.to_json();
    path.iter().try_fold(&tree, |v, k| v.get(k)).is_some()
}

/// `unnamed`: what to do where self.name is not set, in the words of where it is read; a configuration that does not load says its own.
fn machine_prefix(dir: &Path, unnamed: &'static daneel_i18n::T) -> Result<Vec<String>, Error> {
    let me = Layers::load_any(dir)?.config()?.self_name.ok_or_else(|| {
        Error::new(
            Code::ConfigInvalid,
            "the machine scope is the table of self.name, which is not set",
        )
        .says(unnamed, &[])
    })?;
    Ok(vec!["machine".to_owned(), me])
}

fn change(
    dir: &Path,
    scope: Scope,
    key: &str,
    value: Option<&Value>,
    dry: bool,
) -> Result<Change, Error> {
    change_many(dir, scope, &[(key.to_owned(), value.cloned())], dry)
}

fn change_many(
    dir: &Path,
    scope: Scope,
    edits: &[(String, Option<Value>)],
    dry: bool,
) -> Result<Change, Error> {
    let (key, value) = (&edits[0].0, edits[0].1.as_ref());
    // ANSWER d5d-self-name: a key of one machine is never written to the config.toml that machines share
    if scope == Scope::Shared
        && let Some((k, _)) = edits
            .iter()
            // a value only: unset may take one that an older init wrote there out (audit)
            .find(|(k, v)| {
                v.is_some() && super::keys::find(k).is_some_and(|r| r.scope == Scope::Local)
            })
    {
        return Err(Error::new(
            Code::Usage,
            format!("{k} is this machine's: it goes in local.toml (--scope local), never in the config.toml that machines share"),
        )
        .at(k.clone()));
    }
    let own = parse_key(key)?;
    let name = if scope == Scope::Local {
        "local"
    } else {
        "config"
    };
    let file = dir.join(format!("{name}.toml"));
    let lock = if dry { None } else { Some(lock(dir)?) };
    let key_path: Vec<&str> = own.iter().map(String::as_str).collect();
    // The file first: one that somebody else writes is said so even when the configuration does not load (a dangling link).
    let nix = || {
        let me = Layers::load_any(dir)
            .and_then(|l| l.config())
            .ok()
            .and_then(|c| c.self_name);
        let me = me.unwrap_or_else(|| "<self.name>".to_owned());
        let mut p = key_path.clone();
        if scope == Scope::Machine {
            p.splice(0..0, ["machine", me.as_str()]);
        }
        nix_line(&p, value, key)
    };
    // One key: the error is about it. An import: about the file, not its first key (closing audit L7).
    let about = |e: Error| if edits.len() == 1 { e.at(key) } else { e };
    let before = current(dir, &file, &Fix::Cli(&nix)).map_err(about)?;
    let mut layers = Layers::load_any(dir)?;
    let prefix = match scope {
        Scope::Machine => machine_prefix(dir, &words::SET_NAME_OR_SCOPE).map_err(about)?,
        _ => Vec::new(),
    };
    let mut text = before.clone().unwrap_or_default();
    for (key, value) in edits {
        let own = parse_key(key)?;
        let path: Vec<&str> = prefix
            .iter()
            .chain(own.iter())
            .map(String::as_str)
            .collect();
        let empty = matches!(value, Some(Value::Table(t)) if t.entries.is_empty());
        text = match value {
            // A table that is there already stays as it is: an empty one adds nothing to it.
            Some(_) if empty && path_in(&text, &path) => Ok(text),
            Some(v) => daneel_toml::set(&text, &path, v),
            None => daneel_toml::remove(&text, &path).and_then(|t| emptied(t, &path)),
        }
        .map_err(|e| {
            let m = match (value, &e) {
                (None, EditError::Path(_)) => format!("not set in {}", file.display()),
                _ => e.to_string(),
            };
            Error::new(Code::ConfigInvalid, m).at(key)
        })?;
    }
    // All of it has to be right with the change, not only the change.
    let checked = Layer::parse(&file, text.as_bytes(), scope == Scope::Local).and_then(|l| {
        with_layer(&mut layers, l);
        layers.config()
    });
    if let Err(mut e) = checked {
        // A line of what is not written yet.
        if e.path.as_deref().is_some_and(|p| {
            edits
                .iter()
                .any(|(key, _)| key.starts_with(p) || p.starts_with(key.as_str()))
        }) {
            e.file = None;
        }
        return Err(e);
    }
    Ok(Change {
        file,
        text,
        before,
        _lock: lock,
    })
}

/// Makes the directory if there is none.
fn lock(dir: &Path) -> Result<File, Error> {
    let fail = |e: std::io::Error| failed(dir, &e);
    std::fs::create_dir_all(dir).map_err(fail)?;
    let f = File::open(dir).map_err(fail)?;
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        match f.try_lock() {
            Ok(()) => return Ok(f),
            Err(TryLockError::WouldBlock) if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(Error::new(
                    Code::ConfigWrite,
                    format!("somebody else is changing {}", dir.display()),
                ));
            }
            Err(TryLockError::Error(e)) => return Err(fail(e)),
        }
    }
}

/// What Home Manager would need instead (board 41): `programs.daneel.settings.<path> = <value>;`, and the command for this machine alone.
fn nix_line(path: &[&str], value: Option<&Value>, key: &str) -> String {
    let path = path.join(".");
    match value {
        Some(v) => {
            // Nix writes these as TOML does; a list or a table is shown as Nix would need it written by hand.
            let (nix, plain) = match v {
                Value::Str(s) => (nix_str(s), Some(s.clone())),
                Value::Int(n) => (n.to_string(), Some(n.to_string())),
                Value::Float(f) => (f.to_string(), Some(f.to_string())),
                Value::Bool(b) => (b.to_string(), Some(b.to_string())),
                _ => ("…".to_owned(), None),
            };
            let here = plain.map_or_else(
                || format!("daneel config set {key} … --scope local"),
                |v| set_command(key, &v),
            );
            format!("programs.daneel.settings.{path} = {nix}; or here: {here}")
        }
        None => format!(
            "take programs.daneel.settings.{path} out; or set {key} here with --scope local"
        ),
    }
}

/// `daneel config set KEY VALUE --scope local` as a person pastes it into their shell.
pub fn set_command(key: &str, value: &str) -> String {
    if value.starts_with('-') {
        // else an option of daneel's own (audit of R3: `unknown option "-dev"`)
        return crate::quote::join([
            "daneel", "config", "set", "--scope", "local", "--", key, value,
        ]);
    }
    crate::quote::join(["daneel", "config", "set", key, value, "--scope", "local"])
}

/// A TOML string.
pub use daneel_toml::quote as toml_str;

/// A Nix string, `${` kept from starting an interpolation (DeepSeek audit). Not as Rust's Debug has it: Nix knows no `\u{e0b6}`, and read a glyph
/// of a Nerd Font as `u{e0b6}` (audit of R3).
pub fn nix_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    let mut rest = s.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '\\' | '"' => out.extend(['\\', c]),
            '$' if rest.peek() == Some(&'{') => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// What the file of a change says now; `None`: there is no such file. An error if it is not a file to write to.
/// `fix`: what to do where another file is in its place, in the caller's words.
fn current(dir: &Path, file: &Path, fix: &Fix) -> Result<Option<String>, Error> {
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("local");
    let json = dir.join(format!("{stem}.json"));
    if std::fs::symlink_metadata(&json).is_ok() {
        let nixed = std::fs::read_link(&json).is_ok_and(|t| t.starts_with("/nix/store"));
        // what to do: None, local.json's own; else whether Home Manager links it
        let (says, linked) = if stem == "local" {
            ("is there".to_owned(), None)
        } else if nixed {
            // board 41: a linked file is never written
            ("is a link: Home Manager writes it".to_owned(), Some(true))
        } else {
            // A config.toml beside it would make the configuration fail to load: a person decides which file stays.
            (
                format!("is there; a {stem}.toml beside it would make two"),
                Some(false),
            )
        };
        let e = Error::new(Code::ManagedFile, format!("{} {says}", json.display()));
        return Err(match linked {
            None => e.says(&words::MOVE_INTO_LOCAL, &[]),
            Some(nixed) => fixed(e, fix, nixed),
        });
    }
    match std::fs::symlink_metadata(file) {
        Ok(m) if m.is_symlink() => {
            let nixed = std::fs::read_link(file).is_ok_and(|t| t.starts_with("/nix/store"));
            let e = Error::new(
                Code::ManagedFile,
                format!("{} is a link: something else writes it", file.display()),
            );
            Err(if nixed {
                fixed(e, fix, true)
            } else {
                e.says(&words::CHANGE_THERE, &[])
            })
        }
        Ok(m) if !m.is_file() || m.permissions().readonly() => Err(Error::new(
            Code::ConfigWrite,
            format!("{} is not a file that can be written", file.display()),
        )),
        Ok(_) => Ok(Some(Layer::read(file, true)?.text)),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(failed(file, &e)),
    }
}

/// What to do about a file that another writes: `nixed`, Home Manager's link; else a file beside the one to write.
fn fixed(e: Error, fix: &Fix, nixed: bool) -> Error {
    match (fix, nixed) {
        (Fix::Popup, true) => e.says(&words::SET_IN_HOME_MANAGER, &[]),
        (Fix::Popup, false) => e.says(&words::CHANGE_THERE_OR_LOCAL, &[]),
        (Fix::Cli(nix), true) => e.says(&words::NIX_LINE, &[&nix()]),
        (Fix::Cli(_), false) => e.says(&words::CHANGE_THERE_OR_SCOPE, &[]),
        (Fix::Write, _) => e.says(&words::CHANGE_THERE, &[]),
    }
}

fn failed(file: &Path, e: &std::io::Error) -> Error {
    Error::new(
        Code::ConfigWrite,
        format!("cannot write {}: {e}", file.display()),
    )
}

impl Change {
    /// What the file said when the change was made: `None`, there was none (the setup popup's diff).
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// Whether there is anything to do.
    pub fn is_new(&self) -> bool {
        self.before.as_deref() != Some(&*self.text)
    }

    /// Puts the new file in the place of the old one in one step.
    pub fn write(&self) -> Result<(), Error> {
        let fail = |e: std::io::Error| failed(&self.file, &e);
        let dir = self.file.parent().ok_or_else(|| {
            Error::new(
                Code::ConfigWrite,
                format!("{} is in no directory", self.file.display()),
            )
        })?;
        let name = self
            .file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let temp = dir.join(format!(".{name}.{}", std::process::id()));
        let written = self.write_to(&temp).map_err(fail).and_then(|()| {
            // Somebody else may have been quicker.
            if current(dir, &self.file, &Fix::Write)? != self.before {
                return Err(Error::new(
                    Code::ConfigWrite,
                    format!("{} has just changed; nothing was done", self.file.display()),
                ));
            }
            std::fs::rename(&temp, &self.file).map_err(fail)
        });
        if written.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        written
    }

    fn write_to(&self, temp: &Path) -> std::io::Result<()> {
        let _ = std::fs::remove_file(temp);
        let mut f = File::create_new(temp)?;
        f.write_all(self.text.as_bytes())?;
        if let Ok(m) = std::fs::metadata(&self.file) {
            f.set_permissions(m.permissions())?;
        }
        f.sync_all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Board 41: what to write in Home Manager instead of a file it links.
    #[test]
    fn the_nix_line() {
        let p = ["machine", "host-a", "poll", "interval_ms"];
        assert_eq!(
            nix_line(&p, Some(&Value::Int(3000)), "poll.interval_ms"),
            "programs.daneel.settings.machine.host-a.poll.interval_ms = 3000; or here: daneel config set poll.interval_ms 3000 --scope local"
        );
        assert_eq!(
            nix_line(
                &["log", "level"],
                Some(&Value::Str("debug".into())),
                "log.level"
            ),
            "programs.daneel.settings.log.level = \"debug\"; or here: daneel config set log.level debug --scope local"
        );
        assert_eq!(
            nix_line(
                &["ssh", "program"],
                Some(&Value::Str("my ssh's".into())),
                "ssh.program"
            ),
            "programs.daneel.settings.ssh.program = \"my ssh's\"; or here: daneel config set ssh.program 'my ssh'\\''s' --scope local"
        );
        assert_eq!(
            nix_line(&["log", "level"], None, "log.level"),
            "take programs.daneel.settings.log.level out; or set log.level here with --scope local"
        );
    }

    /// Hand check D4, round 3: an unset takes the tables it emptied with it, from the key's up; an empty table that was there stays.
    #[test]
    fn an_unset_takes_its_empty_tables() {
        let text = "[hosts.host-a]\n\n[hosts.host-b]\nalias = \"x\"\n\n[hosts.host-c]\nalias = \"y\"\nssh = \"z\"\n";
        let t = daneel_toml::remove(text, &["hosts", "host-b", "alias"]).expect("remove");
        let t = emptied(t, &["hosts", "host-b", "alias"]).expect("emptied");
        assert!(
            !t.contains("host-b") && t.contains("[hosts.host-a]") && t.contains("[hosts.host-c]"),
            "{t}"
        );
        let t = daneel_toml::remove(&t, &["hosts", "host-c", "alias"]).expect("remove");
        let t = emptied(t, &["hosts", "host-c", "alias"]).expect("emptied");
        assert!(
            t.contains("[hosts.host-c]") && t.contains("ssh"),
            "a table with more in it stays: {t}"
        );
        // the last host's last key: its table, and then hosts with it
        let t = daneel_toml::remove(
            "[hosts.host-b]\nalias = \"x\"\n",
            &["hosts", "host-b", "alias"],
        )
        .expect("remove");
        let t = emptied(t, &["hosts", "host-b", "alias"]).expect("emptied");
        assert_eq!(
            daneel_toml::parse(&t).expect("parse").entries.len(),
            0,
            "{t}"
        );
    }

    /// A value with `${` stays text when pasted into Nix.
    #[test]
    fn a_nix_string_does_not_interpolate() {
        assert_eq!(
            nix_str("${builtins.readFile /x}"),
            "\"\\${builtins.readFile /x}\""
        );
        assert_eq!(nix_str("a\r\nb"), r#""a\r\nb""#);
        assert_eq!(nix_str("plain"), "\"plain\"");
        assert_eq!(
            nix_str("\u{e0b6} a\"b\\ $x\n\t"),
            "\"\u{e0b6} a\\\"b\\\\ $x\\n\\t\""
        );
    }
}
