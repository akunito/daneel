# The inbox: a contract between Daneel and a server you run

<p><a href="../README.md">← README</a> · <a href="design.md">Design</a> · <a href="configuration.md">Configuration</a></p>

**Built in part: the report.** With `inbox.url` set, this machine's service sends section 1's report (without project words: `inbox.report_project` and the project list come with orders, as do `inbox.new_rid_each_start` and the snapshot's ids of other machines). Orders are claimed, read, checked and stored, and their state is noticed (sections 2, 3 and 5). The panel lists the ones that wait and shows a selected one's card; no key pastes one yet (the pane's last lines beside the text and the key are to come). This machine's chip on the bar is marked with how many wait, and a `high` one gets a toast. The paste they rest on is built (`daneel paste`, [configuration.md](configuration.md), Paste). Version 1 of the contract; the test vectors that both sides read are in [`tests/inbox/v1/`](../tests/inbox/v1/).

Each machine's Daneel, calling **out** with curl and a token of its own, (a) reports its sessions to an inbox server the owner runs, and (b) takes texts that wait there until a person at this machine pastes them into an agent's prompt with a key. It is off by default (`inbox.url` empty). No port is opened on the machine, and the server never holds a key to any machine. Daneel never sends a text to an agent: it pastes, and the Enter in the pane is the person's own.

(Daneel's panel is called an agent inbox in its code, `panel.show_shells`: a different thing from this server.)

## 1. The report

Only Daneel's service sends it; the bar, the panel and the CLI never call the server. One POST of one JSON document on the minute boundary after something changed, once in 10 minutes otherwise, and when the server asks for it (`"report":true`, at most one a minute):

```json
{"v":1, "speaks":[1], "host":"<self.name>", "at":<unix s>, "inbox":"full"|"done_full"|"done_list_missing"|"notices_full", "sessions":[…]}
```

`speaks` lists the versions of orders this machine reads, so a server never sends one it does not know. `inbox` is there only while one of those holds (section 2): nothing new is claimed meanwhile. Per session, and nothing else:

- `id`: the session's random id: 16 bytes from the system's random source, written as 26 base32 characters (RFC 4648 alphabet, lower case, no padding, the last character's spare bits zero: one spelling for each id). Never the conversation's id, never a pane number: it says nothing about what it names.
- `agent`: `claude` or `opencode`.
- `state`: `working`, `asks`, `error`, `done` or `idle`; `since` (unix seconds, rounded down to the minute); with `asks`, `kind`: `permission`, `question` or `other` (what the agent's hook said, never its text).
- `order`: the id of the order last pasted into this session (or cut off on its way there), from the service's own records.
- `project`, and `projects:[…]` (the whole list): only with `inbox.report_project = true` (off by default), words of this machine's own project list (section 2), never a folder's name.
- `window`: only with `inbox.report_window = true` (off by default): the window's name, cleaned, at most 64 characters.
- **Never**: a path, a pane or window title, the screen or its history, a command, the text of a question (not with `panel.ask_text` either, which shows it on this machine's panel only), the conversation's id, a pane number.

**The random id** is made by the machine's own Daneel service once the pane's conversation id is set, kept on the pane (`@daneel_rid`) and in the service's own file `$XDG_STATE_HOME/daneel/rids` (0600, written and synced the moment it is made). A restart never makes a second one; a continued or moved conversation keeps its id, a fork gets a new one; two panes of one conversation: the older keeps it, the newer gets a new one. `inbox.new_rid_each_start = true` gives a new id at each start. Other machines see the id through Daneel's snapshot (an opt-in verb that old clients never ask), so no update has to land on all machines at once.

## 2. The order

One line of JSON, at most 64 KiB, UTF-8 without a BOM, LF-ended, nothing after it:

```json
{"v":1,"id":"<26 base32>","host":"<self.name>","act":"start"|"leave","session":"<rid>"|null,"project":"<word>"|null,"agent":"claude"|"opencode","text":"…","origin":"own"|"others"|"unknown","notify":"low"|"normal"|"high","materials":[{"title":"…","type":"md"|"txt"|"json"|"png"|"jpg","sha256":"<64 hex>","length":<bytes>,"origin":"own"|"others"|"unknown"}],"nonce":"<26 base32>","created_at":<unix s>,"expires_at":<unix s>}
```

- **Strict**: a duplicate key, a wrong type, a null where a value is required, a float, a negative integer or an **unknown field** is refused. An order acts on a machine: a field this Daneel does not know may be one that narrows what the order may do, and ignoring it would do more than its writer meant. Every new field raises `v`.
- **`leave`** pastes the text into the session `session` names (a random id of this machine, of the order's agent, carried by one pane). **`start`** starts a new session of `agent` in the project `project` names, from this machine's own list (`inbox.projects`, word → folder), never a folder of the server's, and pastes the text there.
- **Nothing happens without a key**: the order waits on a card in the panel, which shows the pane's last lines beside the text: a paste goes in after what the prompt already holds (a half-typed command, or `!` shell mode, where the person's Enter would run it as a command), so the person sees it before the key. Its key (`p`, not Enter: the focus stays in the panel) pastes; for a start it starts the agent with Daneel's own fixed command line (never a flag from the order, never one that skips the agent's permission prompts), then pastes once that pane is idle or done, within 60 s, or the card comes back as a leave into that pane.
- **The paste** is one tmux call that checks and pastes, so nothing can change between them: that tmux server, that pane, open (not dead, its input not off), running an agent by its program's name (`claude`, `opencode`; `bwrap` only with a conversation id on the pane), bracketed paste on, state idle, done or waiting at its prompt, and for a leave that session's random id. Else nothing is pasted, and the card says why. No tmux buffer keeps the text.
- **`text`**: 1 byte to 16 KiB of UTF-8, the field alone (the same order holds on every machine: the line of the materials' paths Daneel adds is its own, at most 8 lines under an inbox folder of at most 1024 bytes), with no control character but newline and tab, no C1 control, no line or paragraph separator, no format character (bidirectional, zero-width, tags) and no variation selector but an emoji's own (U+FE0F). Refused, never cleaned. A longer text goes as a material.
- **`origin`**: who made the text and each material, as the writer says: `own`, `others` (from outside: a mail, a web page) or `unknown` (also when missing). Always on the card, as "the server says: …" until orders are signed.
- **`materials`**: at most 8, each at most 1 MiB, no two alike; a `title` of 1 to 64 characters under the text's rule, shown on the card only. Fetched only by the machine that claimed the order, checked against SHA-256 and length, then against the type as far as is cheap (png and jpg by their first bytes; json by its syntax only, at most 64 deep, so a float, a negative number or a duplicate key are fine in a material; md and txt by the text's rule with no 16 KiB cap, so a CR, and a CRLF file, is refused); what is not checked, the card says. A material declared over 1 MiB is refused before anything is fetched; one that cannot be fetched is tried once more, then refused. Daneel names each file `<n>.<type>` (never the server's title) and the pasted text ends with their paths.
- **`notify`**: how loud the waiting order is, `normal` when missing: `low` says nothing on the bar, `normal` is counted in the bar's mark (`✉2`), `high` also gets a toast. Toasts at most one a minute: an order that comes within that minute gets none, then or later.
- **Time**: refused when `created_at` is more than 5 minutes ahead of this machine's clock, when `expires_at` is not after `created_at`, when its life is over 7 days (24 hours for a start), or when it has expired.
- **States**: `delivered` (stored here, waiting for a key) → `interrupted` (written before the paste: after a crash it is never pasted again, and is reported as "may not have been pasted: look at the pane") → `pasted`. Or `expired`, `refused` (with its reason), `withdrawn` (the server took it back before the paste). A refusal at the key (`busy`, `not_agent`, `no_bracketed_paste`, and for a leave `gone`, `server_changed`, `unknown_session`: nothing was pasted) puts the order back to `delivered`, its card says why, and nothing is sent to the server. An id already stored and offered again is answered `delivered` again, without claiming or fetching it again; a `withdrawn` is answered `pasted` for a pasted order, `interrupted` for an interrupted one, what it ended as for one in the replay list, and `withdrawn` for an id not known here.
- **Replay**: every id that ended is kept in a list, synced before the paste, until a day after its expiry (at most 8 days for a refusal); an id in it is never pasted again. A missing or unreadable list claims nothing.
- **No notice is lost**: each state notice is stored and sent again until the server answers 2xx, at the poll's pace, a refusal with its original reason; at most 512 wait, and at that cap nothing new is claimed.
- **A passing trouble of this machine kills no order**: with 32 orders delivered, the replay list full (4096 ids), the list unreadable, or the notices at their cap, nothing is claimed and the order waits on the server; the report says why (`inbox`).
- **Refusal reasons**, a closed list: `version`, `unknown_field`, `bad_line`, `bad_json`, `bad_id`, `not_this_host`, `gone`, `server_changed`, `bad_act`, `bad_agent`, `unknown_session`, `shared_session`, `unknown_project`, `projects_off`, `bad_text`, `text_too_long`, `bad_origin`, `bad_notify`, `bad_material`, `material_mismatch`, `material_type`, `material_fetch`, `start_failed`, `bad_time`, `expired`, `nonce_conflict`, `not_signed`, `bad_signature`, and at the key `busy`, `not_agent`, `no_bracketed_paste`, `held` (a role that holds is on for that session: docs/configuration.md, Roles).

## 3. HTTP

One base URL, https only, the machine's token as `Authorization: Bearer` from a file (never on a command line); curl as `curl -q --proto =https --max-time N --max-filesize N` with no `-L` (`-q` first: no `.curlrc` adds `-k`, a proxy or a redirect), the system's trust store, optionally a pinned key.

| Call | What it is |
|---|---|
| `POST /v1/report` | the report (204); the answer may hold `"report":true` and `"withdrawn":["<id>"]` |
| `GET /v1/orders?wait=25` | a long poll: `{"v":1,"orders":[{"id":"…","length":<bytes>}]}`, ids and lengths only (the bytes of the order's line), at most 32; one over 64 KiB is refused unclaimed |
| `POST /v1/orders/<id>/claim` | the order: `{"v":1,"order":"<the line>","sig":"<signature>"\|null}`; the server's claim lasts 2 minutes, for the download |
| `GET /v1/orders/<id>/materials/<sha256>` | a material, for the machine that claimed it only |
| `POST /v1/orders/<id>/delivered` | stored here (without it the server offers the order again) |
| `POST /v1/orders/<id>/refused` (`{"reason":"<word>"}`), `…/interrupted`, `…/pasted`, `…/expired`, `…/withdrawn` | each state, sent again until a 2xx |

Time limits: about 40 s for the long poll, 20 s for the others, 120 s for a material. 401 or 403: tried again once an hour, said on the bar and by `daneel doctor`; any other failure: the poll's backoff, from 5 s to 10 minutes. Writing orders is not in this contract: the owner's own tool does it, with another credential.

## 4. Versions and what is not known

An order, an envelope or an answer of a version this Daneel does not speak is refused whole, and both sides say which must be updated (Daneel answers `{"refused":"version","speaks":[1]}`). An unknown state from the server is drawn as `?`, counts nowhere and rings nothing. Every word of the server's that is shown must match `[a-z0-9_-]{1,32}`; texts are shown only in the panel's card, never in a tmux format.

## 5. On disk

One folder an order, `$XDG_STATE_HOME/daneel/inbox/<id>/` (0700, files 0600, each written by a temporary name, synced, renamed). An order never pasted is deleted at its expiry or withdrawal; an interrupted or pasted one 7 days after its paste. This is the one exception to "private content is never stored": what a person pasted can be shown again, and what waits for a key waits. None of it goes into a save, a log, an export or a crash report.

## 6. Signatures (a later step)

The owner signs an order with a key made for this alone (a machine's, or a P-256 key made on a phone): `ssh-keygen -Y sign -n daneel-order@1`, verified here with `ssh-keygen -Y verify` against an allowed-signers file of this machine's own (`namespaces="daneel-order@1"`). The signature covers the order's line, byte for byte. With `inbox.require_signature = true` an unsigned order is refused; without it, its card says "not signed". Measured on OpenSSH 10.6p2 with a P-256 key: a good signature verifies; another namespace, a changed line, or an allowed-signers line restricted to another namespace do not.

## 7. What a hostile server can do, and a stolen token

- **A hostile server can** read the reports (which agents run and when, and, with the options on, project words and window names), hold, drop, delay or withdraw orders, offer orders the owner did not write (until signatures are required), flood the queue and the bar within the limits above, and write a text meant to persuade the person: the card is drawn by Daneel with the server's name on it, the text in its own frame with its length and origin.
- **It cannot** paste anything or start an agent without a key press at the machine, paste into anything but an agent at its prompt, send anything to an agent, run a command, read a pane, a screen, a path or a question's text, reach the machine, name a file or a folder there, or make an order live longer than 7 days or come back after it ended.
- **A stolen token** (one machine's) lets its thief read the orders waiting for that machine, send false reports in its name, and claim its orders so that the machine never sees them. It cannot paste, take another machine's orders, or write orders. A new token in the machine's configuration ends it; `daneel doctor` says how.
