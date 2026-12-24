//! The words of the plan for a message to a group or to chosen tabs (`daneel group send`, `daneel select send`).

crate::texts! {
    SEND = "the plan of a message to a group or to chosen tabs (daneel group send --dry-run, daneel select send --dry-run)";

    /// the plan's first line; {0}: the plan id
    HEAD = "plan {0} · dry run: nothing was sent";
    /// a list's heading; {0}: how many sessions
    WOULD = "would get it ({0}):";
    REFUSED = "refused ({0}):";
    NOT_READ_HEAD = "not read ({0}):";
    /// {0}: how many tabs
    SKIPPED = "tabs skipped ({0}):";
    NO_TAKER = "no session would get it";
    FOLDS = "Claude folds a text this long, and may read it as material and not as your words";
    /// why a session does not get the text
    WHY_WORKING = "it is working: refused for now";
    WHY_ASKING = "it is asking something: refused for now";
    WHY_ERROR = "it is in an error: nothing says when that ends";
    WHY_NO_STATE = "it has no state: nothing says it is at its prompt";
    WHY_NOT_AGENT = "no agent runs there";
    WHY_AGENT_NOT_SUPPORTED = "only Claude Code takes a message so far";
    WHY_SELF = "it is the pane this command runs in";
    WHY_NO_CONVERSATION = "its pane says no conversation id";
    WHY_NOT_READ = "not read: that machine's state is not known here";
    WHY_BAD_VIEW = "the view does not say which pane it shows";
    /// errors
    SEND_NOT_BUILT = "sending is not built yet: only --dry-run, which shows who would get the text and writes nothing";
    NO_TEXT = "there is no text on stdin";
    TOO_LONG = "the text is longer than 16 KiB: nothing is planned";
    NOT_UTF8 = "the text on stdin is not UTF-8";
    COMMAND_TEXT = "a command is not a message: the text may not begin with ! or /, nor be exit, quit, :q, :q!, :wq or :wq!";
    TOO_MANY = "{0} sessions, more than 64: nothing is planned";
    NO_GROUP = "no tab is in the group {0}";
    NONE_CHOSEN = "that client has chosen no tab there";
    OTHER_SERVER = "this tmux is not the one the configuration names";
    NO_HASH = "no program to make the plan's id with (sha256sum or shasum)";
}
