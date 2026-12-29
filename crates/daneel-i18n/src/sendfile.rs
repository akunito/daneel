//! Send a file's popup (`daneel send-file --popup`, from the tab menu, the panel's row menu and the palette): its one field, the line that
//! says what would be sent, the progress, where the file is there and what came of the paste. English only (a new surface).

crate::texts! {
    SENDFILE = "Send a file's popup (the tab menu, the panel's row menu and the palette)";

    /// the field's label, before what was dropped, pasted or typed
    FIELD = "file";
    /// under the empty field
    HINT = "drop a file here, paste or type its path";
    /// the keys while the field is being filled
    KEYS_TYPING = "⏎ check · esc close";
    /// the keys under the line that says what would be sent to another machine
    KEYS_CONFIRM = "⏎ send · esc close";
    /// the keys under the line that says what would be pasted, on this machine
    KEYS_CONFIRM_HERE = "⏎ paste · esc close";
    /// the keys while it is sent
    KEYS_SENDING = "esc stops it";
    /// the keys after a paste that was refused or failed
    KEYS_NOT_PASTED = "p try again · c copy the path · esc close";
    /// the keys after a paste that a pane which runs no agent refused: trying again would not help
    KEYS_SHELL = "c copy the path · esc close";
    /// the label of the line with the real path, links followed
    FROM = "from";
    /// what would be sent: {0} its name, {1} the name it gets there, {2} its size, {3} the machine
    CONFIRM_THERE = "{0} → {1} · {2} · to {3}";
    /// what would be pasted on this machine: {0} its name, {1} its size
    CONFIRM_HERE = "{0} · {1} · on this machine: its own path is pasted, nothing is copied";
    /// {0}: how much of it ssh has read, in percent
    SENDING = "sending {0} %";
    /// after Esc while it is sent, until ssh has ended
    STOPPING = "stopping…";
    /// Esc came after ssh had read the file's last byte, and no answer came: whether it is there is not known
    NOT_CONFIRMED = "stopped after its last byte went: not confirmed, it may be there or not";
    /// a drop or a paste that would make the field longer than it holds
    FIELD_FULL = "the field holds 16 KiB at most";
    /// why the path was not pasted: Esc came after the file had arrived
    STOPPED_THERE = "Esc came after it arrived";
    /// {0}: where the file is there
    PASTING = "there: {0} · pasting its path…";
    /// {0}: where the file is there, {1}: why the paste was refused or failed
    THERE_NOT_PASTED = "there: {0} · not pasted: {1}";
    /// a paste refused: the pane runs no agent (Daneel types nothing into a shell)
    PASTE_NOT_AGENT = "it runs no agent";
    /// a paste refused: the pane's program has not turned bracketed paste on
    PASTE_NO_BRACKETED = "its program has no bracketed paste on";
    /// a paste refused: the agent is not at its prompt
    PASTE_BUSY = "it is working, asking or in error";
    /// why a paste was refused: a role that holds is on for that session
    PASTE_HELD = "a role that holds is on for it (daneel role)";
    /// after c: {0} the path copied
    PATH_COPIED = "copied: {0}";
    /// the field held nothing
    NOTHING = "nothing to send: drop a file here, paste or type its path";
    /// {0}: how many lines the field holds
    ONE_AT_A_TIME = "one file at a time: the field holds {0} lines";
    /// {0}: the line as it was given
    NO_SUCH_FILE = "no such file: {0}";
    /// {0}: the line as it was given
    NOT_WHOLE = "a whole path, from /: {0}";
    /// {0}: the path
    NOT_A_FILE = "{0} is not a file (a folder, a pipe or a device): only a file is sent";
    /// {0}: the path, {1}: the most a file sent may be, in MiB
    TOO_BIG = "{0} is larger than {1} MiB, the most a file sent may be";
    /// a path whose characters cannot be shown on the screen or pasted
    PATH_NOT_SHOWN = "its path has a character that cannot be shown or pasted";
    /// a path that is not UTF-8
    PATH_NOT_UTF8 = "its path is not UTF-8";
}
