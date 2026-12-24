//! An inbox order, read strictly (docs/inbox.md, section 2): one line, its JSON read here and not by daneel-json (a duplicate key, a float,
//! a negative number and a raw control character are refusals of the line; a lone surrogate is kept, for the text rule to refuse), every
//! rule checked in the order tests/inbox/v1/README.md gives, the first broken one named by a word of the contract's closed list. Nothing
//! here claims, stores or pastes: what this machine knows comes in as a `Here`.

/// A base32 character's value (lower case, RFC 4648's alphabet).
fn value(c: u8) -> Option<u8> {
    match c {
        b'a'..=b'z' => Some(c - b'a'),
        b'2'..=b'7' => Some(c - b'2' + 26),
        _ => None,
    }
}

/// Whether `s` is an id in the one spelling of the contract: 16 bytes as 26 base32 characters, lower case, no padding; the last carries 3
/// bits, and the 2 below them are zero.
pub fn is_spelled(s: &str) -> bool {
    s.len() == 26
        && s.bytes().all(|c| value(c).is_some())
        && s.as_bytes()
            .get(25)
            .and_then(|c| value(*c))
            .is_some_and(|v| v & 3 == 0)
}

/// The largest line, without its LF.
pub const MAX_LINE: usize = 64 * 1024;
/// The largest `text` field, in bytes, the materials line not counted.
pub const MAX_TEXT: usize = 16 * 1024;
/// The largest inbox folder (`$XDG_STATE_HOME/daneel/inbox`) the inbox runs under: what bounds the materials line.
pub const MAX_FOLDER: usize = 1024;
/// The longest materials line: a blank line, then 8 paths `<folder>/<id>/<n>.<type>`.
pub const MAX_MATERIALS_LINE: usize = 1 + MAX_MATERIALS * (1 + MAX_FOLDER + 1 + 26 + 1 + 1 + 1 + 4);
pub const MAX_MATERIALS: usize = 8;
pub const MAX_MATERIAL: u64 = 1024 * 1024;
/// How far JSON may nest, an order's and a material's: the parser recurses, and a line of 64 KiB of `[` overflowed even an 8 MiB stack
/// (measured in release, which aborts on it: the whole service, at every offer of the same order). An order needs 3.
pub const MAX_DEPTH: usize = 64;
const MINUTES_AHEAD: u64 = 5 * 60;
const DAY: u64 = 24 * 60 * 60;

/// Why an order is refused: the contract's closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Version,
    UnknownField,
    BadLine,
    BadJson,
    BadId,
    NotThisHost,
    BadAct,
    BadAgent,
    UnknownSession,
    SharedSession,
    UnknownProject,
    ProjectsOff,
    BadText,
    TextTooLong,
    BadOrigin,
    BadNotify,
    BadMaterial,
    MaterialMismatch,
    MaterialType,
    MaterialFetch,
    BadTime,
    Expired,
    NonceConflict,
    NotSigned,
}

impl Reason {
    pub const ALL: [Reason; 24] = {
        use Reason::*;
        [
            Version,
            UnknownField,
            BadLine,
            BadJson,
            BadId,
            NotThisHost,
            BadAct,
            BadAgent,
            UnknownSession,
            SharedSession,
            UnknownProject,
            ProjectsOff,
            BadText,
            TextTooLong,
            BadOrigin,
            BadNotify,
            BadMaterial,
            MaterialMismatch,
            MaterialType,
            MaterialFetch,
            BadTime,
            Expired,
            NonceConflict,
            NotSigned,
        ]
    };

    /// The reason of a word on the wire.
    pub fn from_word(w: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.word() == w)
    }

    /// Its word on the wire.
    pub fn word(self) -> &'static str {
        use Reason::*;
        match self {
            Version => "version",
            UnknownField => "unknown_field",
            BadLine => "bad_line",
            BadJson => "bad_json",
            BadId => "bad_id",
            NotThisHost => "not_this_host",
            BadAct => "bad_act",
            BadAgent => "bad_agent",
            UnknownSession => "unknown_session",
            SharedSession => "shared_session",
            UnknownProject => "unknown_project",
            ProjectsOff => "projects_off",
            BadText => "bad_text",
            TextTooLong => "text_too_long",
            BadOrigin => "bad_origin",
            BadNotify => "bad_notify",
            BadMaterial => "bad_material",
            MaterialMismatch => "material_mismatch",
            MaterialType => "material_type",
            MaterialFetch => "material_fetch",
            BadTime => "bad_time",
            Expired => "expired",
            NonceConflict => "nonce_conflict",
            NotSigned => "not_signed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Opencode,
}

impl Agent {
    pub fn word(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Opencode => "opencode",
        }
    }

    fn from_word(w: &str) -> Option<Agent> {
        match w {
            "claude" => Some(Agent::Claude),
            "opencode" => Some(Agent::Opencode),
            _ => None,
        }
    }
}

/// Who made a text or a material, as the writer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Own,
    Others,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notify {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Md,
    Txt,
    Json,
    Png,
    Jpg,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Md => "md",
            Kind::Txt => "txt",
            Kind::Json => "json",
            Kind::Png => "png",
            Kind::Jpg => "jpg",
        }
    }
}

/// Where the text goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Into the session this random id names.
    Leave { session: String },
    /// Into a new session in the folder this word names in this machine's own list.
    Start { project: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Material {
    pub title: String,
    pub kind: Kind,
    pub sha256: String,
    pub length: u64,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub id: String,
    pub act: Act,
    pub agent: Agent,
    pub text: String,
    pub origin: Origin,
    pub notify: Notify,
    pub materials: Vec<Material>,
    pub nonce: String,
    pub created_at: u64,
    pub expires_at: u64,
}

/// A session of this machine, as the order is checked against it.
#[derive(Debug, Clone)]
pub struct Session {
    pub rid: String,
    pub agent: Agent,
    /// How many panes carry its id.
    pub panes: u32,
}

/// What this machine knows when it reads an order.
#[derive(Debug, Clone)]
pub struct Here {
    pub now: u64,
    pub host: String,
    pub sessions: Vec<Session>,
    /// inbox.projects' words, with inbox.report_project on; `None`: off.
    pub projects: Option<Vec<String>>,
    pub require_signature: bool,
    /// Orders stored here: their id and nonce.
    pub stored: Vec<(String, String)>,
}

/// Reads an order's line, its bytes exactly (with its LF). `signed`: the claim came with a signature (checked elsewhere).
pub fn read(line: &[u8], here: &Here, signed: bool) -> Result<Order, Reason> {
    use Reason::*;
    let body = match line.split_last() {
        Some((b'\n', body)) => body,
        _ => return Err(BadLine),
    };
    if body.len() > MAX_LINE || body.contains(&b'\n') || body.starts_with(&[0xef, 0xbb, 0xbf]) {
        return Err(BadLine);
    }
    let Ok(text) = std::str::from_utf8(body) else {
        return Err(BadLine);
    };
    let fields = match Json::parse(text) {
        Ok(Value::Object(fields)) => fields,
        Err(true) => return Err(BadLine),
        _ => return Err(BadJson),
    };
    // a line of another version is not read further
    match find(&fields, "v") {
        Some(Value::Int(1)) => {}
        Some(Value::Int(_)) => return Err(Version),
        _ => return Err(BadJson),
    }
    let order = typed(&fields)?;
    if fields.iter().any(|(k, _)| !FIELDS.contains(&k.as_str())) {
        return Err(UnknownField);
    }
    check(order, here, signed)
}

const FIELDS: [&str; 14] = [
    "v",
    "id",
    "host",
    "act",
    "session",
    "project",
    "agent",
    "text",
    "origin",
    "notify",
    "materials",
    "nonce",
    "created_at",
    "expires_at",
];
const MATERIAL_FIELDS: [&str; 5] = ["title", "type", "sha256", "length", "origin"];

/// The line's fields as their types: what the JSON says, before any rule of section 2.
struct Typed<'a> {
    id: &'a Str,
    host: &'a Str,
    act: &'a Str,
    session: Option<&'a Str>,
    project: Option<&'a Str>,
    agent: &'a Str,
    text: &'a Str,
    origin: Option<&'a Str>,
    notify: Option<&'a Str>,
    materials: Vec<TypedMaterial<'a>>,
    nonce: &'a Str,
    created_at: u64,
    expires_at: u64,
}

struct TypedMaterial<'a> {
    title: &'a Str,
    kind: &'a Str,
    sha256: &'a Str,
    length: u64,
    origin: Option<&'a Str>,
}

fn find<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn string<'a>(fields: &'a [(String, Value)], key: &str) -> Result<&'a Str, Reason> {
    match find(fields, key) {
        Some(Value::Str(s)) => Ok(s),
        _ => Err(Reason::BadJson),
    }
}

/// A string or null (present either way).
fn nullable<'a>(fields: &'a [(String, Value)], key: &str) -> Result<Option<&'a Str>, Reason> {
    match find(fields, key) {
        Some(Value::Str(s)) => Ok(Some(s)),
        Some(Value::Null) => Ok(None),
        _ => Err(Reason::BadJson),
    }
}

/// A string that may be missing (its default then), never null.
fn optional<'a>(fields: &'a [(String, Value)], key: &str) -> Result<Option<&'a Str>, Reason> {
    match find(fields, key) {
        Some(Value::Str(s)) => Ok(Some(s)),
        None => Ok(None),
        _ => Err(Reason::BadJson),
    }
}

fn int(fields: &[(String, Value)], key: &str) -> Result<u64, Reason> {
    match find(fields, key) {
        Some(Value::Int(n)) => Ok(*n),
        _ => Err(Reason::BadJson),
    }
}

fn typed(fields: &[(String, Value)]) -> Result<Typed<'_>, Reason> {
    let Some(Value::Array(list)) = find(fields, "materials") else {
        return Err(Reason::BadJson);
    };
    let mut materials = Vec::with_capacity(list.len().min(MAX_MATERIALS + 1));
    for m in list {
        let Value::Object(m) = m else {
            return Err(Reason::BadJson);
        };
        materials.push(TypedMaterial {
            title: string(m, "title")?,
            kind: string(m, "type")?,
            sha256: string(m, "sha256")?,
            length: int(m, "length")?,
            origin: optional(m, "origin")?,
        });
    }
    let t = Typed {
        id: string(fields, "id")?,
        host: string(fields, "host")?,
        act: string(fields, "act")?,
        session: nullable(fields, "session")?,
        project: nullable(fields, "project")?,
        agent: string(fields, "agent")?,
        text: string(fields, "text")?,
        origin: optional(fields, "origin")?,
        notify: optional(fields, "notify")?,
        materials,
        nonce: string(fields, "nonce")?,
        created_at: int(fields, "created_at")?,
        expires_at: int(fields, "expires_at")?,
    };
    for m in list {
        if let Value::Object(m) = m
            && m.iter()
                .any(|(k, _)| !MATERIAL_FIELDS.contains(&k.as_str()))
        {
            return Err(Reason::UnknownField);
        }
    }
    Ok(t)
}

fn check(t: Typed<'_>, here: &Here, signed: bool) -> Result<Order, Reason> {
    use Reason::*;
    let id = word(t.id).filter(|s| is_spelled(s)).ok_or(BadId)?;
    let nonce = word(t.nonce).filter(|s| is_spelled(s)).ok_or(BadId)?;
    if word(t.host) != Some(here.host.as_str()) {
        return Err(NotThisHost);
    }
    let act = match (word(t.act), t.session, t.project) {
        (Some("leave"), Some(s), None) => Act::Leave {
            session: s.text.clone(),
        },
        (Some("start"), None, Some(p)) => Act::Start {
            project: p.text.clone(),
        },
        _ => return Err(BadAct),
    };
    let agent = word(t.agent).and_then(Agent::from_word).ok_or(BadAgent)?;
    match &act {
        Act::Leave { session } => {
            let Some(s) = here.sessions.iter().find(|s| s.rid == *session) else {
                return Err(UnknownSession);
            };
            if s.agent != agent {
                return Err(BadAgent);
            }
            if s.panes != 1 {
                return Err(SharedSession);
            }
        }
        Act::Start { project } => match &here.projects {
            None => return Err(ProjectsOff),
            Some(list) if !list.iter().any(|w| w == project) => return Err(UnknownProject),
            Some(_) => {}
        },
    }
    if t.text.lone || t.text.text.is_empty() || !text_rule(&t.text.text, false) {
        return Err(BadText);
    }
    // the text field alone: a sender cannot know this machine's folder, so the same order holds on every machine (the materials line is
    // Daneel's own, bounded by itself)
    if t.text.text.len() > MAX_TEXT {
        return Err(TextTooLong);
    }
    let origin = origin_of(t.origin).ok_or(BadOrigin)?;
    let notify = match t.notify.map(word) {
        None => Notify::Normal,
        Some(Some("low")) => Notify::Low,
        Some(Some("normal")) => Notify::Normal,
        Some(Some("high")) => Notify::High,
        Some(_) => return Err(BadNotify),
    };
    if t.materials.len() > MAX_MATERIALS {
        return Err(BadMaterial);
    }
    let mut materials = Vec::with_capacity(t.materials.len());
    for m in &t.materials {
        let title = &m.title.text;
        let chars = title.chars().count();
        let kind = match word(m.kind) {
            Some("md") => Kind::Md,
            Some("txt") => Kind::Txt,
            Some("json") => Kind::Json,
            Some("png") => Kind::Png,
            Some("jpg") => Kind::Jpg,
            _ => return Err(BadMaterial),
        };
        let sha = word(m.sha256)
            .filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
            .ok_or(BadMaterial)?;
        if m.title.lone
            || !(1..=64).contains(&chars)
            || !text_rule(title, true)
            || m.length > MAX_MATERIAL
            || materials.iter().any(|o: &Material| o.sha256 == sha)
        {
            return Err(BadMaterial);
        }
        materials.push(Material {
            title: title.clone(),
            kind,
            sha256: sha.to_owned(),
            length: m.length,
            origin: origin_of(m.origin).ok_or(BadMaterial)?,
        });
    }
    let life = t.expires_at.checked_sub(t.created_at).filter(|l| *l > 0);
    let most = if matches!(act, Act::Start { .. }) {
        DAY
    } else {
        7 * DAY
    };
    if t.created_at > here.now.saturating_add(MINUTES_AHEAD) || life.is_none_or(|l| l > most) {
        return Err(BadTime);
    }
    if t.expires_at <= here.now {
        return Err(Expired);
    }
    if here.stored.iter().any(|(i, n)| i == id && n != nonce) {
        return Err(NonceConflict);
    }
    if here.require_signature && !signed {
        return Err(NotSigned);
    }
    Ok(Order {
        id: id.to_owned(),
        act,
        agent,
        text: t.text.text.clone(),
        origin,
        notify,
        materials,
        nonce: nonce.to_owned(),
        created_at: t.created_at,
        expires_at: t.expires_at,
    })
}

/// A string with no lone surrogate, as text.
fn word(s: &Str) -> Option<&str> {
    (!s.lone).then_some(s.text.as_str())
}

fn origin_of(s: Option<&Str>) -> Option<Origin> {
    match s.map(|s| (!s.lone).then_some(s.text.as_str())) {
        None => Some(Origin::Unknown),
        Some(Some("own")) => Some(Origin::Own),
        Some(Some("others")) => Some(Origin::Others),
        Some(Some("unknown")) => Some(Origin::Unknown),
        Some(_) => None,
    }
}

/// What the pasted text ends with when there are materials: a blank line, then each file's path on a line, `<folder>/<n>.<type>` (`folder`:
/// the order's own, under the inbox folder). Its length, in bytes; at most MAX_MATERIALS_LINE under a folder that fits.
pub fn materials_line<'a>(folder: &str, kinds: impl Iterator<Item = &'a str>) -> usize {
    let mut n = 0;
    let mut len = 0;
    for k in kinds {
        n += 1;
        len += 1 + folder.len() + 1 + digits(n) + 1 + k.len();
    }
    if n == 0 { 0 } else { len + 1 }
}

fn digits(mut n: usize) -> usize {
    let mut d = 1;
    while n >= 10 {
        n /= 10;
        d += 1;
    }
    d
}

/// The text rule of section 2: no control character but newline and tab (in a title, neither), no C1 control, no line or paragraph
/// separator, no format character, no variation selector but U+FE0F (an emoji's own).
pub fn text_rule(s: &str, title: bool) -> bool {
    s.chars().all(|c| allowed(c, title))
}

fn allowed(c: char, title: bool) -> bool {
    let u = c as u32;
    match u {
        0x0a | 0x09 => !title,
        0x00..=0x1f | 0x7f..=0x9f => false,
        0x2028 | 0x2029 => false,
        0xfe0f => true,
        // variation selectors (and Mongolian's free ones)
        0xfe00..=0xfe0e | 0xe0100..=0xe01ef | 0x180b..=0x180d | 0x180f => false,
        _ => !is_format(u),
    }
}

/// Unicode's format characters (General_Category Cf, Unicode 16, checked against Python's unicodedata 16.0.0): bidirectional marks,
/// zero-width ones, the soft hyphen and the rest of the category; and the whole Tags block.
fn is_format(u: u32) -> bool {
    matches!(
        u,
        0x00ad
            | 0x0600..=0x0605
            | 0x061c
            | 0x06dd
            | 0x070f
            | 0x0890..=0x0891
            | 0x08e2
            | 0x180e
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x2064
            | 0x2066..=0x206f
            | 0xfeff
            | 0xfff9..=0xfffb
            | 0x110bd
            | 0x110cd
            | 0x13430..=0x1343f
            | 0x1bca0..=0x1bca3
            | 0x1d173..=0x1d17a
            // the whole Tags block, its unassigned code points too
            | 0xe0000..=0xe007f
    )
}

/// A fetched material against what the order declared: its length and SHA-256 (`sha256`: the hex of the bytes, computed by the caller,
/// which runs the program for it), then its type as far as is cheap.
pub fn check_material(m: &Material, bytes: &[u8], sha256: &str) -> Result<(), Reason> {
    if bytes.len() as u64 != m.length || sha256 != m.sha256 {
        return Err(Reason::MaterialMismatch);
    }
    let fits = match m.kind {
        Kind::Png => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        Kind::Jpg => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        Kind::Json => std::str::from_utf8(bytes).is_ok_and(Json::lenient),
        Kind::Md | Kind::Txt => std::str::from_utf8(bytes).is_ok_and(|t| text_rule(t, false)),
    };
    if fits {
        Ok(())
    } else {
        Err(Reason::MaterialType)
    }
}

/// An order offered by the long poll: its id and the length of its line, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub id: String,
    pub length: u64,
}

/// At most this many orders in one answer of the long poll.
pub const MAX_OFFERS: usize = 32;

/// The long poll's answer (section 3): `{"v":1,"orders":[{"id","length"}]}`, read as strictly as an order (another version, an unknown
/// field, more than 32, an id not in the one spelling: none of it is read). Leading and trailing whitespace of an HTTP body is fine.
pub fn read_offers(body: &[u8]) -> Option<Vec<Offer>> {
    let Ok(Value::Object(f)) = Json::parse(std::str::from_utf8(body).ok()?.trim()) else {
        return None;
    };
    if find(&f, "v") != Some(&Value::Int(1)) || f.len() != 2 {
        return None;
    }
    let Some(Value::Array(list)) = find(&f, "orders") else {
        return None;
    };
    if list.len() > MAX_OFFERS {
        return None;
    }
    list.iter()
        .map(|o| {
            let Value::Object(o) = o else { return None };
            if o.len() != 2 {
                return None;
            }
            let id = string(o, "id")
                .ok()
                .and_then(word)
                .filter(|s| is_spelled(s))?;
            Some(Offer {
                id: id.to_owned(),
                length: int(o, "length").ok()?,
            })
        })
        .collect()
}

/// The claim's answer (section 3): `{"v":1,"order":"<the line>","sig":"<signature>"|null}`: the line's bytes, and the signature if any.
/// The line is a JSON string: its LF comes as `\n` (a lone surrogate in it is no line: refused).
pub fn read_claim(body: &[u8]) -> Option<(Vec<u8>, Option<String>)> {
    let Ok(Value::Object(f)) = Json::parse(std::str::from_utf8(body).ok()?.trim()) else {
        return None;
    };
    if find(&f, "v") != Some(&Value::Int(1)) || f.len() != 3 {
        return None;
    }
    let line = string(&f, "order").ok().and_then(word)?;
    let sig = match find(&f, "sig") {
        Some(Value::Null) => None,
        Some(Value::Str(s)) => Some(word(s)?.to_owned()),
        _ => return None,
    };
    Some((line.as_bytes().to_vec(), sig))
}

fn fields_of(line: &[u8]) -> Option<Vec<(String, Value)>> {
    let text = std::str::from_utf8(line.strip_suffix(b"\n")?).ok()?;
    match Json::parse(text) {
        Ok(Value::Object(f)) => Some(f),
        _ => None,
    }
}

/// A stored line's expiry, for a line already read once (its folder's order): none when it is not a line of this version.
pub fn expires_at(line: &[u8]) -> Option<u64> {
    int(&fields_of(line)?, "expires_at").ok()
}

/// A stored line's nonce, as `expires_at`.
pub fn nonce_of(line: &[u8]) -> Option<String> {
    string(&fields_of(line)?, "nonce")
        .ok()
        .and_then(word)
        .map(str::to_owned)
}

/// A string as the line had it; `lone`: an escaped surrogate without its pair was in it (written as U+FFFD in `text`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Str {
    text: String,
    lone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Null,
    Bool,
    Int(u64),
    Str(Str),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

/// The strict JSON of an order, and the lenient one of a JSON material (floats, negative numbers and duplicate keys fine; at most 64 deep).
struct Json<'a> {
    s: &'a str,
    b: &'a [u8],
    at: usize,
    strict: bool,
    depth: usize,
}

impl<'a> Json<'a> {
    /// `Err(true)`: a whole value with something after it (the line's fault, not the JSON's).
    fn parse(text: &'a str) -> Result<Value, bool> {
        let mut p = Json {
            s: text,
            b: text.as_bytes(),
            at: 0,
            strict: true,
            depth: 0,
        };
        let v = p.value().ok_or(false)?;
        if p.at == p.b.len() { Ok(v) } else { Err(true) }
    }

    fn lenient(text: &'a str) -> bool {
        let mut p = Json {
            s: text,
            b: text.as_bytes(),
            at: 0,
            strict: false,
            depth: 0,
        };
        let ok = p.value().is_some();
        p.space();
        ok && p.at == p.b.len()
    }

    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.b.get(self.at) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.space();
        if self.b.get(self.at) == Some(&c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn word(&mut self, w: &[u8]) -> bool {
        if self.b.get(self.at..).is_some_and(|r| r.starts_with(w)) {
            self.at += w.len();
            true
        } else {
            false
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.space();
        match *self.b.get(self.at)? {
            b'{' => self.nested(|p| p.object()),
            b'[' => self.nested(|p| p.array()),
            b'"' => self.string().map(Value::Str),
            b'n' => self.word(b"null").then_some(Value::Null),
            b't' => self.word(b"true").then_some(Value::Bool),
            b'f' => self.word(b"false").then_some(Value::Bool),
            b'0'..=b'9' | b'-' => self.number(),
            _ => None,
        }
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self) -> Option<Value>) -> Option<Value> {
        if self.depth == MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let v = f(self);
        self.depth -= 1;
        v
    }

    fn object(&mut self) -> Option<Value> {
        self.at += 1;
        let mut fields: Vec<(String, Value)> = Vec::new();
        if self.eat(b'}') {
            return Some(Value::Object(fields));
        }
        loop {
            self.space();
            let k = self.string()?;
            if !self.eat(b':') {
                return None;
            }
            let v = self.value()?;
            if self.strict {
                if k.lone {
                    return None;
                }
                fields.push((k.text, v));
            }
            if self.eat(b'}') {
                // a duplicate key: sorted once, not each key against all before it (8281 keys took 236 ms that way, measured)
                let mut keys: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
                keys.sort_unstable();
                if keys.windows(2).any(|w| w.first() == w.last()) {
                    return None;
                }
                return Some(Value::Object(fields));
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }

    fn array(&mut self) -> Option<Value> {
        self.at += 1;
        let mut items = Vec::new();
        if self.eat(b']') {
            return Some(Value::Array(items));
        }
        loop {
            let v = self.value()?;
            if self.strict {
                items.push(v);
            }
            if self.eat(b']') {
                return Some(Value::Array(items));
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.at;
        if self.b.get(self.at) == Some(&b'-') {
            if self.strict {
                return None;
            }
            self.at += 1;
        }
        let digits = |p: &mut Self| {
            let s = p.at;
            while p.b.get(p.at).is_some_and(u8::is_ascii_digit) {
                p.at += 1;
            }
            p.at - s
        };
        let int = digits(self);
        if int == 0 || (int > 1 && self.b.get(self.at - int) == Some(&b'0')) {
            return None;
        }
        let whole = self.at;
        if self.b.get(self.at) == Some(&b'.') {
            self.at += 1;
            if digits(self) == 0 {
                return None;
            }
        }
        if let Some(b'e' | b'E') = self.b.get(self.at) {
            self.at += 1;
            if let Some(b'+' | b'-') = self.b.get(self.at) {
                self.at += 1;
            }
            if digits(self) == 0 {
                return None;
            }
        }
        if self.strict {
            if self.at != whole {
                return None;
            }
            return std::str::from_utf8(self.b.get(start..whole)?)
                .ok()?
                .parse()
                .ok()
                .map(Value::Int);
        }
        Some(Value::Null)
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = self.b.get(self.at..self.at + 4)?;
        self.at += 4;
        u32::from_str_radix(std::str::from_utf8(h).ok()?, 16)
            .ok()
            .filter(|_| h.iter().all(u8::is_ascii_hexdigit))
    }

    fn string(&mut self) -> Option<Str> {
        if self.b.get(self.at) != Some(&b'"') {
            return None;
        }
        self.at += 1;
        let mut out = String::new();
        let mut lone = false;
        loop {
            let c = *self.b.get(self.at)?;
            match c {
                b'"' => {
                    self.at += 1;
                    return Some(Str { text: out, lone });
                }
                // a raw control character is not JSON
                0x00..=0x1f => return None,
                b'\\' => {
                    self.at += 1;
                    let e = *self.b.get(self.at)?;
                    self.at += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let u = self.hex4()?;
                            let c = if (0xd800..0xdc00).contains(&u)
                                && self.b.get(self.at..).is_some_and(|r| r.starts_with(b"\\u"))
                            {
                                let back = self.at;
                                self.at += 2;
                                match self.hex4()? {
                                    l @ 0xdc00..0xe000 => char::from_u32(
                                        0x10000 + ((u - 0xd800) << 10) + (l - 0xdc00),
                                    ),
                                    _ => {
                                        self.at = back;
                                        None
                                    }
                                }
                            } else {
                                char::from_u32(u)
                            };
                            match c {
                                Some(c) => out.push(c),
                                None => {
                                    lone = true;
                                    out.push('\u{fffd}');
                                }
                            }
                        }
                        _ => return None,
                    }
                }
                _ => {
                    // a run up to the next quote, backslash or control, copied at once (the line is a str: slicing it costs nothing);
                    // a lenient parse keeps none of it
                    let rest = self.b.get(self.at..)?;
                    let run = rest
                        .iter()
                        .position(|b| matches!(b, b'"' | b'\\' | 0x00..=0x1f))
                        .unwrap_or(rest.len());
                    if self.strict {
                        out.push_str(self.s.get(self.at..self.at + run)?);
                    }
                    self.at += run;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_json_of_an_order_is_strict_and_a_materials_is_not() {
        let p = |t: &str| Json::parse(t).ok();
        assert_eq!(
            p(r#"{"a":1}"#),
            Some(Value::Object(vec![("a".to_owned(), Value::Int(1))]))
        );
        for bad in [
            r#"{"a":1,"a":2}"#,
            r#"{"a":1.5}"#,
            r#"{"a":-1}"#,
            r#"{"a":1e3}"#,
            r#"{"a":01}"#,
            "{\"a\":\"x\u{1}y\"}",
            r#"{"a":1}x"#,
            r#"{"a":"\x"}"#,
            r#"{"a":18446744073709551616}"#,
        ] {
            assert_eq!(p(bad), None, "{bad}");
        }
        let Some(Value::Object(f)) = p(r#"{"a":"x\ud800y","b":"\ud83d\ude00"}"#) else {
            panic!("parses")
        };
        let [(_, a), (_, b)] = f.as_slice() else {
            panic!("two fields")
        };
        assert_eq!(
            *a,
            Value::Str(Str {
                text: "x\u{fffd}y".to_owned(),
                lone: true
            })
        );
        assert_eq!(
            *b,
            Value::Str(Str {
                text: "😀".to_owned(),
                lone: false
            })
        );
        assert!(Json::lenient(r#"{"a":-1.5e3,"a":[true,null]}"#));
        assert!(Json::lenient(&format!(
            "{}{}",
            "[".repeat(64),
            "]".repeat(64)
        )));
        assert!(!Json::lenient(&format!(
            "{}{}",
            "[".repeat(65),
            "]".repeat(65)
        )));
        assert!(!Json::lenient("{\"a\":1,}"));
        // as deep as a line can be: refused, not a stack overflow (this test's thread has 2 MiB)
        let deep = "[".repeat(MAX_LINE);
        assert_eq!(Json::parse(&deep), Err(false));
        assert!(!Json::lenient(&deep));
        let deep_objects = format!(
            "{}1{}",
            r#"{"a":"#.repeat(MAX_LINE / 5),
            "}".repeat(MAX_LINE / 5)
        );
        assert_eq!(Json::parse(&deep_objects), Err(false));
        let nest = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(Json::parse(&nest(MAX_DEPTH)).is_ok());
        assert_eq!(Json::parse(&nest(MAX_DEPTH + 1)), Err(false));
        // many keys: none twice is fine; one twice is found, also when one is an escape of the other
        let many: Vec<String> = (0..8000).map(|i| format!(r#""k{i}":1"#)).collect();
        // no clock here: a time limit loose enough for a busy machine held for the quadratic check too (8281 keys, 236 ms)
        assert!(Json::parse(&format!("{{{}}}", many.join(","))).is_ok());
        assert_eq!(
            Json::parse(&format!("{{{},\"k7\":2}}", many.join(","))),
            Err(false)
        );
        assert_eq!(Json::parse(r#"{"a":1,"\u0061":2}"#), Err(false));
        // strings: runs between escapes come whole
        let Ok(Value::Object(f)) = Json::parse(r#"{"t":"ab\ncd\u00e9fg\"h"}"#) else {
            panic!("parses")
        };
        assert_eq!(
            f.first().map(|(_, v)| v.clone()),
            Some(Value::Str(Str {
                text: "ab\ncd\u{e9}fg\"h".to_owned(),
                lone: false
            }))
        );
        assert_eq!(
            Json::parse(r#"{"a":1} x"#),
            Err(true),
            "after the value: the line's fault"
        );
        assert_eq!(Json::parse(r#"{"a":1}x"#), Err(true));
        assert_eq!(Json::parse(r#"{"a":1"#), Err(false));
    }

    #[test]
    fn the_envelopes_are_read_strictly() {
        let id = "aaaaaaaaaaaaaaaaaaaaaaaaaa";
        assert_eq!(
            read_offers(
                format!(
                    r#" {{"v":1,"orders":[{{"id":"{id}","length":300}}]}}
"#
                )
                .as_bytes()
            ),
            Some(vec![Offer {
                id: id.to_owned(),
                length: 300
            }])
        );
        assert_eq!(read_offers(br#"{"v":1,"orders":[]}"#), Some(Vec::new()));
        let many = format!(
            r#"{{"v":1,"orders":[{}]}}"#,
            vec![format!(r#"{{"id":"{id}","length":1}}"#); MAX_OFFERS + 1].join(",")
        );
        for bad in [
            r#"{"v":2,"orders":[]}"#.to_owned(),
            r#"{"v":1,"orders":[],"more":1}"#.to_owned(),
            r#"{"v":1,"orders":[{"id":"AAAA","length":1}]}"#.to_owned(),
            format!(r#"{{"v":1,"orders":[{{"id":"{id}","length":1,"x":1}}]}}"#),
            format!(r#"{{"v":1,"orders":[{{"id":"{id}","length":-1}}]}}"#),
            r#"{"v":1}"#.to_owned(),
            many,
        ] {
            assert_eq!(read_offers(bad.as_bytes()), None, "{bad}");
        }
        assert_eq!(
            read_claim(br#"{"v":1,"order":"{\"v\":1}\n","sig":null}"#),
            Some((b"{\"v\":1}\n".to_vec(), None))
        );
        assert_eq!(
            read_claim(br#"{"v":1,"order":"x\n","sig":"s"}"#),
            Some((b"x\n".to_vec(), Some("s".to_owned())))
        );
        for bad in [
            &br#"{"v":1,"order":"x\n"}"#[..],
            br#"{"v":1,"order":"x\ud800\n","sig":null}"#,
            br#"{"v":1,"order":1,"sig":null}"#,
            br#"{"v":1,"order":"x","sig":null,"y":0}"#,
        ] {
            assert_eq!(read_claim(bad), None);
        }
        assert_eq!(expires_at(b"{\"v\":1,\"expires_at\":5}\n"), Some(5));
        assert_eq!(
            expires_at(b"{\"v\":1,\"expires_at\":5}"),
            None,
            "a line ends with its LF"
        );
    }

    #[test]
    fn the_text_rule() {
        for ok in ["a\nb\tc", "thanks \u{2764}\u{fe0f}", "zażółć", "日本"] {
            assert!(text_rule(ok, false), "{ok:?}");
        }
        for bad in [
            "a\rb",
            "a\u{1b}b",
            "a\u{7f}b",
            "a\u{9b}b",
            "a\u{2028}b",
            "a\u{202e}b",
            "a\u{200d}b",
            "a\u{ad}b",
            "a\u{e0041}b",
            "a\u{fe00}b",
            "a\u{feff}b",
            "a\u{e0100}b",
            "a\u{e0000}b",
            "a\u{e0002}b",
        ] {
            assert!(!text_rule(bad, false), "{bad:?}");
        }
        assert!(
            !text_rule("a\nb", true) && !text_rule("a\tb", true),
            "a title is one line"
        );
    }

    #[test]
    fn the_materials_line() {
        assert_eq!(materials_line("/s", std::iter::empty()), 0);
        // "\n\n/s/1.txt"
        assert_eq!(
            materials_line("/s", ["txt"].into_iter()),
            "\n\n/s/1.txt".len()
        );
        assert_eq!(
            materials_line("/s", ["txt", "md"].into_iter()),
            "\n\n/s/1.txt\n/s/2.md".len()
        );
        assert_eq!(digits(9) + digits(10) + digits(100), 6);
        // the longest: 8 json files under the longest inbox folder
        let folder = format!("{}/{}", "f".repeat(MAX_FOLDER), "i".repeat(26));
        assert_eq!(
            materials_line(&folder, ["json"; MAX_MATERIALS].into_iter()),
            MAX_MATERIALS_LINE
        );
    }

    #[test]
    fn every_reason_has_its_word() {
        use Reason::*;
        let all = [
            Version,
            UnknownField,
            BadLine,
            BadJson,
            BadId,
            NotThisHost,
            BadAct,
            BadAgent,
            UnknownSession,
            SharedSession,
            UnknownProject,
            ProjectsOff,
            BadText,
            TextTooLong,
            BadOrigin,
            BadNotify,
            BadMaterial,
            MaterialMismatch,
            MaterialType,
            MaterialFetch,
            BadTime,
            Expired,
            NonceConflict,
            NotSigned,
        ];
        assert_eq!(all, Reason::ALL);
        assert!(all.iter().all(|r| Reason::from_word(r.word()) == Some(*r)));
        assert_eq!(Reason::from_word("busy"), None);
        let words: Vec<&str> = all.iter().map(|r| r.word()).collect();
        assert!(
            words
                .iter()
                .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
        );
        let mut sorted = words.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len());
    }
}
