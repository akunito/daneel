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
    s
}
