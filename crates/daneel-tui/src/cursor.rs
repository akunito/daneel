//! A place in a list that changes while somebody looks at it: on an item, not at an index (audit of 2026-12-21, R6: six times an index alone slid
//! to another item, and ⏎ opened, x marked or Tab took what nobody had chosen). The index is private: it is set by a choice, which names its item,
//! or by `follow`, which looks for that item in the new list.

#[derive(Clone, Debug)]
pub(crate) struct Cursor<I> {
    at: usize,
    on: Option<I>,
    /// The item left the list, and the one at `at` now was chosen by nobody.
    slid: bool,
}

impl<I> Default for Cursor<I> {
    fn default() -> Self {
        Cursor {
            at: 0,
            on: None,
            slid: false,
        }
    }
}

impl<I> Cursor<I> {
    pub(crate) fn at(&self) -> usize {
        self.at
    }

    pub(crate) fn on(&self) -> Option<&I> {
        self.on.as_ref()
    }

    pub(crate) fn slid(&self) -> bool {
        self.slid
    }

    /// A key or a click went there. Where it already was, an item that slid there is still nobody's choice (↓ at the end of a list): a click says
    /// `meant` as well. Nothing there (an empty list): it still waits for its own, else what comes next is opened by the next key (audit of R6).
    pub(crate) fn choose(&mut self, at: usize, on: Option<I>) {
        if on.is_none() {
            return;
        }
        if self.at != at {
            self.slid = false;
        }
        (self.at, self.on) = (at, on);
    }

    /// What it is on now was asked for: clicked, typed for, or left behind by one's own act.
    pub(crate) fn meant(&mut self) {
        self.slid = false;
    }

    /// The next `follow` looks from the start of the list, if the item is not in it.
    pub(crate) fn restart(&mut self) {
        self.at = 0;
    }

    /// The list is another one. `find`: where the item is now; `near`: where to go when it is not there, from where it was, None: nowhere; `id`:
    /// what is there. With nowhere to go it stays on its item, for when that comes back (a filter that nothing matches).
    pub(crate) fn follow(
        &mut self,
        find: impl FnOnce(&I) -> Option<usize>,
        near: impl FnOnce(usize) -> Option<usize>,
        id: impl FnOnce(usize) -> Option<I>,
    ) {
        if let Some(i) = self.on.as_ref().and_then(find) {
            self.at = i;
            // it may be known by something else now (a tab whose agent is new)
            self.on = id(i).or(self.on.take());
        } else if let Some(i) = near(self.at) {
            self.slid |= self.on.is_some();
            (self.at, self.on) = (i, id(i));
        } else {
            self.at = 0;
        }
    }

    /// Asked before a key acts on the item: true once when it slid there, and then the key only says so. The next one is meant.
    pub(crate) fn takes_slid(&mut self) -> bool {
        std::mem::take(&mut self.slid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn follow(c: &mut Cursor<char>, list: &str) {
        let l: Vec<char> = list.chars().collect();
        c.follow(
            |on| l.iter().position(|x| x == on),
            |at| (!l.is_empty()).then(|| at.min(l.len() - 1)),
            |i| l.get(i).copied(),
        );
    }

    #[test]
    fn it_follows_its_item() {
        let mut c = Cursor::default();
        follow(&mut c, "abc");
        assert_eq!(
            (c.at(), c.on(), c.slid()),
            (0, Some(&'a'), false),
            "the first, meant"
        );
        c.choose(1, Some('b'));
        follow(&mut c, "xyab");
        assert_eq!((c.at(), c.on(), c.slid()), (3, Some(&'b'), false));
        // gone: near it, once said
        follow(&mut c, "xya");
        assert_eq!((c.at(), c.on(), c.slid()), (2, Some(&'a'), true));
        follow(&mut c, "axy");
        assert_eq!((c.at(), c.slid()), (0, true), "still nobody's choice");
        c.choose(0, Some('a'));
        assert!(c.slid(), "a key that did not move it");
        assert!(c.takes_slid() && !c.takes_slid());
        // nothing to be on: it waits for its own
        follow(&mut c, "");
        assert_eq!((c.at(), c.on(), c.slid()), (0, Some(&'a'), false));
        follow(&mut c, "xa");
        assert_eq!((c.at(), c.slid()), (1, false));
        follow(&mut c, "x");
        c.choose(0, Some('x'));
        c.meant();
        assert!(!c.slid());
    }
}
