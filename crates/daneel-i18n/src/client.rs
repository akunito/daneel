//! The words the client service puts in the tmux bar and in its toasts: the host chips and their counts, the calm words, and the toasts on
//! the hosts line, all drawn by tmux from the client service. Spanish: Spain, tú, the words of README.es.md; Polish: a draft, chosen only by
//! ui.lang = "pl" until a speaker reviews it. `daneel doctor`, `prefix` with its key and the agent's block words stay as they are typed.

crate::texts! {
    CLIENT = "the bar's chips and the service's toasts (drawn by tmux from the client service)";

    /// toast (Failure, ✗) on the hosts line: a snooze was asked for something that does not ask
    NO_ASK_SNOOZE = "it does not ask now: only an ask can be snoozed", "ahora no pregunta nada: solo se puede posponer una pregunta", "teraz o nic nie pyta: odłożyć można tylko pytanie";
    /// toast (Host, ●): a host that was down is back; {0}: the host
    BACK_ONLINE = "{0} back online", "{0} vuelve a estar en línea", "{0} znów online";
    /// toast (Failure, ⚠): a host still has the same trouble; {0}: the host, {1}: the trouble's word (a text)
    STILL = "{0} · still {1} · daneel doctor", "{0} · sigue {1} · daneel doctor", "{0} · nadal {1} · daneel doctor";
    /// toast (Failure, ⚠): a host needs a person; {0}: the host, {1}: the trouble's word (a text)
    NEEDS_PERSON [same] = "{0} · {1} · daneel doctor", "{0} · {1} · daneel doctor", "{0} · {1} · daneel doctor";
    /// toast (Host, ◐): a host dropped and is retried; {0}: the host
    LOST_RETRYING = "{0} lost · retrying", "{0} perdido · reintentando", "{0} utracony · ponawianie";
    /// toast (Host, !): an agent's news; {0}: the host label, {1}: window index, {2}: window name, {3}: its state's words (error or asks),
    /// {4}: keys.prefix.next's key as tmux writes it (NEWS where it has none)
    PREFIX_GOES_THERE = "{0} {1} {2} {3} · prefix {4} goes there", "{0} {1} {2} {3} · prefix {4} va allí", "{0} {1} {2} {3} · prefix {4} tam trafia";
    /// toast (Host, !): PREFIX_GOES_THERE where keys.prefix.next is none
    NEWS [same] = "{0} {1} {2} {3}", "{0} {1} {2} {3}", "{0} {1} {2} {3}";

    /// toast (Host, ✉): an order of high notify waits for a key; {0}: the act, {1}: where (a window, `new in …` or a session)
    ORDER_WAITS = "an order waits: {0} {1}";
    /// bar chip, panel, ls, menu titles: the host's machine is off the network; {0}: since when (HH:MM)
    ASLEEP_SINCE = "asleep or off since {0}";
    /// toast (Host, ◐): a host that went silent while sessions worked, short enough for the toast's 48 cells with a host of up to 7; {0}: the
    /// host, {1}: how many sessions (the desktop notification says WENT_SILENT)
    WENT_SILENT_TOAST = "{0} went silent, {1} working: asleep or off";
    /// panel and ls: a host that has not answered this service yet; {0}: when the service started (HH:MM)
    UNANSWERED_SINCE = "not answered since the service started at {0}";
    /// bar chip, the counts' words: done but not yet seen
    UNSEEN = "unseen", "sin ver", "niewidziane";
    /// bar chip: since when a host is down; {0}: the time (HH:MM)
    SINCE = "since {0}", "desde {0}", "od {0}";
    /// bar chip: a host silent past stale.after (·)
    STALE = "stale", "obsoleto", "stare";
    /// bar chip: a stale host, and how long ago it was seen; {0}: minutes
    STALE_SEEN = "stale, seen {0}m ago", "obsoleto, visto hace {0}m", "stare, sprzed {0}m";
    /// bar chip calm text: idle, panes exist
    NOTHING_RUNNING = "nothing running", "nada en curso", "nic nie pracuje";
    /// bar chip calm text: nothing at all
    NOTHING_OPEN = "nothing open", "nada abierto", "pusto";
    @plural WENT_SILENT "a host that went silent; {0}: the host, {1}: how many sessions" = ["{0} went silent with {1} session working: asleep or off", "{0} went silent with {1} sessions working: asleep or off"];
}
