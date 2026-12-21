//! Where a pane is, as a list or a notification names it: the label rule shared by the panel's missed list and the desktop notification.

/// How much a place needs to say to be told from the others listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Apart {
    /// Unique: `host 1 zsh`.
    #[default]
    Alone,
    /// Another reads the same: the session too (`host main:1 zsh`).
    Session,
    /// That still reads the same, or the session is not known: the pane too (`host main:1 zsh %4`).
    Pane,
}

#[derive(Clone, Copy)]
pub struct Spot<'a> {
    pub label: &'a str,
    pub window: i64,
    pub name: &'a str,
    pub session: &'a str,
    pub pane: i64,
}

impl Spot<'_> {
    /// `all` holds this spot as well.
    pub fn apart<'b>(&self, all: impl Iterator<Item = Spot<'b>>) -> Apart {
        let (mut same, mut same_session) = (0, 0);
        for o in all {
            if o.label == self.label && o.window == self.window && o.name == self.name {
                same += 1;
                if o.session == self.session {
                    same_session += 1;
                }
            }
        }
        if same <= 1 {
            Apart::Alone
        } else if same_session <= 1 && !self.session.is_empty() {
            Apart::Session
        } else {
            Apart::Pane
        }
    }

    /// `host 1 zsh`, `host main:1 zsh` or `host main:1 zsh %4` (no session known: `host 1 zsh %4`).
    pub fn place<'b>(&self, all: impl Iterator<Item = Spot<'b>>) -> String {
        let (label, window, name, pane) = (self.label, self.window, self.name, self.pane);
        match self.apart(all) {
            Apart::Alone => format!("{label} {window} {name}"),
            Apart::Session => format!("{label} {}:{window} {name}", self.session),
            Apart::Pane if self.session.is_empty() => format!("{label} {window} {name} %{pane}"),
            Apart::Pane => format!("{label} {}:{window} {name} %{pane}", self.session),
        }
    }
}
