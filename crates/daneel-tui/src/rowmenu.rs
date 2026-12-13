//! Board 29, the panel's row menu: drawn by the panel (display-menu does nothing over a popup), its items always there in the same place.
//! One that cannot be done is dim, with why; its key on the list says why for 1.5 s. Every item's key works on the list too.

use crate::model::{Panel, Then, with_name};
use crate::rename::{Done, Rename};
use daneel_client::menu::{HostState, state_of};
use daneel_client::panel::{HostPanes, PaneRow};
use daneel_core::keymap::Do;
use daneel_core::state::AgentState;
use daneel_term::Key;
use std::borrow::Cow;
use std::time::{Duration, Instant};

/// In the board's order; `None` is a line between groups.
pub(crate) const ITEMS: [Option<Do>; 17] = [
    Some(Do::Open),
    Some(Do::View),
    Some(Do::Peek),
    None,
    Some(Do::Move),
    Some(Do::Fork),
    Some(Do::Continue),
    Some(Do::Rename),
    Some(Do::Seen),
    Some(Do::Snooze),
    None,
    Some(Do::Export),
    Some(Do::CopyId),
    None,
    Some(Do::Host),
    Some(Do::Wake),
    Some(Do::CloseView),
];

/// How long the footer says why a key did nothing (board 29).
pub(crate) const BRIEF: Duration = Duration::from_millis(1500);

/// The menu of one pane: it closes when that pane is no longer the selected one (gone, or the list moved under it).
pub(crate) struct Open {
    pub(crate) host: String,
    pub(crate) pane: i64,
    /// The chosen item, in `ITEMS`.
    pub(crate) at: usize,
}

/// What an item does, when it can.
enum Can {
    Then(Then),
    /// The pane's tab gets a new name, typed in the footer.
    Rename {
        pane: i64,
        label: String,
        name: String,
    },
}

const NOT_BUILT: &str = "not built yet";

pub(crate) fn label(d: Do, h: &HostPanes, p: &PaneRow, snooze_minutes: i64) -> Cow<'static, str> {
    Cow::Borrowed(match d {
        Do::Open => "Open here",
        Do::View => "View only",
        Do::Peek => "Peek",
        Do::Move => "Move to ▸",
        Do::Fork => "Fork here…",
        Do::Continue => "Continue here",
        Do::Rename => "Rename…",
        Do::Seen => "Mark seen",
        Do::Snooze if p.snoozed > 0 => "Unsnooze",
        Do::Snooze => return Cow::Owned(format!("Snooze {snooze_minutes} m")),
        Do::Export => "Export as ▸",
        Do::CopyId => "Copy target id",
        Do::Host => return Cow::Owned(format!("Host {} ▸", h.name)),
        Do::Wake => return Cow::Owned(format!("Wake {}", h.name)),
        Do::CloseView => "Close view",
        _ => "",
    })
}

impl Panel {
    fn here(&self, h: &HostPanes) -> bool {
        self.own.name.as_deref() == Some(h.name.as_str())
    }

    /// What doing `d` on this pane does, or why it cannot.
    fn can(&self, d: Do, h: &HostPanes, p: &PaneRow) -> Result<Can, Cow<'static, str>> {
        let here = self.here(h);
        let local = self.local();
        let server = h
            .server
            .ok_or(Cow::Borrowed("no tmux server answers there"));
        // this machine's, where it does not answer now; another's: so far only here
        let only_here = || {
            Cow::Borrowed(if here {
                "this machine does not answer"
            } else {
                "so far only on this machine"
            })
        };
        let then = |t| Ok(Can::Then(t));
        match d {
            Do::Open => match (local, state_of(h, self.own.name.as_deref())) {
                (Some((server, pane)), _) => then(Then::Open { server, pane }),
                (None, HostState::Here) => Err(Cow::Borrowed("this machine does not answer")),
                (None, HostState::Online) => then(Then::Join {
                    host: h.name.clone(),
                    server: server?,
                    pane: p.pane_id,
                }),
                (None, HostState::Off) => Err(Cow::Owned(format!("{} is off", h.name))),
                (None, HostState::Reconnecting) => {
                    Err(Cow::Owned(format!("{} is reconnecting", h.name)))
                }
                (None, HostState::Auth) => {
                    Err(Cow::Owned(format!("{}: a person must fix it", h.name)))
                }
            },
            Do::Rename => match local {
                Some((_, pane)) => Ok(Can::Rename {
                    pane,
                    label: format!("{} {}", p.window, p.window_name),
                    name: p.window_name.clone(),
                }),
                None => Err(only_here()),
            },
            Do::Seen if p.state != Some(AgentState::Done) => Err(Cow::Borrowed("it is not done")),
            Do::Seen => match local {
                Some((server, pane)) => then(Then::Seen { server, pane }),
                None => Err(only_here()),
            },
            Do::Snooze => {
                let on = match (p.snoozed > 0, p.state) {
                    (true, _) => false,
                    (false, Some(AgentState::Blocked(_))) => true,
                    _ => return Err(Cow::Borrowed("it does not ask")),
                };
                then(Then::Snooze {
                    host: h.name.clone(),
                    server: server?,
                    pane: p.pane_id,
                    on,
                })
            }
            Do::CopyId => {
                let s = server?;
                then(Then::Copy(format!(
                    "{}/{}-{}/{}",
                    h.name, s.pid, s.start_time, p.pane_id
                )))
            }
            Do::CloseView if here => Err(Cow::Borrowed("it is no view: it runs here")),
            Do::CloseView => then(Then::CloseView {
                host: h.name.clone(),
                server: server?,
                pane: p.pane_id,
            }),
            // no wake address in the configuration yet (hosts.<n>.wake)
            Do::Wake if here => Err(Cow::Borrowed("it is the machine you are on")),
            Do::Wake if state_of(h, None) == HostState::Online => {
                Err(Cow::Owned(format!("{} is online", h.name)))
            }
            Do::Wake => Err(Cow::Borrowed("no wake address")),
            _ => Err(Cow::Borrowed(NOT_BUILT)),
        }
    }

    /// Why each item of the selected pane's menu cannot be done (`None`: it can), for the drawing.
    pub(crate) fn why_not(&self, d: Do) -> Option<Cow<'static, str>> {
        let (h, p) = self.selected()?;
        self.can(d, h, p).err()
    }

    /// `d` on the selected pane, from the list or from its menu.
    pub(crate) fn act(&mut self, d: Do) -> Then {
        // Not one that is out of sight: the first key brings it back.
        if self.beyond {
            if d == Do::Open {
                self.beyond = false;
            }
            return Then::Stay;
        }
        let Some((h, p)) = self.selected() else {
            return Then::Stay;
        };
        match self.can(d, h, p) {
            Ok(Can::Then(t)) => t,
            Ok(Can::Rename { pane, label, name }) => {
                self.renaming = Some((pane, Rename::new(&label, &name)));
                Then::Stay
            }
            Err(why) => {
                let said = format!("{}: {why}", label(d, h, p, self.snooze_minutes));
                self.brief(said);
                Then::Stay
            }
        }
    }

    /// Said in the footer for `BRIEF`.
    pub(crate) fn brief(&mut self, what: String) {
        self.message = Some(Cow::Owned(what));
        self.until = Some(Instant::now() + BRIEF);
    }

    pub(crate) fn open_menu(&mut self) {
        let Some((h, p)) = self.selected() else {
            return;
        };
        if self.beyond {
            return;
        }
        let (host, pane) = (h.name.clone(), p.pane_id);
        let mut m = Open { host, pane, at: 0 };
        m.at = (0..ITEMS.len()).find(|&i| self.choosable(i)).unwrap_or(0);
        self.menu = Some(m);
    }

    fn choosable(&self, i: usize) -> bool {
        ITEMS[i].is_some_and(|d| self.why_not(d).is_none())
    }

    /// The menu stays only on the pane it was opened on.
    pub(crate) fn menu_still_holds(&mut self) {
        let holds = match (&self.menu, self.selected()) {
            (Some(m), Some((h, p))) => h.name == m.host && p.pane_id == m.pane,
            (None, _) => true,
            (Some(_), None) => false,
        };
        if !holds {
            self.menu = None;
            self.brief("that pane is gone".to_owned());
        }
    }

    /// A key while the menu is open: ↑↓ choose, ⏎ does it, an item's key does that one, esc goes back to the list.
    pub(crate) fn menu_key(&mut self, k: Key) -> Then {
        let Some(at) = self.menu.as_ref().map(|m| m.at) else {
            return Then::Stay;
        };
        let d = with_name(k, |n| self.keys.find(n));
        let step = |me: &Self, by: isize| {
            let n = ITEMS.len() as isize;
            let mut i = at as isize;
            for _ in 0..n {
                i = (i + by).rem_euclid(n);
                if me.choosable(i as usize) {
                    return i as usize;
                }
            }
            at
        };
        let chosen = match (k, d) {
            (Key::Enter, _) => ITEMS[at],
            (Key::Esc, _) | (_, Some(Do::Close | Do::Menu)) => {
                self.menu = None;
                return Then::Stay;
            }
            (Key::Up, _) | (_, Some(Do::Up)) => {
                let to = step(self, -1);
                if let Some(m) = &mut self.menu {
                    m.at = to;
                }
                return Then::Stay;
            }
            (Key::Down, _) | (_, Some(Do::Down)) => {
                let to = step(self, 1);
                if let Some(m) = &mut self.menu {
                    m.at = to;
                }
                return Then::Stay;
            }
            (_, Some(d)) if ITEMS.contains(&Some(d)) => Some(d),
            _ => None,
        };
        let Some(d) = chosen else {
            return Then::Stay;
        };
        // a dim one says why and the menu stays
        if self.why_not(d).is_none() {
            self.menu = None;
        }
        self.act(d)
    }

    /// A key while the tab's new name is typed.
    pub(crate) fn rename_key(&mut self, k: Key) -> Then {
        let Some((pane, edit)) = &mut self.renaming else {
            return Then::Stay;
        };
        let pane = *pane;
        match edit.key(k) {
            None => Then::Stay,
            Some(Done::Cancel) => {
                self.renaming = None;
                Then::Stay
            }
            Some(Done::Save(name)) => {
                self.renaming = None;
                Then::Rename { pane, name }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Own;
    use daneel_client::panel::from_wire;
    use daneel_core::keymap::Keymap;

    /// host-a is this machine: an ask (pane 1) and a done one (pane 2); host-b answers, one that asks (pane 5); host-c is off since long
    /// ago, one that is done (pane 7).
    const ANSWER: &str = r#"{"hosts":[
        {"host":"host-a","current":true,"age_ms":1,"server":{"pid":1,"start_time":2},"panes":[
            {"session":"s","window":1,"pane_id":1,"window_name":"api","command":"claude","state":"blocked","path":"/","title":"t","activity":5},
            {"session":"s","window":2,"pane_id":2,"window_name":"web","command":"claude","state":"done","path":"/","title":"t","activity":5}]},
        {"host":"host-b","current":true,"age_ms":1,"server":{"pid":3,"start_time":4},"panes":[
            {"session":"s","window":4,"pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/","title":"t","activity":5}]},
        {"host":"host-c","ok":false,"error":{"code":"host_timeout","message":"no"},"current":true,"age_ms":90000000,"server":{"pid":6,"start_time":7},"panes":[
            {"session":"s","window":1,"pane_id":7,"window_name":"notes","command":"claude","state":"done","path":"/","title":"t","activity":5}]}]}"#;

    fn panel() -> Panel {
        let mut p = Panel::new(
            Keymap::preset("default").expect("there is one"),
            Own {
                name: Some("host-a".to_owned()),
                home: None,
            },
        );
        p.news(
            from_wire(&daneel_json::parse(ANSWER).expect("JSON")).expect("an answer"),
            0,
        );
        p
    }

    /// The panel with that host's pane selected.
    fn on(host: &str, pane: i64) -> Panel {
        let mut p = panel();
        for _ in 0..p.lines.len() {
            if p.selected()
                .is_some_and(|(h, r)| h.name == host && r.pane_id == pane)
            {
                return p;
            }
            p.key(Key::Down);
        }
        panic!("no {host} pane {pane}");
    }

    fn why(p: &Panel, d: Do) -> Option<String> {
        p.why_not(d).map(|w| w.into_owned())
    }

    fn text(p: &mut Panel, w: usize, h: usize) -> String {
        let f = p.render(w, h);
        (0..f.height())
            .map(|y| f.row(y).iter().map(|c| c.ch).collect::<String>() + "\n")
            .collect()
    }

    /// Board 29: every item, whatever the row, in the same place; what cannot be done says why.
    #[test]
    fn the_menu_never_hides_an_item() {
        let not_built = Some(NOT_BUILT.to_owned());
        let p = on("host-a", 1);
        assert_eq!(why(&p, Do::Open), None);
        assert_eq!(why(&p, Do::Rename), None);
        assert_eq!(why(&p, Do::Snooze), None);
        assert_eq!(why(&p, Do::CopyId), None);
        assert_eq!(why(&p, Do::Seen).as_deref(), Some("it is not done"));
        assert_eq!(
            why(&p, Do::CloseView).as_deref(),
            Some("it is no view: it runs here")
        );
        assert_eq!(
            why(&p, Do::Wake).as_deref(),
            Some("it is the machine you are on")
        );
        for d in [
            Do::View,
            Do::Peek,
            Do::Move,
            Do::Fork,
            Do::Continue,
            Do::Export,
            Do::Host,
        ] {
            assert_eq!(why(&p, d), not_built, "{d:?}");
        }
        let b = on("host-b", 5);
        assert_eq!(why(&b, Do::Open), None, "another machine's: a view of it");
        assert_eq!(why(&b, Do::Seen).as_deref(), Some("it is not done"));
        assert_eq!(
            why(&b, Do::Rename).as_deref(),
            Some("so far only on this machine")
        );
        assert_eq!(why(&b, Do::CloseView), None);
        assert_eq!(why(&b, Do::Wake).as_deref(), Some("host-b is online"));
        let c = on("host-c", 7);
        assert_eq!(why(&c, Do::Open).as_deref(), Some("host-c is off"));
        assert_eq!(why(&c, Do::Snooze).as_deref(), Some("it does not ask"));
        assert_eq!(
            why(&c, Do::Seen).as_deref(),
            Some("so far only on this machine")
        );
        assert_eq!(why(&c, Do::Wake).as_deref(), Some("no wake address"));
        // all 15 drawn, the dim ones with their why, in the board's order
        let mut c = c;
        c.key(Key::Char('.'));
        let t = text(&mut c, 100, 40);
        let order = [
            "Open here",
            "View only",
            "Peek",
            "Move to ▸",
            "Fork here…",
            "Continue here",
            "Rename…",
            "Mark seen",
            "Snooze 15 m",
            "Export as ▸",
            "Copy target id",
            "Host host-c ▸",
            "Wake host-c",
            "Close view",
        ];
        let mut from = 0;
        for l in order {
            let at = t[from..]
                .find(l)
                .unwrap_or_else(|| panic!("{l} after {from}:\n{t}"))
                + from;
            from = at;
        }
        assert!(
            t.contains("host-c is off") && t.contains("no wake address"),
            "{t}"
        );
        assert!(t.contains("host-c 1 notes · off"), "{t}");
    }

    /// Every item's key on the list too; a dim one says why, for a while.
    #[test]
    fn the_keys_work_on_the_list() {
        let mut p = on("host-a", 1);
        assert_eq!(p.key(Key::Char('Y')), Then::Copy("host-a/1-2/1".to_owned()));
        assert_eq!(p.key(Key::Char('x')), Then::Stay);
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        assert!(
            p.until
                .is_some_and(|u| u > Instant::now() + BRIEF - Duration::from_millis(500))
        );
        // gone after its time
        p.until = Some(Instant::now());
        text(&mut p, 80, 24);
        assert_eq!(p.message, None);
        let mut b = on("host-b", 5);
        let host_b = b.selected().and_then(|(h, _)| h.server).expect("a server");
        assert_eq!(
            b.key(Key::Char('X')),
            Then::CloseView {
                host: "host-b".to_owned(),
                server: host_b,
                pane: 5
            }
        );
        assert_eq!(
            b.key(Key::Enter),
            Then::Join {
                host: "host-b".to_owned(),
                server: host_b,
                pane: 5
            }
        );
        let mut c = on("host-c", 7);
        assert_eq!(c.key(Key::Enter), Then::Stay, "off: nothing to open");
        assert_eq!(c.message.as_deref(), Some("Open here: host-c is off"));
    }

    /// ↑↓ choose among what can be done, ⏎ does it, an item's key does that one, a dim one's says why and the menu stays, esc goes back.
    #[test]
    fn the_menu_by_keys() {
        let mut p = on("host-a", 1);
        p.key(Key::Char('.'));
        assert_eq!(p.menu.as_ref().map(|m| m.at), Some(0), "Open here first");
        p.key(Key::Down);
        // View, Peek, Move, Fork, Continue are not built: Rename is next
        assert_eq!(p.menu.as_ref().map(|m| ITEMS[m.at]), Some(Some(Do::Rename)));
        p.key(Key::Up);
        p.key(Key::Up);
        assert_eq!(
            p.menu.as_ref().map(|m| ITEMS[m.at]),
            Some(Some(Do::CopyId)),
            "round to the last that can be done"
        );
        p.key(Key::Char('x'));
        assert!(p.menu.is_some(), "a dim key keeps the menu");
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        assert_eq!(p.key(Key::Esc), Then::Stay);
        assert!(p.menu.is_none(), "esc: back to the list, the panel stays");
        p.key(Key::Char('.'));
        let open = p.key(Key::Enter);
        assert_eq!(open, Then::Open { server: 1, pane: 1 });
        assert!(p.menu.is_none());
        p.key(Key::Char('.'));
        assert_eq!(
            p.key(Key::Char('z')),
            Then::Snooze {
                host: "host-a".to_owned(),
                server: p.selected().and_then(|(h, _)| h.server).expect("one"),
                pane: 1,
                on: true
            }
        );
        // the vim keys move in it too
        let mut v = on("host-a", 1);
        v.keys = Keymap::preset("vim").expect("there is one");
        v.key(Key::Char('.'));
        v.key(Key::Char('j'));
        assert_eq!(v.menu.as_ref().map(|m| ITEMS[m.at]), Some(Some(Do::Rename)));
    }

    /// The menu is of one pane: when the list no longer has it selected, the menu goes.
    #[test]
    fn the_menu_goes_with_its_pane() {
        let mut p = on("host-b", 5);
        p.key(Key::Char('.'));
        assert!(p.menu.is_some());
        let without = ANSWER.replace(r#"{"session":"s","window":4,"pane_id":5,"window_name":"mobile","command":"claude","state":"blocked","path":"/","title":"t","activity":5}"#, "");
        p.news(
            from_wire(&daneel_json::parse(&without).expect("JSON")).expect("an answer"),
            0,
        );
        assert!(p.menu.is_none());
        assert_eq!(p.message.as_deref(), Some("that pane is gone"));
    }

    /// r: the tab's name in the footer; ⏎ renames, esc does not.
    #[test]
    fn rename_in_the_footer() {
        let mut p = on("host-a", 2);
        p.key(Key::Char('r'));
        assert!(
            text(&mut p, 80, 24)
                .lines()
                .last()
                .is_some_and(|l| l.contains("rename") && l.contains("2 web"))
        );
        for c in "docs".chars() {
            assert_eq!(
                p.key(Key::Char(c)),
                Then::Stay,
                "typed, not a key of the list"
            );
        }
        assert_eq!(
            p.key(Key::Enter),
            Then::Rename {
                pane: 2,
                name: "docs".to_owned()
            }
        );
        p.key(Key::Char('r'));
        assert_eq!(p.key(Key::Esc), Then::Stay);
        assert!(p.renaming.is_none());
    }

    /// Board 29: a right click on a row opens its menu; a left click on an item does it, on a dim one says why; outside, the menu goes;
    /// the wheel moves along the list.
    #[test]
    fn by_mouse() {
        use daneel_term::Mouse;
        let click = |button, x: usize, y: usize| Mouse {
            button,
            x: u16::try_from(x).expect("small"),
            y: u16::try_from(y).expect("small"),
            press: true,
        };
        let mut p = panel();
        let t = text(&mut p, 100, 40);
        let row_of = |t: &str, s: &str| {
            t.lines()
                .position(|l| l.contains(s))
                .unwrap_or_else(|| panic!("{s}:\n{t}"))
        };
        let mobile = row_of(&t, "mobile");
        assert_eq!(p.mouse(click(2, 10, mobile)), Then::Stay);
        assert!(
            p.selected()
                .is_some_and(|(h, r)| h.name == "host-b" && r.pane_id == 5)
        );
        let t = text(&mut p, 100, 40);
        assert!(t.contains("host-b 4 mobile · asks"), "{t}");
        // a left click on a dim item says why, the menu stays; on Copy target id, it copies
        let seen = row_of(&t, "Mark seen");
        assert_eq!(p.mouse(click(0, 10, seen)), Then::Stay);
        assert!(p.menu.is_some());
        assert_eq!(p.message.as_deref(), Some("Mark seen: it is not done"));
        let t = text(&mut p, 100, 40);
        let copy = row_of(&t, "Copy target id");
        assert_eq!(
            p.mouse(click(0, 10, copy)),
            Then::Copy("host-b/3-4/5".to_owned())
        );
        assert!(p.menu.is_none());
        // outside the box the menu goes, and a left click selects the row under it
        p.key(Key::Char('.'));
        let t = text(&mut p, 100, 40);
        let api = row_of(&t, "api");
        p.mouse(click(0, 99, api));
        assert!(p.menu.is_none());
        let t = text(&mut p, 100, 40);
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id == 1), "{t}");
        // the wheel: down, up
        p.mouse(click(65, 0, 0));
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id != 1));
        p.mouse(click(64, 0, 0));
        assert!(p.selected().is_some_and(|(_, r)| r.pane_id == 1));
        // a release, or a click on no row, does nothing
        let before = p.at;
        p.mouse(Mouse {
            press: false,
            ..click(2, 10, mobile)
        });
        p.mouse(click(2, 10, 0));
        assert_eq!((p.at, p.menu.is_none()), (before, true));
    }

    /// Too low for all of it: the lines between groups go first, then it shows the items around the chosen one; never past the panel.
    #[test]
    fn a_low_panel_still_has_the_chosen_item() {
        for h in [3, 6, 12, 17, 19, 24] {
            let mut p = on("host-a", 1);
            p.key(Key::Char('.'));
            // Rename, then Snooze (Mark seen is dim)
            for _ in 0..2 {
                p.key(Key::Down);
            }
            let t = text(&mut p, 50, h);
            assert_eq!(t.lines().count(), h);
            if h >= 4 {
                assert!(t.contains("Snooze"), "{h}:\n{t}");
            }
            assert_eq!(t.contains('├'), h >= 20, "{h}:\n{t}");
        }
    }
}
