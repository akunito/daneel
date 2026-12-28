//! By project: `p` puts the rows not waiting and in no group under their folder's name over every machine, the machines' headings
//! above them; again, by machine.

use crate::folders_tests::{panel, text};
use crate::model::{Line, Panel, Then};
use daneel_term::Key;

fn pane(id: u32, name: &str, state: &str, path: &str, group: Option<&str>) -> String {
    let group = group.map_or(String::new(), |g| format!(r#","group":"{g}""#));
    format!(
        r#"{{"session":"s","window":{id},"window_id":{id},"pane_id":{id},"window_name":"{name}","command":"claude","state":{state},"path":"{path}","title":""{group}}}"#
    )
}

fn host(name: &str, panes: &[String]) -> String {
    format!(
        r#"{{"host":"{name}","current":true,"age_ms":1,"server":{{"pid":1,"start_time":2}},"panes":[{}]}}"#,
        panes.join(",")
    )
}

fn away(name: &str, panes: &[String]) -> String {
    format!(
        r#"{{"host":"{name}","ok":false,"current":true,"error":{{"code":"host_timeout","message":"no answer"}},"age_ms":900000,"server":{{"pid":3,"start_time":4}},"panes":[{}]}}"#,
        panes.join(",")
    )
}

/// Each line as a word: projects as {name}, rows by window name, headings by host.
fn shape(p: &Panel) -> Vec<String> {
    p.lines
        .iter()
        .map(|l| match *l {
            Line::Project(i) => format!("{{{}}}", p.projects[i]),
            Line::Folder(i) => format!("[{}]", p.folders[i].name),
            Line::Pane { host, pane, .. } => p.hosts[host].panes[pane].window_name.clone(),
            Line::Host(h) => format!("<{}>", p.hosts[h].name),
            Line::Waiting(_) => "NEED".to_owned(),
            Line::Blank => "-".to_owned(),
            _ => "?".to_owned(),
        })
        .collect()
}

/// host-a (here): api and docs in /srv/web, cli in /srv/tool; host-b: front in /srv/web, a second web in /work/web, ask (asking) in
/// /srv/tool.
fn two() -> String {
    format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-a",
            &[
                pane(1, "api", r#""working""#, "/srv/web", None),
                pane(2, "docs", r#""working""#, "/srv/web/", None),
                pane(3, "cli", r#""working""#, "/srv/tool", None),
            ]
        ),
        host(
            "host-b",
            &[
                pane(4, "front", r#""working""#, "/srv/web", None),
                pane(5, "other", r#""working""#, "/work/web", None),
                pane(6, "ask", r#""blocked""#, "/srv/tool", None),
            ]
        ),
    )
}

/// One heading for one folder name over two machines, sorted by name; two folders of one name under one heading that names the folders
/// above them; what waits stays in NEED YOU; the machines' headings first; `p` again: by machine as before.
#[test]
fn p_puts_the_rows_under_their_project_over_every_machine_and_back() {
    let mut p = panel(&two());
    let before = shape(&p);
    assert!(
        before.contains(&"<host-b>".to_owned()) && !before.iter().any(|l| l.starts_with('{')),
        "{before:?}"
    );
    assert!(matches!(p.key(Key::Char('p')), Then::ByProject(true)));
    assert_eq!(
        shape(&p),
        [
            "NEED",
            "ask",
            "-",
            "<host-a>",
            "<host-b>",
            "{tool}",
            "cli",
            "{web · srv, work}",
            "api",
            "docs",
            "front",
            "other"
        ],
        "{:?}",
        shape(&p)
    );
    // each row says its machine under a project
    let t = text(&mut p, 100, 24);
    let front = t.lines().find(|l| l.contains("front")).unwrap_or_default();
    assert!(front.contains("host-b"), "{t}");
    assert!(matches!(p.key(Key::Char('p')), Then::ByProject(false)));
    assert_eq!(shape(&p), before);
}

/// The setting opens the panel by project; a machine not reached keeps its heading, and its rows stay under their project, saying so.
#[test]
fn a_machine_not_reached_keeps_its_heading_and_its_rows_say_so() {
    let answer = format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-a",
            &[pane(1, "api", r#""working""#, "/srv/web", None)]
        ),
        away(
            "host-c",
            &[pane(7, "cache", r#""working""#, "/srv/web", None)]
        ),
    );
    let mut p = panel(&answer);
    p.by_project(true);
    assert_eq!(
        shape(&p),
        ["<host-a>", "<host-c>", "{web}", "api", "cache"],
        "{:?}",
        shape(&p)
    );
    let t = text(&mut p, 100, 24);
    let cache = t.lines().find(|l| l.contains("cache")).unwrap_or_default();
    assert!(cache.contains("host-c"), "{t}");
    assert!(
        t.lines()
            .any(|l| l.contains("host-c") && !l.contains("cache")),
        "the machine's heading: {t}"
    );
}

/// Group folders stay as they are (a group is one server's); the rows in no group go under their project, and no machine folder is made.
#[test]
fn a_groups_folder_stays_and_the_rest_go_under_their_project() {
    let answer = format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-a",
            &[
                pane(1, "api", r#""working""#, "/srv/web", Some("infra")),
                pane(2, "notes", r#""working""#, "/srv/web", None),
            ]
        ),
        host(
            "host-b",
            &[pane(3, "logs", r#""working""#, "/srv/web", None)]
        ),
    );
    let mut p = panel(&answer);
    p.by_project(true);
    let s = shape(&p);
    assert!(
        s.contains(&"[infra]".to_owned()) && s.contains(&"api".to_owned()),
        "{s:?}"
    );
    let at = s.iter().position(|l| l == "{web}").expect("a project");
    assert_eq!(&s[at..], ["{web}", "notes", "logs"], "{s:?}");
    assert!(
        !p.folders.iter().any(|f| f.machine.is_some()),
        "a machine's folder by project"
    );
}

/// The same project under another home on each machine is one heading with no parents said; the root, a folder with no slash and a pane
/// whose folder is not known each have theirs.
#[test]
fn one_project_under_two_homes_and_the_odd_paths() {
    let answer = format!(
        r#"{{"hosts":[{},{}]}}"#,
        host(
            "host-a",
            &[
                pane(1, "a", r#""working""#, "/a/u/proj", None),
                pane(2, "root", r#""working""#, "/", None),
                pane(3, "none", r#""working""#, "", None),
            ]
        ),
        host(
            "host-b",
            &[
                pane(4, "b", r#""working""#, "/b/u/proj/", None),
                pane(5, "bare", r#""working""#, "rel", None),
            ]
        ),
    );
    let mut p = panel(&answer);
    p.by_project(true);
    assert_eq!(
        shape(&p),
        [
            "<host-a>", "<host-b>", "{/}", "root", "{?}", "none", "{proj}", "a", "b", "{rel}",
            "bare"
        ],
        "{:?}",
        shape(&p)
    );
}
