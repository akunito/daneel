use crate::{FIELDS, PANE_FILTER, PROTO};
use std::fmt::Write;

/// The generated block of `agent/daneel-agent`: the formats as POSIX sh assignments. A test compares it with the script.
///
/// Control characters are replaced inside tmux, so a value cannot hold a separator or a line end. The class is a byte range because `[[:cntrl:]]` holds a colon,
/// which ends the modifier: that format silently expands to nothing (measured on 3.7b). It depends on the host's regex library (musl's gives up on invalid
/// UTF-8 and leaves the value as it is), so it keeps good data readable; what stops forged records is the nonce. The length is bounded too: a title can be
/// hundreds of kilobytes, in every poll. Together about 0.5 ms over 21 panes.
pub fn agent_constants() -> String {
    let mut s = format!("PROTO={PROTO}\nPANE_FILTER='{PANE_FILTER}'\nPANE_FORMAT=$(printf '");
    for f in FIELDS {
        let _ = write!(s, "\\037#{{=512;s/[\\001-\\037\\177]/_/:{f}}}");
    }
    s.push_str("')\n");
    // `history`'s line for each window of the pane: in the shell's printf, as `history_row` has it for this machine.
    let _ = writeln!(
        s,
        "HISTORY_ROW=$(printf '#{{?{PANE_FILTER},1,0}}\\t#{{window_index}}\\t#{{=512;s/[\\001-\\037\\177]/_/:window_name}}')"
    );
    s
}

/// For `daneel export` and the agent's `history`: for each window that has the pane, 1 where it is the user's own (0 in a view), its index and
/// name, without control characters.
pub fn history_row() -> String {
    format!(
        "#{{?{PANE_FILTER},1,0}}\t#{{window_index}}\t#{{=512;s/[\u{1}-\u{1f}\u{7f}]/_/:window_name}}"
    )
}
