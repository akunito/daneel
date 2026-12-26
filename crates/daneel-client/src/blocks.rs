//! The order of the blocks that sessions stand in, one function for the panel's folders now and the bar's remote pills later (so the two never
//! disagree): this machine's groups first, then groups only other machines hold, then one block per other machine for its sessions in no group.

/// A block: a group by name, or another machine's sessions in no group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block<'a> {
    Group(&'a str),
    /// The machine, as its index in the hosts given to `blocks`.
    Machine(usize),
}

/// One machine's sessions for `blocks`: its name and each session's group (none: in no group, or a name the rule refused), in its own order.
pub struct Held<'a> {
    pub host: &'a str,
    pub groups: Vec<Option<&'a str>>,
}

/// The blocks in their order. `local`: this machine's groups in its bar's order; this machine's other groups (another session's) follow as its
/// sessions have them. Then the groups only other machines hold, each where it is first seen in host order; one name on two machines is one
/// block. Then a block for each other machine with a session in no group, in host order. `here`'s sessions in no group are no block: they
/// stay under this machine's heading.
pub fn blocks<'a>(here: Option<&str>, local: &[&'a str], hosts: &[Held<'a>]) -> Vec<Block<'a>> {
    let mut out: Vec<Block<'a>> = Vec::with_capacity(local.len() + hosts.len() + 4);
    fn add<'a>(out: &mut Vec<Block<'a>>, g: &'a str) {
        if !out.contains(&Block::Group(g)) {
            out.push(Block::Group(g));
        }
    }
    for g in local {
        add(&mut out, g);
    }
    let mine = |h: &Held| Some(h.host) == here;
    for h in hosts.iter().filter(|h| mine(h)) {
        for g in h.groups.iter().flatten() {
            add(&mut out, g);
        }
    }
    for h in hosts.iter().filter(|h| !mine(h)) {
        for g in h.groups.iter().flatten() {
            add(&mut out, g);
        }
    }
    for (i, h) in hosts.iter().enumerate() {
        if !mine(h) && h.groups.iter().any(Option::is_none) {
            out.push(Block::Machine(i));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held<'a>(host: &'a str, groups: &[Option<&'a str>]) -> Held<'a> {
        Held {
            host,
            groups: groups.to_vec(),
        }
    }

    /// This machine's groups in bar order, then its other groups, then groups only remote in host order, then the machines' blocks; one name on
    /// two machines is one block.
    #[test]
    fn local_groups_then_remote_only_groups_then_machines() {
        let hosts = [
            held("host-b", &[Some("logs"), Some("infra"), None]),
            held("host-a", &[Some("web"), Some("infra"), Some("side"), None]),
            held("host-c", &[Some("ml"), Some("logs")]),
        ];
        let b = blocks(Some("host-a"), &["infra", "web"], &hosts);
        assert_eq!(
            b,
            [
                Block::Group("infra"),
                Block::Group("web"),
                Block::Group("side"),
                Block::Group("logs"),
                Block::Group("ml"),
                Block::Machine(0),
            ]
        );
    }

    /// A machine of before groups (snapshot3: no group on any row) is a block of its own, after the groups; so is a row whose name was refused
    /// (it comes as none); this machine's rows in no group are never a block.
    #[test]
    fn a_machine_without_groups_is_its_own_block_and_this_one_never() {
        let hosts = [
            held("host-a", &[None, Some("infra")]),
            held("host-b", &[None, None]),
            held("host-c", &[Some("infra"), None]),
        ];
        let b = blocks(Some("host-a"), &[], &hosts);
        assert_eq!(
            b,
            [Block::Group("infra"), Block::Machine(1), Block::Machine(2)]
        );
        // no machine here (no self.name): every machine is another
        let b = blocks(None, &[], &hosts);
        assert_eq!(
            b,
            [
                Block::Group("infra"),
                Block::Machine(0),
                Block::Machine(1),
                Block::Machine(2)
            ]
        );
    }

    /// A machine whose rows are all grouped has no block; nothing in, nothing out.
    #[test]
    fn no_rows_in_no_group_no_machine_block() {
        let hosts = [held("host-a", &[]), held("host-b", &[Some("web")])];
        assert_eq!(blocks(Some("host-a"), &[], &hosts), [Block::Group("web")]);
        assert_eq!(blocks(Some("host-a"), &[], &[]), []);
    }
}
