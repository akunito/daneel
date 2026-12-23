# Test vectors of the inbox contract, version 1

Planned: not built. Both sides read these files: Daneel's own tests when the inbox is built, and an inbox server's (the contract: [docs/inbox.md](../../../docs/inbox.md)).

- `good/<name>.json` and `refused/<name>.json`: the bytes of an order's line, exactly, a line without its LF or with bytes that are not UTF-8 too.
- `<name>.<n>.<type>`: the n-th material of that order, its bytes.
- `<name>.expect`: the machine's state the order is checked against, one line each, then the expected result as the last line:
  - `now <unix s>`: this machine's clock;
  - `host <name>`: this machine's name;
  - `session <rid> <agent> <panes>`: a random id of this machine, its agent and how many panes carry it (two: `shared_session`);
  - `project <word>`: a word of this machine's project list, with `inbox.report_project` on; `projects off`: the option off (and no project lines then);
  - `require_signature`: `inbox.require_signature = true`;
  - `stored <id> <nonce>`: an order already stored here under that id and nonce;
  - last: `ok`, or `refused <reason>` (a word of the contract's closed list).
- A line that breaks more than one rule is refused for the first, in this order: `bad_line`, `bad_json`, `version`, `unknown_field`, `bad_id`, `not_this_host`, `bad_act`, `bad_agent`, the session and project ones, `bad_text`, `text_too_long`, `bad_origin`, `bad_notify`, `bad_material` (what the line declares), `bad_time`, `expired`, `nonce_conflict`, `not_signed`, `bad_signature`, and only then what needs the materials fetched: `material_fetch`, `material_mismatch`, `material_type` (an order refused anyway is never fetched for). (the line must be read before its `v` can be; a line of another version is then not read further.)
- What a line cannot say has no vector here and is a test of the build's own: the refusals at the key (`busy`, `not_agent`, `no_bracketed_paste`, `gone`, `server_changed`, `unknown_session` at the key), `start_failed`, `material_fetch`, `bad_signature` (it needs a key and an allowed-signers file), an envelope with an unknown field, the states, the notices and the report.
