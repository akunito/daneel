//! The files a configuration is made of, and which of them says what.

use super::{Config, build, check_name, invalid, keys, merge, wrong};
use crate::error::{Code, Error};
use daneel_json::Value;
use daneel_toml::key_text;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

/// Far more than any configuration; a table of forty thousand keys takes seconds to read.
const MAX_SIZE: usize = 256 * 1024;

pub struct Layer {
    pub file: PathBuf,
    pub(super) text: String,
    pub(crate) tree: Value,
    toml: Option<daneel_toml::Table>,
    /// `local.*`: what this machine says goes before its `machine` table.
    local: bool,
}

pub(super) fn is_toml(file: &Path) -> bool {
    file.extension().is_some_and(|x| x == "toml")
}

fn read_error(path: &Path, e: &std::io::Error) -> Error {
    Error::new(
        Code::ConfigRead,
        format!("cannot read {}: {e}", path.display()),
    )
}

impl Layer {
    pub(crate) fn read(file: &Path, local: bool) -> Result<Self, Error> {
        // No more than it takes to see that it is too large: it may be anything.
        let mut b = Vec::new();
        File::open(file)
            .and_then(|f| f.take(MAX_SIZE as u64 + 4).read_to_end(&mut b))
            .map_err(|e| read_error(file, &e))?;
        // Some editors start a file with one.
        let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&b);
        Self::parse(file, b, local)
    }

    pub(super) fn parse(file: &Path, b: &[u8], local: bool) -> Result<Self, Error> {
        if b.len() > MAX_SIZE {
            let m = format!("{} is larger than 256 KB", file.display());
            return Err(Error::new(Code::ConfigRead, m));
        }
        let syntax =
            |e: String, line| Error::new(Code::ConfigSyntax, e).from_file(place(file, Some(line)));
        let toml = if is_toml(file) {
            Some(daneel_toml::parse_bytes(b).map_err(|e| syntax(e.to_string(), e.line))?)
        } else {
            None
        };
        let tree = match &toml {
            Some(t) => t.to_json(),
            None => daneel_json::parse_bytes(b).map_err(|e| syntax(e.to_string(), e.line))?,
        };
        if tree.as_object().is_none() {
            let m = format!("must be an object, not {}", tree.kind());
            return Err(Error::new(Code::ConfigInvalid, m).from_file(place(file, None)));
        }
        let layer = Layer {
            file: file.to_owned(),
            text: String::from_utf8_lossy(b).into_owned(),
            tree,
            toml,
            local,
        };
        if let Some(path) = layer.toml.as_ref().and_then(date) {
            let at = layer.says(&path).map(|(_, at)| at).unwrap_or_default();
            return Err(invalid(&key_text(&path), "a date has no use here").from_file(at));
        }
        Ok(layer)
    }

    /// The file and, in TOML, the line that says it.
    fn says(&self, path: &[&str]) -> Option<(&Value, String)> {
        let v = path.iter().try_fold(&self.tree, |v, k| v.get(k))?;
        let line = self.toml.as_ref().and_then(|t| t.line(&self.text, path));
        Some((v, place(&self.file, line)))
    }
}

fn place(file: &Path, line: Option<usize>) -> String {
    match line {
        Some(n) => format!("{}:{n}", file.display()),
        None => file.display().to_string(),
    }
}

fn refs(path: &[String]) -> Vec<&str> {
    path.iter().map(String::as_str).collect()
}

/// The key of the first date there is.
fn date(t: &daneel_toml::Table) -> Option<Vec<&str>> {
    t.entries.iter().find_map(|e| {
        let mut path = match &e.value {
            daneel_toml::Value::Date(..) => Vec::new(),
            daneel_toml::Value::Table(t) => date(t)?,
            _ => return None,
        };
        path.insert(0, &e.key);
        Some(path)
    })
}

/// The last one that says something wins; `machine.<self.name>` comes right before the local ones.
pub struct Layers(pub(super) Vec<Layer>);

/// One key: what it is, and everything that says so, the winner first.
pub struct Explained {
    pub key: String,
    /// `None`: not set anywhere.
    pub value: Option<Value>,
    /// What an unset key amounts to.
    pub default: Option<&'static str>,
    pub from: Vec<String>,
    /// For each of `from`: whether it is this machine's `[machine.<self.name>]` table of its file (the settings popup's machine layer).
    pub machine: Vec<bool>,
}

impl Layers {
    /// `config`, `config.d/*` in name order, `local`; each in `.json` or `.toml`.
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let layers = Self::load_any(dir)?;
        if layers.0.is_empty() {
            return Err(Error::new(
                Code::ConfigMissing,
                format!("no configuration in {}", dir.display()),
            ));
        }
        Ok(layers)
    }

    pub(super) fn load_any(dir: &Path) -> Result<Self, Error> {
        let mut layers = Vec::new();
        layers.extend(either(dir, "config")?);
        let parts = dir.join("config.d");
        match std::fs::read_dir(&parts) {
            Ok(entries) => {
                let mut files = Vec::new();
                for e in entries {
                    let p = e.map_err(|e| read_error(&parts, &e))?.path();
                    if p.extension().is_some_and(|x| x == "json" || x == "toml") {
                        files.push(p);
                    }
                }
                files.sort();
                for f in files {
                    layers.push(Layer::read(&f, false)?);
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(read_error(&parts, &e)),
        }
        layers.extend(either(dir, "local")?);
        Ok(Layers(layers))
    }

    /// One file alone.
    pub fn file(file: &Path) -> Result<Self, Error> {
        Ok(Layers(vec![Layer::read(file, false)?]))
    }

    pub(super) fn of(tree: Value) -> Self {
        Layers(vec![Layer {
            file: PathBuf::new(),
            text: String::new(),
            tree,
            toml: None,
            local: false,
        }])
    }

    pub fn config(&self) -> Result<Config, Error> {
        self.resolve().map(|(c, _)| c).map_err(|e| {
            let place = e.path.as_deref().and_then(|p| {
                let path = daneel_toml::parse_key(p).ok()?;
                let said = self.0.iter().rev().find_map(|l| l.says(&refs(&path)));
                said.map(|(_, place)| place)
            });
            match place {
                Some(p) if !p.is_empty() && e.file.is_none() => e.from_file(p),
                _ => e,
            }
        })
    }

    /// Everything the files say, before and after the machine's table.
    fn merged(&self) -> Merged {
        let mut m = Merged {
            shared: Value::object([]),
            machine: None,
            local: Value::object([]),
        };
        for l in &self.0 {
            let mut tree = l.tree.clone();
            if let Value::Object(o) = &mut tree
                && let Some(i) = o.iter().position(|(k, _)| k == "machine")
            {
                let t = o.remove(i).1;
                match &mut m.machine {
                    None => m.machine = Some(t),
                    Some(have) => merge(have, t),
                }
            }
            merge(if l.local { &mut m.local } else { &mut m.shared }, tree);
        }
        m
    }

    /// The configuration, and the tree it was built from. `theme.contrast = "refuse"` applies to the configuration of this machine only
    /// (audit D6c-1): the checks of the others' tables, and of the base before the machine's own table, are of syntax.
    fn resolve(&self) -> Result<(Config, Value), Error> {
        let Merged {
            shared,
            machine,
            local,
        } = self.merged();
        let mut tree = shared.clone();
        merge(&mut tree, local.clone());
        // First without the machine tables, or its own errors would be blamed on the first of them.
        let base = build(&tree)?;
        let Some(m) = machine else {
            return refused(base, None, None).map(|c| (c, tree));
        };
        let tables = m
            .as_object()
            .ok_or_else(|| wrong("machine", "an object", &m))?;
        // The machine tables are checked in full even when they are another machine's: the same file is shared by all.
        for (name, t) in tables {
            let path = key_text(&["machine", name]);
            check_name(name, &path)?;
            if t.as_object().is_none() {
                return Err(wrong(&path, "an object", t));
            }
            if let Some(inner) = ["machine", "self"].into_iter().find(|k| t.get(k).is_some()) {
                return Err(invalid(
                    &format!("{path}.{inner}"),
                    "not allowed inside a machine table",
                ));
            }
            // Over what is right here: what another machine's own files say is not known, so what is wrong can only be in this table.
            let mut with = tree.clone();
            merge(&mut with, t.clone());
            // As it will be on that machine.
            let own = Value::object([("self", Value::object([("name", Value::from(&**name))]))]);
            merge(&mut with, own);
            build(&with).map_err(|mut e| {
                e.path = e.path.map(|p| format!("{path}.{p}"));
                e
            })?;
        }
        let Some((n, t)) = base
            .self_name
            .as_ref()
            .and_then(|n| m.get(n).map(|t| (n, t)))
        else {
            return refused(base, None, None).map(|c| (c, tree));
        };
        let mut tree = shared;
        merge(&mut tree, t.clone());
        merge(&mut tree, local.clone());
        refused(build(&tree)?, Some((n, t)), Some(&local)).map(|c| (c, tree))
    }

    /// The names of the hosts the files set, in the order the files give them (the `Config`'s `hosts` are sorted by name).
    pub fn host_order(&self) -> Result<Vec<String>, Error> {
        let (_, tree) = self.resolve()?;
        Ok(tree
            .get("hosts")
            .and_then(Value::as_object)
            .map(|o| o.iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default())
    }

    /// Every key that is set, and those that are not; or the one named, or those under it.
    pub fn explain(&self, key: Option<&str>) -> Result<Vec<Explained>, Error> {
        self.config()?;
        let (config, mut tree) = self.resolve()?;
        let own = config.self_name.as_deref();
        let path = key.map(parse_key).transpose()?.unwrap_or_default();
        let path = refs(&path);
        if path.first() == Some(&"machine")
            && let (Some(m), Value::Object(o)) = (self.merged().machine, &mut tree)
        {
            o.push(("machine".to_owned(), m));
        }
        let mut out = Vec::new();
        let set = path.iter().try_fold(&tree, |v, k| v.get(k));
        if let Some(v) = set {
            self.leaves(v, &mut path.clone(), own, &mut out);
        }
        // `hosts.<name>.ssh` is the key `hosts.host-a.ssh`, and what there would be under `hosts`.
        let inner = match path.as_slice() {
            ["machine"] => &[],
            ["machine", _, inner @ ..] => inner,
            p => p,
        };
        for key in keys::ALL {
            let (k, default) = (key.name, keys::default_text(key));
            let parts: Vec<&str> = k.split('.').collect();
            let mut pairs = parts.iter().zip(inner);
            if parts.len() < inner.len() || !pairs.all(|(k, p)| k.starts_with('<') || k == p) {
                continue;
            }
            let exact = parts.len() == inner.len();
            // a dormant key is told only when it is asked for by its name (`config get ui.lang`), or set in a file (above)
            if !exact && keys::dormant(k) {
                continue;
            }
            // Any number of hosts could be listed as not set.
            let one = exact
                || !k.contains('<')
                || (inner.len() < 2 && set.is_none() && !inner.is_empty());
            let name = [&path[..], &parts[inner.len()..]].concat();
            let name = if name.iter().any(|n| n.starts_with('<')) {
                name.join(".")
            } else {
                key_text(&name)
            };
            if one
                && path.first() != Some(&"machine")
                && !out.iter().any(|e: &Explained| e.key == name)
            {
                out.push(unset(name, default));
            }
        }
        if let (true, Some(key)) = (out.is_empty(), key) {
            return Err(invalid(key, "nothing here sets it"));
        }
        out.sort_by(|a, b| a.key.cmp(&b.key));
        Ok(out)
    }

    fn leaves<'v>(
        &self,
        v: &'v Value,
        path: &mut Vec<&'v str>,
        own: Option<&str>,
        out: &mut Vec<Explained>,
    ) {
        match v.as_object() {
            Some(o) if !o.is_empty() => {
                for (k, v) in o {
                    path.push(k);
                    self.leaves(v, path, own, out);
                    path.pop();
                }
            }
            _ if path.is_empty() => {}
            _ => {
                let (from, machine) = self.sources(path, own).into_iter().unzip();
                out.push(Explained {
                    key: key_text(path),
                    value: Some(v.clone()),
                    default: None,
                    from,
                    machine,
                });
            }
        }
    }

    /// Who says it, the winner first.
    fn sources(&self, path: &[&str], own: Option<&str>) -> Vec<(String, bool)> {
        let all = |local: bool| {
            self.0
                .iter()
                .rev()
                .filter(move |l| l.local == local)
                .filter_map(move |l| l.says(path))
        };
        let machine: Vec<&str> = own.map_or(Vec::new(), |n| [&["machine", n], path].concat());
        let tables = self
            .0
            .iter()
            .rev()
            .filter(|_| own.is_some())
            .filter_map(|l| l.says(&machine));
        all(true)
            .map(|(_, place)| (place, false))
            .chain(tables.map(|(_, place)| (place, true)))
            .chain(all(false).map(|(_, place)| (place, false)))
            .collect()
    }
}

struct Merged {
    shared: Value,
    machine: Option<Value>,
    local: Value,
}

fn unset(key: String, default: Option<&'static str>) -> Explained {
    Explained {
        key,
        value: None,
        default,
        from: Vec::new(),
        machine: Vec::new(),
    }
}

pub(super) fn parse_key(key: &str) -> Result<Vec<String>, Error> {
    daneel_toml::parse_key(key).map_err(|_| Error::new(Code::Usage, format!("not a key: {key:?}")))
}

/// `name.json` or `name.toml`. Both would leave open which of them counts.
fn either(dir: &Path, name: &str) -> Result<Option<Layer>, Error> {
    let mut found = Vec::new();
    for ext in ["json", "toml"] {
        let f = dir.join(format!("{name}.{ext}"));
        match std::fs::symlink_metadata(&f) {
            // A dangling symlink is a broken installation, not an absent layer.
            Ok(_) => found.push(f),
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            Err(e) => return Err(read_error(&f, &e)),
        }
    }
    match found.as_slice() {
        [] => Ok(None),
        [f] => Layer::read(f, name == "local").map(Some),
        _ => Err(Error::new(
            Code::ConfigInvalid,
            format!(
                "{}: there is a {name}.json and a {name}.toml; only one can stay",
                dir.display()
            ),
        )),
    }
}

/// With a new text for a file in place of the one there is: `local.toml` last, `config.toml` first.
pub(super) fn with_layer(layers: &mut Layers, layer: Layer) {
    if layer.local {
        layers.0.retain(|l| !l.local);
        layers.0.push(layer);
    } else if let Some(at) = layers.0.iter().position(|l| l.file == layer.file) {
        layers.0[at] = layer;
    } else {
        layers.0.insert(0, layer);
    }
}

/// `theme.contrast = "refuse"`: the first low token is an error, at the machine's table when that is where it is set and local.toml does
/// not set it over that (so that the file that says it is found; re-review D6c).
fn refused(
    c: Config,
    own: Option<(&String, &Value)>,
    local: Option<&Value>,
) -> Result<Config, Error> {
    let Some(mut e) = c.theme.refusal() else {
        return Ok(c);
    };
    if let (Some((name, t)), Some(p)) = (own, e.path.clone()) {
        let at = |v: &Value| p.split('.').try_fold(v, |v, k| v.get(k)).is_some();
        if at(t) && !local.is_some_and(at) {
            e.path = Some(format!("{}.{p}", key_text(&["machine", name])));
        }
    }
    Err(e)
}
