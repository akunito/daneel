use crate::{
    AGENT_START, ASKING, CAPABILITIES, DEAD_FIELD, FIELDS, FRONT_ASKED, GROUP_FIELD, PANE_FILTER,
    PROTO, PUT_FOLDER_MAX, PUT_MAX, QUESTION_CUT, QUESTION_FIELD, QUESTION_MOST, ROLES_CUT,
    ROLES_FIELD, ROLES_MOST, VIEW_COMMAND,
};
use std::fmt::Write;

/// The generated block of `agent/daneel-agent`: the formats as POSIX sh assignments. A test compares it with the script.
///
/// Control characters are replaced inside tmux, so a value cannot hold a separator or a line end. The class is a byte range because `[[:cntrl:]]` holds a colon,
/// which ends the modifier: that format silently expands to nothing (measured on 3.7b). It depends on the host's regex library (musl's gives up on invalid
/// UTF-8 and leaves the value as it is), so it keeps good data readable; what stops forged records is the nonce. The length is bounded too: a title can be
/// hundreds of kilobytes, in every poll. Together about 0.5 ms over 21 panes.
pub fn agent_constants() -> String {
    let mut s = format!(
        "PROTO={PROTO}\nCAPABILITIES={CAPABILITIES}\nPANE_FILTER='{PANE_FILTER}'\nVIEW_COMMAND='{VIEW_COMMAND}'\nPANE_FORMAT=$(printf '"
    );
    for f in FIELDS {
        let _ = write!(s, "\\037#{{=512;s/[\\001-\\037\\177]/_/:{f}}}");
    }
    s.push_str("')\n");
    // `snapshot2`: the same and two more; an agent of before answers `snapshot` only, and a client asks for what the hello offers
    let _ = writeln!(
        s,
        "PANE_FORMAT2=\"$PANE_FORMAT\"$(printf '\\037#{{=512;s/[\\001-\\037\\177]/_/:{DEAD_FIELD}}}\\037{}')",
        AGENT_START.replace('\\', "\\\\")
    );
    // `snapshot3`: which panes it looks at; the format's field holds pids found at run time, so the script makes it (snapshot3)
    let _ = writeln!(s, "FRONT_ASKED='{FRONT_ASKED}'");
    // `snapshot4`: snapshot3's and the window's group after it
    let _ = writeln!(
        s,
        "GROUP_TAIL=$(printf '\\037#{{=512;s/[\\001-\\037\\177]/%%/:{GROUP_FIELD}}}')"
    );
    // `snapshot5`: snapshot4's and the question of a pane that asks after it, empty for every other pane; tmux substitutes before it cuts
    // (measured on 3.8a: tests/agent.rs, the wide question), so the mark after a cut question is the only control character in it
    let _ = writeln!(
        s,
        "QUESTION_TAIL=$(printf '\\037#{{?#{{m/r:{ASKING},#{{@claude}}}},#{{=/{QUESTION_MOST}/\\{:03o};s/[\\001-\\037\\177]/ /:{QUESTION_FIELD}}},}}')",
        u32::from(QUESTION_CUT)
    );
    // `snapshot6` and `snapshot7`: the pane's roles after the question (empty in snapshot6); substituted, then cut with its mark, as the question
    let _ = writeln!(
        s,
        "ROLES_TAIL=$(printf '\\037#{{=/{ROLES_MOST}/\\{:03o};s/[\\001-\\037\\177]/%%/:{ROLES_FIELD}}}')",
        u32::from(ROLES_CUT)
    );
    // `history`'s line for each window of the pane: in the shell's printf, as `history_row` has it for this machine.
    let _ = writeln!(
        s,
        "HISTORY_ROW=$(printf '#{{?{PANE_FILTER},1,0}}\\t#{{window_index}}\\t#{{=512;s/[\\001-\\037\\177]/_/:window_name}}')"
    );
    // and the pane's width, on a row of its own that a client of before skips (fewer than three fields): a row a program wrapped itself has no
    // wrap mark for `-J` (see `width_row`)
    let _ = writeln!(
        s,
        "WIDTH_ROW=$(printf '{}')",
        width_row().replace('\t', "\\t")
    );
    // `put`'s caps
    let _ = writeln!(s, "PUT_MAX={PUT_MAX}\nPUT_FOLDER_MAX={PUT_FOLDER_MAX}");
    s
}

/// For `daneel export` and the agent's `history`, after the windows' rows: `w`, a tab and the pane's width. A row as wide as the pane may go on
/// in the next one: zsh's line editor writes the last column and then a newline of its own, so tmux marks no wrap and `capture-pane -J` joins
/// nothing (hand check, 2026-12-14: `export API_KE` / `Y=zzzz9999notreal` was exported in clear).
pub fn width_row() -> &'static str {
    "w\t#{pane_width}"
}

/// For `daneel export` and the agent's `history`: for each window that has the pane, 1 where it is the user's own (0 in a view), its index and
/// name, without control characters.
pub fn history_row() -> String {
    format!(
        "#{{?{PANE_FILTER},1,0}}\t#{{window_index}}\t#{{=512;s/[\u{1}-\u{1f}\u{7f}]/_/:window_name}}"
    )
}
