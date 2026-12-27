//! Negative tests of the repository guards: each one must be able to fail.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::disallowed_methods,
    clippy::exit,
    clippy::mem_forget,
    reason = "test code: a panic is the test failing, and the test runner has the deadline"
)]

use daneel_lab::{assert_fails_with, assert_ok};
use std::path::PathBuf;
use std::process::{Command, Output};

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Scratch(PathBuf);

impl Scratch {
    /// A throwaway git repository holding only the scanner and its generic patterns.
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("dt-guard-{name}-{}", std::process::id()));
        let s = Scratch(dir);
        std::fs::create_dir_all(s.0.join("scripts")).expect("mkdir");
        for f in [
            "scripts/scan-private-terms",
            "scripts/check-golden",
            "scripts/check-test-removed",
            "scripts/check-lab-hermetic",
            "scripts/check-flake-green",
            ".private-terms.example",
        ] {
            std::fs::copy(format!("{REPO}/{f}"), s.0.join(f)).expect("copy");
        }
        assert_ok(&s.git(&["init", "-q"]));
        s
    }

    fn cmd(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.current_dir(&self.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        c
    }

    fn git(&self, args: &[&str]) -> Output {
        self.cmd("git").args(args).output().expect("spawn git")
    }

    fn stage(&self, file: &str, text: &str) {
        std::fs::write(self.0.join(file), text).expect("write");
        assert_ok(&self.git(&["add", "-f", "--", file]));
    }

    fn scan_message(&self, text: &str) -> Output {
        std::fs::write(self.0.join("msg"), text).expect("write");
        self.cmd("sh")
            .args(["scripts/scan-private-terms", "--message", "msg"])
            .output()
            .expect("spawn scan")
    }

    fn scan(&self) -> Output {
        self.cmd("sh")
            .args(["scripts/scan-private-terms", "--staged"])
            .output()
            .expect("spawn scan")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Assembled at run time, or the scanner would reject this very file.
fn private_samples() -> Vec<String> {
    vec![
        ["192", "0", "2", "7"].join("."),
        ["", "home", "someone", "x"].join("/"),
        ["someone", "example.org"].join("@"),
        ["-----BEGIN OPENSSH", "PRIVATE KEY-----"].join(" "),
    ]
}

#[test]
fn staged_scan_passes_clean_content() {
    let s = Scratch::new("clean");
    s.stage("a.txt", "host-a and host-b\n");
    assert_ok(&s.scan());
}

#[test]
fn staged_scan_rejects_each_kind_of_private_content() {
    for (i, sample) in private_samples().into_iter().enumerate() {
        let s = Scratch::new(&format!("content{i}"));
        s.stage("a.txt", &format!("before\n{sample}\n"));
        let out = s.scan();
        assert_fails_with(&out, "private terms found");
        assert!(
            String::from_utf8_lossy(&out.stdout).contains("a.txt:2:"),
            "{out:?}"
        );
    }
}

/// What is committed is the index: cleaning the working copy without staging it must not pass.
#[test]
fn staged_scan_reads_the_index_not_the_working_tree() {
    let s = Scratch::new("index");
    s.stage("a.txt", &private_samples()[0]);
    std::fs::write(s.0.join("a.txt"), "clean\n").expect("write");
    assert_fails_with(&s.scan(), "private terms found");
}

#[test]
fn staged_scan_rejects_names_odd_names_and_owner_terms() {
    let s = Scratch::new("names");
    std::fs::write(s.0.join(".private-terms"), "secretproject\n").expect("write");
    s.stage("SecretProject.txt", "clean\n");
    assert_fails_with(&s.scan(), "private term in file name");

    let s = Scratch::new("odd");
    s.stage("ñ \"x\".txt", &private_samples()[0]);
    assert_fails_with(&s.scan(), "private terms found");
}

/// `git show` of a path that git quotes must not turn into an empty, passing scan of a staged binary either.
#[test]
fn staged_scan_reads_binary_files() {
    let s = Scratch::new("binary");
    s.stage("a.bin", &format!("\0\0contact: {}\0", private_samples()[2]));
    assert_fails_with(&s.scan(), "private terms found");
}

#[test]
fn staged_scan_rejects_the_owner_list_itself_and_a_broken_one() {
    let s = Scratch::new("owner");
    s.stage(".private-terms", "x\n");
    assert_fails_with(&s.scan(), "must never be committed");

    let s = Scratch::new("regex");
    std::fs::write(s.0.join(".private-terms"), "(\n").expect("write");
    s.stage("a.txt", "clean\n");
    assert_fails_with(&s.scan(), "invalid pattern list");
}

#[test]
fn staged_scan_sees_past_stray_bytes_and_sentence_ends() {
    let s = Scratch::new("latin1");
    std::fs::write(
        s.0.join("a.txt"),
        [b"\xe9 ", private_samples()[2].as_bytes(), b"\n"].concat(),
    )
    .expect("write");
    assert_ok(&s.git(&["add", "a.txt"]));
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("stop");
    s.stage("a.txt", &format!("It is {}.\n", private_samples()[0]));
    assert_fails_with(&s.scan(), "private terms found");
}

#[test]
fn tree_scan_rejects_a_symlink_target() {
    let s = Scratch::new("link");
    let scan = || {
        s.cmd("sh")
            .args(["scripts/scan-private-terms", "--tree", "."])
            .output()
            .expect("spawn scan")
    };
    std::fs::remove_dir_all(s.0.join(".git")).expect("rm");
    assert_ok(&scan());
    std::os::unix::fs::symlink(&private_samples()[1], s.0.join("l")).expect("symlink");
    assert_fails_with(&scan(), "private term in file name");
}

#[test]
fn message_scan_allows_only_the_attribution_address() {
    let s = Scratch::new("msg");
    let at = "@";
    let trailer = format!("Co-Authored-By: Claude Opus <noreply{at}anthropic.com>");
    assert_ok(&s.scan_message(&format!("Subject\n\n{trailer}\n")));
    assert_fails_with(
        &s.scan_message(&format!("Subject {}\n\n{trailer}\n", private_samples()[2])),
        "private terms found",
    );
}

/// Whatever the scanner cannot read must fail it, never pass.
#[test]
fn scan_fails_closed_on_what_it_cannot_read() {
    let s = Scratch::new("closed");
    let tree = || {
        s.cmd("sh")
            .args(["scripts/scan-private-terms", "--tree", "."])
            .output()
            .expect("spawn scan")
    };
    let out = s
        .cmd("sh")
        .args(["scripts/scan-private-terms", "--message", "missing"])
        .output()
        .expect("spawn scan");
    assert_fails_with(&out, "cannot read");
    std::fs::write(s.0.join("a\nb"), "clean\n").expect("write");
    assert_fails_with(&tree(), "cannot read");
    std::fs::remove_file(s.0.join("a\nb")).expect("rm");
    let f = s.0.join("closed.txt");
    std::fs::write(&f, "clean\n").expect("write");
    std::fs::set_permissions(&f, std::os::unix::fs::PermissionsExt::from_mode(0o000))
        .expect("chmod");
    // Root reads mode 000 anyway, then there is nothing to test.
    if std::fs::read(&f).is_err() {
        assert_fails_with(&tree(), "cannot read");
    }
}

#[test]
fn staged_scan_sees_past_nul_bytes_utf16_and_crlf_lists() {
    let mail = ["a", "b.org"].join("@");
    let s = Scratch::new("nul");
    s.stage("a.txt", &format!("\0\n{mail}\n"));
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("utf16");
    s.stage(
        "a.txt",
        &mail.chars().flat_map(|c| [c, '\0']).collect::<String>(),
    );
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("crlf");
    std::fs::write(s.0.join(".private-terms"), "secretproject\r\n").expect("write");
    s.stage("a.txt", "the SecretProject\n");
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("adjacent");
    std::fs::write(
        s.0.join("a.txt"),
        [b"\xe9", private_samples()[0].as_bytes(), b"\xe9\n"].concat(),
    )
    .expect("write");
    assert_ok(&s.git(&["add", "a.txt"]));
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("msgbyte");
    std::fs::write(
        s.0.join("m"),
        [b"caf\xe9 ", mail.as_bytes(), b"\n"].concat(),
    )
    .expect("write");
    let out = s
        .cmd("sh")
        .args(["scripts/scan-private-terms", "--message", "m"])
        .output()
        .expect("spawn scan");
    assert_fails_with(&out, "private terms found");
}

#[test]
fn staged_scan_rejects_ipv6_but_not_rust_paths() {
    let s = Scratch::new("v6ok");
    s.stage(
        "a.rs",
        "use std::ffi::c_int; a::b::c::d(1); x:y:z; 12:34:56; f::<A>::b() 38:2:255:0:0 2026:12:10 aa:bb:cc:dd:ee:ff fd::x()\n",
    );
    assert_ok(&s.scan());
    for (i, sample) in [
        ["2001:db8:", ":7"].concat(),
        ["fd7a:115c:a1e0:", ":1"].concat(),
        ["fe80:", ":1ff:fe23:4567:890a"].concat(),
    ]
    .iter()
    .enumerate()
    {
        let s = Scratch::new(&format!("v6{i}"));
        s.stage("a.txt", &format!("at {sample} now\n"));
        assert_fails_with(&s.scan(), "private terms found");
    }
}

#[test]
fn staged_scan_sees_accents_nul_fields_and_odd_names() {
    let s = Scratch::new("accent");
    std::fs::write(s.0.join(".private-terms"), "ñandú\n").expect("write");
    s.stage("a.txt", "el ÑANDÚ\n");
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("fields");
    s.stage("a.bin", &format!("22\0{}\0", private_samples()[0]));
    assert_fails_with(&s.scan(), "private terms found");

    let s = Scratch::new("bytename");
    let name = [b"a\xe9", private_samples()[0].as_bytes()].concat();
    let name = <std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&name);
    std::fs::write(s.0.join(name), "clean\n").expect("write");
    assert_ok(&s.git(&["add", "-A"]));
    assert_fails_with(&s.scan(), "private term in file name");
}

/// A commit goes out on the record of its tree alone, whatever is checked out; macOS code is compiled, from the working tree, which must be that commit.
#[test]
fn pre_push_accepts_only_a_tree_whose_check_was_green() {
    let s = Scratch::new("push");
    let user_email_noreply = format!("user.email={}", noreply("x"));
    for (file, text) in [
        ("lab/check-live-tmux-dir", "#!/bin/sh\n"),
        (
            "scripts/check-darwin",
            "#!/bin/sh\necho reached darwin >&2\nexit 9\n",
        ),
    ] {
        std::fs::create_dir_all(s.0.join("lab")).expect("mkdir");
        daneel_lab::write_program(&s.0.join(file), text);
    }
    let git = |args: &[&str]| {
        let id = [
            "-c",
            "user.name=x",
            "-c",
            user_email_noreply.as_str(),
            "-c",
            "commit.gpgsign=false",
        ];
        let o = s.git(&[&id, args].concat());
        assert_ok(&o);
        String::from_utf8_lossy(&o.stdout).trim().to_owned()
    };
    let push_as = |sha: &str, name: &str| {
        let mut c = s
            .cmd("sh")
            .arg(format!("{REPO}/.githooks/pre-push"))
            .args(["origin", "url"])
            .env("DANEEL_RUST_SRC", "x")
            .stdin(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn hook");
        let line = format!("refs/x {sha} {name} {}\n", "0".repeat(40));
        std::io::Write::write_all(&mut c.stdin.take().expect("stdin"), line.as_bytes())
            .expect("write");
        c.wait_with_output().expect("hook")
    };
    let push = |sha: &str| push_as(sha, "refs/heads/x");
    let green =
        s.0.join(git(&["rev-parse", "--git-common-dir"]))
            .join("daneel-flake-green-2");
    let write_down = |sha: &str| {
        let tree = git(&["rev-parse", &format!("{sha}^{{tree}}")]);
        std::fs::write(&green, format!("{tree}\n")).expect("write");
    };
    git(&["add", "-A"]);
    git(&["commit", "-qm", "one"]);
    let one = git(&["rev-parse", "HEAD"]);
    git(&["tag", "-a", "-m", "t", "v"]);
    s.stage("code", "2");
    git(&["commit", "-qm", "two"]);
    let two = git(&["rev-parse", "HEAD"]);
    let none = "no green nix flake check";
    assert_fails_with(&push(&two), none);
    write_down(&two);
    assert_ok(&push(&two));
    // the record is of a tree: another commit's is not its own, checked out or not
    assert_fails_with(&push(&one), none);
    assert_fails_with(&push("x"), "not a commit");
    write_down(&one);
    assert_fails_with(&push(&two), none);
    assert_ok(&push(&one));
    assert_ok(&push(&git(&["rev-parse", "v"])));
    assert_ok(&push(&"0".repeat(40)));
    // what a later commit took away goes out all the same, and so does a message, a tag's too
    let term = &private_samples()[0];
    s.stage("gone", term);
    git(&["commit", "-qm", "adds it"]);
    s.stage("gone", "nothing");
    git(&["commit", "-qm", "takes it away"]);
    write_down("HEAD");
    let out = push(&git(&["rev-parse", "HEAD"]));
    assert_fails_with(&out, "private terms found");
    git(&["checkout", "-q", &two]);
    git(&["commit", "-q", "--allow-empty", "-m", &format!("on {term}")]);
    write_down("HEAD");
    assert_fails_with(&push(&git(&["rev-parse", "HEAD"])), "private terms found");
    git(&["checkout", "-q", &two]);
    write_down(&two);
    git(&["tag", "-a", "-m", &format!("of {term}"), "told"]);
    assert_fails_with(&push(&git(&["rev-parse", "told"])), "private terms found");
    let id = ["-c", "user.name=x", "-c", "user.email=x@host-a"];
    assert_ok(&s.git(&[&id[..], &["tag", "-a", "-m", "t", "made"]].concat()));
    assert_fails_with(&push(&git(&["rev-parse", "made"])), "made up by git");
    write_down(&two);
    assert_fails_with(
        &push_as(&two, &format!("refs/heads/{term}")),
        "in the name of a ref",
    );
    // what another remote has is judged for this one; what this one has is not judged again
    git(&["checkout", "-q", &two]);
    git(&["commit", "-q", "--allow-empty", "-m", &format!("at {term}")]);
    write_down("HEAD");
    let head = git(&["rev-parse", "HEAD"]);
    git(&["update-ref", "refs/remotes/elsewhere/main", &head]);
    assert_fails_with(&push(&head), "private terms found");
    git(&["update-ref", "refs/remotes/origin/main", &head]);
    assert_ok(&push(&head));
    git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    git(&["checkout", "-q", &two]);
    write_down(&one);
    // work that goes on is not in the push
    std::fs::write(s.0.join("dirty"), "x").expect("write");
    assert_ok(&push(&one));
    std::fs::remove_file(s.0.join("dirty")).expect("rm");

    std::fs::create_dir_all(s.0.join("crates/daneel-sys/src")).expect("mkdir");
    s.stage("crates/daneel-sys/src/lib.rs", "//\n");
    git(&["commit", "-qm", "three"]);
    let three = git(&["rev-parse", "HEAD"]);
    write_down(&three);
    // that commit is compiled, whatever is in this tree by then
    std::fs::write(s.0.join("scripts/check-darwin"), "#!/bin/sh\nexit 0\n").expect("write");
    assert_fails_with(&push(&three), "reached darwin");
    git(&["checkout", "-q", "-f", &two]);
    assert_fails_with(&push(&three), "reached darwin");
    let trees = git(&["worktree", "list"]);
    assert_eq!(trees.lines().count(), 1, "one is left: {trees}");
    // two refs of one tree: compiled once, and nothing is left
    git(&["checkout", "-q", "-f", &three]);
    let bad = s.0.join("scripts/check-darwin");
    std::fs::write(&bad, "#!/bin/sh\necho once >>\"$DONE\"\n").expect("write");
    git(&["add", "scripts/check-darwin"]);
    git(&["commit", "-qm", "three, checked"]);
    write_down("HEAD");
    let head = git(&["rev-parse", "HEAD"]);
    let mut c = s
        .cmd("sh")
        .arg(format!("{REPO}/.githooks/pre-push"))
        .args(["origin", "url"])
        .env("DANEEL_RUST_SRC", "x")
        .env("DONE", s.0.join("done"))
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("spawn hook");
    let line = format!("refs/x {head} refs/heads/x {}\n", "0".repeat(40)).repeat(2);
    std::io::Write::write_all(&mut c.stdin.take().expect("stdin"), line.as_bytes()).expect("write");
    assert!(c.wait().expect("hook").success());
    assert_eq!(
        std::fs::read_to_string(s.0.join("done")).expect("done"),
        "once\n",
        "the same tree is compiled once"
    );
    let trees = git(&["worktree", "list"]);
    assert_eq!(trees.lines().count(), 1, "one is left: {trees}");
    git(&["checkout", "-q", "-f", &three]);
    // one that takes the file away is macOS code too
    assert_ok(&s.git(&["update-ref", "refs/remotes/origin/main", &three]));
    git(&["checkout", "-q", "-f", &three]);
    git(&["rm", "-q", "crates/daneel-sys/src/lib.rs"]);
    git(&["commit", "-qm", "four"]);
    write_down("HEAD");
    assert_fails_with(&push(&git(&["rev-parse", "HEAD"])), "reached darwin");
}

/// GitHub's noreply address for a scratch commit, built here: a literal address in a file is what the scan refuses.
fn noreply(local: &str) -> String {
    [local, "users.noreply.github.com"].join("@")
}

/// A commit that no remote's main has yet is made under GitHub's noreply address, its author and its committer; what main has keeps its own.
#[test]
fn a_new_commit_is_made_under_the_noreply_address() {
    let s = Scratch::new("noreply");
    let as_ = |author: &str, committer: &str, message: &str| {
        let mut c = s.cmd("git");
        c.args(["commit", "-q", "--allow-empty", "-m", message])
            .env("GIT_AUTHOR_NAME", "x")
            .env("GIT_AUTHOR_EMAIL", author)
            .env("GIT_COMMITTER_NAME", "x")
            .env("GIT_COMMITTER_EMAIL", committer);
        assert_ok(&c.output().expect("commit"));
    };
    let scan = || {
        s.cmd("sh")
            .args(["scripts/scan-private-terms", "--commits", "HEAD"])
            .output()
            .expect("spawn scan")
    };
    let noreply = noreply("1+x");
    let noreply = noreply.as_str();
    let other = ["x", "example.org"].join("@");
    let other = other.as_str();
    let refused = "not GitHub's noreply one";
    assert_ok(&s.git(&["add", "-A"]));
    as_(noreply, noreply, "one");
    assert_ok(&scan());
    as_(other, noreply, "an author");
    assert_fails_with(&scan(), refused);
    // the same commit, once a remote's main has it, is history: not refused
    assert_ok(&s.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]));
    assert_ok(&scan());
    assert_ok(&s.git(&["update-ref", "-d", "refs/remotes/origin/main"]));
    assert_ok(&s.git(&["reset", "-q", "--hard", "HEAD~1"]));
    as_(noreply, other, "a committer");
    let out = scan();
    assert_fails_with(&out, refused);
    // what the refusal says names no address
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!said.contains(other), "{said}");
    // as the hook asks it, "$sha --not --remotes=X", pushing to a remote X that has nothing (a first push): the history another remote's
    // main has is not refused, and what is newer than it is (the exemption's own --not once undid the hook's: audit, measured)
    let hook = |remote: &str| {
        let not = format!("--remotes={remote}");
        s.cmd("sh")
            .args([
                "scripts/scan-private-terms",
                "--commits",
                "HEAD",
                "--not",
                &not,
            ])
            .output()
            .expect("spawn scan")
    };
    assert_ok(&s.git(&["update-ref", "refs/remotes/pub/main", "HEAD"]));
    assert_ok(&hook("new"));
    as_(other, other, "newer than pub's main");
    assert_fails_with(&hook("new"), refused);
    assert_ok(&s.git(&["update-ref", "-d", "refs/remotes/pub/main"]));
    // a tag's tagger too (no tag is published yet: every one is held to it)
    assert_ok(&s.git(&["reset", "-q", "--hard", "HEAD~2"]));
    let tag = |tagger: &str, name: &str| {
        let mut c = s.cmd("git");
        c.args(["tag", "-a", "-m", "t", name])
            .env("GIT_COMMITTER_NAME", "x")
            .env("GIT_COMMITTER_EMAIL", tagger);
        assert_ok(&c.output().expect("tag"));
        s.cmd("sh")
            .args(["scripts/scan-private-terms", "--tag", name])
            .output()
            .expect("spawn scan")
    };
    assert_ok(&tag(noreply, "fine"));
    assert_fails_with(&tag(other, "by-another"), refused);
}

/// The files of a commit are all scanned, also two whose names a locale takes for the same, and what cannot be read is no pass.
#[test]
fn no_file_of_a_commit_is_left_out() {
    use std::os::unix::ffi::OsStrExt;
    let s = Scratch::new("leftout");
    let user_email_noreply = format!("user.email={}", noreply("x"));
    let id = ["-c", "user.name=x", "-c", user_email_noreply.as_str()];
    let commit = |message: &str| {
        assert_ok(&s.git(&["add", "-A"]));
        assert_ok(&s.git(&[&id[..], &["commit", "-qm", message]].concat()));
    };
    let scan = |path: Option<&str>| {
        let mut c = s.cmd("sh");
        c.args(["scripts/scan-private-terms", "--commits", "HEAD"])
            .env("LC_ALL", "en_US.UTF-8");
        if let Some(p) = path {
            c.env("PATH", p);
        }
        c.output().expect("spawn scan")
    };
    let file = |name: &[u8], text: &str| {
        std::fs::write(s.0.join(std::ffi::OsStr::from_bytes(name)), text).expect("write");
    };
    file(b"caf\xe9.txt", "clean\n");
    commit("one");
    assert_ok(&scan(None));
    let host = ["-c", "user.name=x", "-c", "user.email=x@host-a"];
    let made_up = ["commit", "-q", "--allow-empty", "-m", "two"];
    assert_ok(&s.git(&[&host[..], &made_up].concat()));
    assert_fails_with(&scan(None), "made up by git");
    assert_ok(&s.git(&["reset", "-q", "--hard", "HEAD~1"]));
    // a git that cannot list the files
    let real = std::env::split_paths(&std::env::var_os("PATH").expect("PATH"))
        .map(|d| d.join("git"))
        .find(|f| f.is_file())
        .expect("git");
    let bin = s.0.join("bin");
    std::fs::create_dir(&bin).expect("mkdir");
    let fake = format!(
        "#!/bin/sh\ncase $1 in diff-tree) exit 128 ;; esac\nexec {} \"$@\"\n",
        real.display()
    );
    daneel_lab::write_program(&bin.join("git"), &fake);
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").expect("PATH"));
    assert!(!scan(Some(&path)).status.success());
    std::fs::remove_dir_all(&bin).expect("rm");
    // a name that would be read as two others
    file(b"code\ncode2", "x");
    file(b"code", "x");
    file(b"code2", "x");
    commit("two");
    assert_fails_with(&scan(None), "with a newline");
    assert_ok(&s.git(&["reset", "-q", "--hard", "HEAD~1"]));
    file(b"caf\xea.txt", &private_samples()[0]);
    file(b"caf\xe8.txt", "clean\n");
    commit("three");
    assert_fails_with(&scan(None), "private terms found");
}

/// The owner's list is in the main checkout alone; what is committed in a linked worktree is held to it too.
#[test]
fn a_worktree_is_held_to_the_owners_list() {
    let s = Scratch::new("wt");
    let user_email_noreply = format!("user.email={}", noreply("x"));
    std::fs::write(s.0.join(".private-terms"), "acme-secret\n").expect("write");
    assert_ok(&s.git(&["add", "scripts", ".private-terms.example"]));
    let commit = [
        "-c",
        "user.name=x",
        "-c",
        user_email_noreply.as_str(),
        "commit",
        "-qm",
        "one",
    ];
    assert_ok(&s.git(&commit));
    assert_ok(&s.git(&["worktree", "add", "-q", "--detach", "w"]));
    let staged = |text: &str| {
        std::fs::write(s.0.join("w/a.txt"), text).expect("write");
        assert_ok(&s.git(&["-C", "w", "add", "a.txt"]));
        s.cmd("sh")
            .current_dir(s.0.join("w"))
            .args(["scripts/scan-private-terms", "--staged"])
            .output()
            .expect("spawn scan")
    };
    assert_ok(&staged("host-a"));
    assert_fails_with(&staged("the Acme-Secret plan"), "private terms found");
}

/// A commit that takes tests away says why: in the commit hook and before a push; a renamed or moved test is none taken away.
#[test]
fn a_removed_test_says_why() {
    let s = Scratch::new("removed");
    let user_email_noreply = format!("user.email={}", noreply("x"));
    let git = |args: &[&str]| {
        let id = [
            "-c",
            "user.name=x",
            "-c",
            user_email_noreply.as_str(),
            "-c",
            "core.hooksPath=/dev/null",
        ];
        let o = s.git(&[&id, args].concat());
        assert_ok(&o);
        String::from_utf8(o.stdout)
            .expect("utf-8")
            .trim()
            .to_owned()
    };
    let check = |args: &[&str]| {
        s.cmd("sh")
            .arg("scripts/check-test-removed")
            .args(args)
            .output()
            .expect("spawn")
    };
    let commit = |message: &str, wrong: Option<&str>| {
        std::fs::write(s.0.join("msg"), message).expect("write");
        let before = git(&["rev-parse", "HEAD"]);
        let index = check(&["--index", "msg"]);
        git(&["commit", "-q", "-F", "msg"]);
        let pushed = check(&["--commits", &format!("{before}..HEAD")]);
        for o in [index, pushed] {
            match wrong {
                Some(w) => assert_fails_with(&o, w),
                None => assert_ok(&o),
            }
        }
    };
    let two = "#[test]\nfn a() {}\n\n    #[test]\nfn b() {}\n";
    s.stage("t.rs", two);
    std::fs::write(s.0.join("msg"), "first").expect("write");
    assert_ok(&check(&["--index", "msg"]));
    git(&["commit", "-q", "-m", "first"]);
    assert_ok(&check(&["--commits", "HEAD"]));
    // renamed, then moved to another file: none taken away
    s.stage("t.rs", "#[test]\nfn a2() {}\n\n    #[test]\nfn b() {}\n");
    commit("Renamed", None);
    s.stage("t.rs", "#[test]\nfn a2() {}\n");
    s.stage("u.rs", "    #[test]\nfn b() {}\n");
    commit("Moved", None);
    // one taken away: with its reason, then without, in prose, empty
    s.stage("u.rs", "fn b() {}\n");
    commit("Gone\n\nTest-Removed: b is held by c now\n", None);
    let why = "does not say why";
    s.stage("t.rs", "fn a2() {}\n");
    commit("Gone", Some(why));
    s.stage("t.rs", "#[test]\nfn a3() {}\n");
    commit("Back", None);
    s.stage("t.rs", "");
    commit(
        "Gone\n\nThis is a Test-Removed: in prose, which\nis not one.\n",
        Some(why),
    );
    s.stage("t.rs", "#[test]\nfn a4() {}\n");
    commit("Back", None);
    // a deleted file takes its tests with it
    assert_ok(&s.git(&["rm", "-q", "t.rs"]));
    commit("Gone\n\nTest-Removed:\n", Some(why));
    // a test in a text that is not Rust is none (a document's example)
    s.stage("notes.md", "#[test]\nfn shown() {}\n");
    commit("Notes", None);
    s.stage("notes.md", "");
    commit("Notes gone", None);
    // a user's color.diff=always does not hide one
    s.stage("v.rs", "#[test]\nfn v() {}\n");
    commit("V", None);
    s.stage("v.rs", "");
    assert_ok(&s.git(&["config", "color.diff", "always"]));
    commit("V gone", Some(why));
}

/// A change of a golden file is a commit of its own, with its reason.
#[test]
fn golden_files_change_alone_and_with_a_reason() {
    let s = Scratch::new("golden");
    let user_email_noreply = format!("user.email={}", noreply("x"));
    let git = |args: &[&str]| {
        let id = [
            "-c",
            "user.name=x",
            "-c",
            user_email_noreply.as_str(),
            "-c",
            "core.hooksPath=/dev/null",
        ];
        let o = s.git(&[&id, args].concat());
        assert_ok(&o);
        String::from_utf8(o.stdout)
            .expect("utf-8")
            .trim()
            .to_owned()
    };
    let check = |args: &[&str]| {
        s.cmd("sh")
            .arg("scripts/check-golden")
            .args(args)
            .output()
            .expect("spawn")
    };
    let (golden, code) = ("tests/golden/a b.frame", "code");
    std::fs::create_dir_all(s.0.join("tests/golden")).expect("mkdir");
    let why = "Panel: wider\n\nGolden-Change: the column is wider\n";
    // The index as it is: what the commit hook sees; then the commit, as the push hook sees it.
    let commit = |message: &str, wrong: Option<&str>| {
        std::fs::write(s.0.join("msg"), message).expect("write");
        let before = git(&["rev-parse", "HEAD"]);
        let index = check(&["--index", "msg"]);
        git(&["commit", "-q", "-F", "msg"]);
        let pushed = check(&["--commits", &format!("{before}..HEAD")]);
        for o in [index, pushed] {
            match wrong {
                Some(w) => assert_fails_with(&o, w),
                None => assert_ok(&o),
            }
        }
    };
    s.stage(golden, "1");
    s.stage(code, "1");
    std::fs::write(s.0.join("msg"), "new").expect("write");
    assert_ok(&check(&["--index", "msg"]));
    git(&["commit", "-q", "-m", "new"]);
    let start = git(&["rev-parse", "HEAD"]);
    assert_ok(&check(&["--commits", "HEAD"]));

    s.stage(golden, "2");
    commit(why, None);
    // Another new one with code is no change of what was right.
    s.stage("tests/golden/new.frame", "1");
    s.stage(code, "2");
    commit("More", None);
    let good = git(&["rev-parse", "HEAD"]);

    let (two, reason) = ("two commits", "does not say why");
    s.stage(golden, "3");
    s.stage(code, "3");
    commit(why, Some(two));
    s.stage(golden, "4");
    commit(
        "Panel\n\nThis is a Golden-Change: in prose, which\nis not one.\n",
        Some(reason),
    );
    s.stage(golden, "5");
    commit("Panel\n\nGolden-Change:\n", Some(reason));
    git(&["mv", golden, "tests/golden/moved.frame"]);
    commit("Moved", Some(reason));
    git(&["rm", "-q", "tests/golden/moved.frame"]);
    commit("Gone", Some(reason));
    s.stage(code, "6");
    commit("Fine", None);
    // Neither the last nor the first of those that are pushed.
    assert_fails_with(&check(&["--commits", &format!("{good}..HEAD")]), two);
    assert_ok(&check(&["--commits", &format!("{start}..{good}")]));

    // Amended until it has both: only the push can tell.
    git(&["reset", "-q", "--hard", &good]);
    s.stage(golden, "7");
    commit(why, None);
    s.stage(code, "7");
    git(&["commit", "-q", "--amend", "--no-edit"]);
    assert_fails_with(&check(&["--commits", &format!("{good}..HEAD")]), two);
    assert_eq!(check(&[]).status.code(), Some(2));
    // No commits is no answer.
    for bad in [&["--commits"][..], &["--commits", "no-such-thing"]] {
        assert!(!check(bad).status.success(), "{bad:?}");
    }

    // A merge brings in what the other side has rightly done, golden and code in commits of their own.
    git(&["reset", "-q", "--hard", &good]);
    git(&["checkout", "-q", "-b", "side"]);
    s.stage(golden, "8");
    commit(why, None);
    s.stage(code, "8");
    commit("Code", None);
    git(&["checkout", "-q", "-"]);
    s.stage("else", "1");
    commit("Else", None);
    git(&["merge", "-q", "--no-commit", "--no-ff", "side"]);
    std::fs::write(s.0.join("msg"), "Merge").expect("write");
    assert_ok(&check(&["--index", "msg"]));
    git(&["commit", "-q", "-m", "Merge"]);
    assert_ok(&check(&["--commits", &format!("{good}..HEAD")]));
    // What the merge settles itself still needs a reason, but cannot be two commits.
    s.stage(golden, "9");
    s.stage(code, "9");
    git(&["commit", "-q", "--amend", "-m", "Merge"]);
    let last = ["--commits", "-1", "HEAD"];
    assert_fails_with(&check(&last), reason);
    git(&["commit", "-q", "--amend", "-m", why]);
    assert_ok(&check(&last));

    // Any crate's, and after a line that looks like the end of the message.
    git(&["reset", "-q", "--hard", &good]);
    std::fs::create_dir_all(s.0.join("crates/x/tests/golden")).expect("mkdir");
    s.stage("crates/x/tests/golden/b", "1");
    commit("New", None);
    s.stage("crates/x/tests/golden/b", "2");
    commit("Other", Some(reason));
    s.stage("crates/x/tests/golden/b", "3");
    commit("Other\n\n---\n\nGolden-Change: so\n", None);

    // What no remote has is still new: it may be changed with its code, and a commit that has both may be amended.
    git(&["reset", "-q", "--hard", &good]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    s.stage("tests/golden/later.frame", "1");
    s.stage(code, "10");
    commit("Later", None);
    s.stage("tests/golden/later.frame", "2");
    s.stage(code, "11");
    commit("Later still", None);
    s.stage(golden, "10");
    commit("No reason", Some(reason));
}

/// Presses that do not say what must be on the screen first, by file: a file's own calls of send-keys and paste-buffer, in an argv or in a longer
/// string, and the calls of the helpers that it had for them. It only goes down (audit of 2026-12-21, R7: a key sent before the screen was ready
/// was the commonest bug of the tests, seen on slow machines only). A new helper is one call more, in any file. What it does not see: one press
/// that waits now and another, new, that does not; and the shell checks of nix/tmux.
const BLIND_PRESSES: [(&str, &[&str], usize); 13] = [
    ("crates/daneel-client/src/line.rs", &["keys("], 4),
    ("tests/bar.rs", &["key(", "keys(", "press(", "click("], 49),
    ("tests/newpopup.rs", &["l.send(", "p.send(", "key("], 18),
    ("tests/open.rs", &["press(", "key(", "filtered("], 56),
    ("tests/panel.rs", &["key(", "press(", "click("], 106),
    ("tests/settings.rs", &["p.send(", "p.text("], 88),
    ("crates/daneel-engine/tests/payload.rs", &[], 1),
    ("crates/daneel-lab/src/bin/daneel-lab.rs", &[], 3),
    ("crates/daneel-lab/src/lib.rs", &[], 1),
    ("tests/terminal.rs", &[], 12),
    ("tests/threads.rs", &[], 1),
    ("tests/tmux_facts.rs", &[], 2),
    ("tests/view.rs", &[], 2),
];

/// In parts, so that this file has none. The second, tmux's short name, only below tests/: elsewhere it is a word of something else.
const CALLS: [&str; 3] = [
    concat!("sen", "d-keys"),
    concat!("\"se", "nd\""),
    concat!("paste", "-buffer"),
];

/// The calls of `name` (with its bracket) in a line: not where it is made, nor another name that ends in it.
fn calls_of(name: &str, line: &str) -> usize {
    let call = |&(at, _): &(usize, &str)| {
        let before = line[..at].chars().next_back();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !line[..at].ends_with("fn ")
    };
    line.match_indices(name).filter(call).count()
}

/// How many of them a file has. Of a crate's src/ only its tests, but all of the lab's.
fn presses(file: &str, helpers: &[&str], text: &str) -> usize {
    let product = file.contains("/src/") && !file.starts_with("crates/daneel-lab/");
    let from = text.find("\n#[cfg(test)]\n").filter(|_| product);
    let text = if product {
        from.and_then(|i| text.get(i..)).unwrap_or("")
    } else {
        text
    };
    let code = || text.lines().filter(|l| !l.trim_start().starts_with("//"));
    let n: usize = code()
        .map(|l| {
            let here = |c: &&&str| file.starts_with("tests/") || !c.starts_with('"');
            let own: usize = CALLS
                .iter()
                .filter(here)
                .map(|c| l.matches(c).count())
                .sum();
            own + helpers.iter().map(|h| calls_of(h, l)).sum::<usize>()
        })
        .sum();
    if !file.starts_with("tests/") {
        return n;
    }
    n - daneels_verbs(&code().collect::<Vec<_>>().join("\n"))
}

/// The short name's matches that are daneel's own verb: the word after `group` or `select`, on its line or the next.
fn daneels_verbs(code: &str) -> usize {
    let ours = |&(at, _): &(usize, &str)| {
        let before = code[..at].trim_end();
        ["\"group\",", "\"select\","]
            .iter()
            .any(|w| before.ends_with(w))
    };
    code.match_indices(CALLS[1]).filter(ours).count()
}

/// What is wrong with a file's number of them, if anything.
fn blind(file: &str, text: &str) -> Option<String> {
    let (helpers, allowed) = BLIND_PRESSES
        .iter()
        .find(|b| b.0 == file)
        .map_or((&[][..], 0), |b| (b.1, b.2));
    let n = presses(file, helpers, text);
    match n.cmp(&allowed) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(format!(
            "{file}: {n} presses, {allowed} allowed: a new one says what must be on the screen first, Server::press_when"
        )),
        std::cmp::Ordering::Less => Some(format!(
            "{file}: only {n} left: write that into BLIND_PRESSES"
        )),
    }
}

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for f in std::fs::read_dir(dir).expect("a directory") {
        let f = f.expect("a file").path();
        if f.is_dir() {
            rust_files(&f, out);
        } else if f.extension().is_some_and(|e| e == "rs") {
            out.push(f);
        }
    }
}

#[test]
fn a_new_key_press_names_its_screen() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rust_files(&root.join("tests"), &mut files);
    rust_files(&root.join("crates"), &mut files);
    let mut wrong = Vec::new();
    let mut found = 0;
    for f in &files {
        let name = f
            .strip_prefix(&root)
            .expect("under the root")
            .to_str()
            .expect("a name");
        found += usize::from(BLIND_PRESSES.iter().any(|b| b.0 == name));
        wrong.extend(blind(name, &std::fs::read_to_string(f).expect("read")));
    }
    assert_eq!(
        found,
        BLIND_PRESSES.len(),
        "a file of BLIND_PRESSES is gone"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// tmux's short name is told from daneel's verb, which is the second word of `group` and `select`.
#[test]
fn daneels_verb_is_no_key_press() {
    let n = |text: &str| presses("tests/support/new.rs", &[], text);
    let word = CALLS[1];
    assert_eq!(n(&format!(r#"s.ok(&[{word}, "-t", p, "x"]);"#)), 1);
    assert_eq!(n(&format!(r#"d.run(&["group", {word}, "web"]);"#)), 0);
    assert_eq!(n(&format!(r#"d.run(&["select", {word}, c, s]);"#)), 0);
    // as rustfmt lays a long one out
    let long = format!("d.run(&[\n    \"group\",\n    {word},\n    name,\n]);");
    assert_eq!(n(&long), 0);
    // one of each on a line: the key press still counts
    let both = format!(r#"d.run(&["group", {word}]); s.ok(&[{word}, k]);"#);
    assert_eq!(n(&both), 1);
}

/// It can fail: a file with none, each spelling, one more and one less, a helper's call.
#[test]
fn the_count_of_key_presses_sees_them() {
    for c in CALLS {
        let press = format!("s.ok(&[{c}, k]);");
        assert!(
            blind("tests/support/new.rs", &press).is_some_and(|w| w.contains("press_when")),
            "{c}"
        );
    }
    // the first is a crate's, whose tests alone count
    let (file, helpers, n) = BLIND_PRESSES[1];
    assert_eq!(presses("crates/x/src/lib.rs", &[], &CALLS[0].repeat(2)), 0);
    for module in ["mod tests", "pub(crate) mod tests", "mod other_tests"] {
        let tests = format!("{}\n#[cfg(test)]\n{module} {{\n{}\n}}", CALLS[0], CALLS[0]);
        assert_eq!(presses("crates/x/src/lib.rs", &[], &tests), 1, "{module}");
    }
    let press = format!("s.ok(&[{}, k]);\n", CALLS[0]);
    let call = format!("    p.{}&[k]);\n", helpers[0]);
    assert_eq!(blind(file, &press.repeat(n)), None);
    assert!(blind(file, &press.repeat(n - 1)).is_some_and(|w| w.contains("only")));
    assert!(blind(file, &(press.repeat(n) + &call)).is_some_and(|w| w.contains("allowed")));
    assert_eq!(
        calls_of("key(", "let key = |k| 1; fn key(k) monkey(a) // no"),
        0
    );
    assert_eq!(calls_of("key(", "key(a); d.key(b); (key(c))"), 3);
}

/// Interface translation, landing 2: a person's surface says what to do from the table (`Error::says`), in the person's language. The
/// English-only spellings (`human`, its field) stay in the CLI, which prints English, and in core's error.rs, which defines them; and where
/// only the CLI reaches, each listed with its count and why.
const HUMAN_SPELLINGS: [&str; 4] = [".human(", ".human =", "human: Some(", "Error::human("];

const HUMAN_ALLOWED: [(&str, usize, &str); 1] = [(
    "crates/daneel-core/src/detect.rs",
    2,
    "detect::write is `daneel init --detect --write` only: its words name the command line",
)];

/// How many English-only spellings a file has outside its tests (a crate's tests/, and a src file after its `#[cfg(test)]`); what is wrong
/// with that, if anything.
fn english_only(file: &str, text: &str) -> Option<String> {
    if file.starts_with("crates/daneel-cli/")
        || file == "crates/daneel-core/src/error.rs"
        || file.contains("/tests/")
    {
        return None;
    }
    // a test module ends the product code, whatever its visibility; a single #[cfg(test)] item does not (audit: fix.rs had one at line 31)
    let product = text
        .match_indices("\n#[cfg(test)]\n")
        .find(|(i, m)| {
            let next = text[i + m.len()..].lines().next().unwrap_or("");
            next.starts_with("mod ")
                || next.starts_with("pub mod ")
                || next.starts_with("pub(crate) mod ")
        })
        .map_or(text, |(i, _)| &text[..i]);
    let n: usize = product
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .map(|l| {
            HUMAN_SPELLINGS
                .iter()
                .map(|s| l.matches(s).count())
                .sum::<usize>()
        })
        .sum();
    let allowed = HUMAN_ALLOWED
        .iter()
        .find(|a| a.0 == file)
        .map_or(0, |a| a.1);
    match n.cmp(&allowed) {
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(format!(
            "{file}: {n} English-only `human`s, {allowed} allowed: a drawn surface's words are Error::says, with a text of daneel_i18n::errors"
        )),
        std::cmp::Ordering::Less => Some(format!(
            "{file}: only {n} left: write that into HUMAN_ALLOWED"
        )),
    }
}

#[test]
fn what_to_do_is_said_from_the_table() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    rust_files(&root.join("crates"), &mut files);
    let mut wrong = Vec::new();
    let mut found = 0;
    for f in &files {
        let name = f
            .strip_prefix(&root)
            .expect("under the root")
            .to_str()
            .expect("a name");
        found += usize::from(HUMAN_ALLOWED.iter().any(|a| a.0 == name));
        wrong.extend(english_only(
            name,
            &std::fs::read_to_string(f).expect("read"),
        ));
    }
    assert_eq!(
        found,
        HUMAN_ALLOWED.len(),
        "a file of HUMAN_ALLOWED is gone"
    );
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// It can fail: each spelling in a product file, one too many and one too few where some are allowed; not in tests, the CLI, error.rs or a
/// comment.
#[test]
fn the_english_only_guard_sees_each_spelling() {
    let lines = [
        "    .human(\"start tmux\")",
        "    e.human = Some(x);",
        "    Error { human: Some(x), ..e }",
        "    Error::human(e, \"x\")",
    ];
    for (l, s) in lines.iter().zip(HUMAN_SPELLINGS) {
        assert!(l.contains(s), "{l}");
        assert!(
            english_only("crates/daneel-tui/src/x.rs", l)
                .is_some_and(|w| w.contains("Error::says")),
            "{l}"
        );
        let tested = format!("fn a() {{}}\n#[cfg(test)]\nmod tests {{\n{l}\n}}");
        assert_eq!(
            english_only("crates/daneel-tui/src/x.rs", &tested),
            None,
            "{l}"
        );
        assert_eq!(english_only("crates/daneel-tui/tests/x.rs", l), None);
        assert_eq!(english_only("crates/daneel-cli/src/main.rs", l), None);
        assert_eq!(english_only("crates/daneel-core/src/error.rs", l), None);
    }
    assert_eq!(english_only("crates/x/src/a.rs", "// .human(\"y\")"), None);
    let visible = format!(
        "fn a() {{}}\n#[cfg(test)]\npub(crate) mod tests {{\n{}\n}}",
        lines[0]
    );
    assert_eq!(english_only("crates/daneel-tui/src/x.rs", &visible), None);
    // a single test item before product code hides nothing after it
    let item = format!(
        "#[cfg(test)]\nfn helper() {{}}\n\nfn b() {{\n{}\n}}",
        lines[0]
    );
    assert!(english_only("crates/daneel-tui/src/x.rs", &format!("\n{item}")).is_some());
    assert_eq!(english_only("crates/x/src/a.rs", "e.says(&T, &[])"), None);
    let (file, n, _) = HUMAN_ALLOWED[0];
    let one = format!("{}\n", lines[0]);
    assert_eq!(english_only(file, &one.repeat(n)), None);
    assert!(english_only(file, &one.repeat(n + 1)).is_some_and(|w| w.contains("allowed")));
    assert!(english_only(file, &one.repeat(n - 1)).is_some_and(|w| w.contains("only")));
}

/// The function names of a Rust source's `#[ignore]` tests: the first `fn` after each such attribute.
fn ignored_in(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut armed = false;
    for line in src.lines() {
        let l = line.trim_start();
        if l.starts_with("#[ignore") {
            armed = true;
        } else if armed && let Some(i) = l.find("fn ") {
            let name: String = l[i + 3..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            out.push(name);
            armed = false;
        }
    }
    out
}

/// nix/measure-checks.txt, the outputs of `.#measure`: one name a line, `#` comments.
fn measures(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// What has no runner in `list` (tests/runners.txt), and the lines of `list` for what is gone or that name no known runner (`exists` for
/// a script's path, `is_test` for the NAME of `test NAME`).
fn unrun(
    found: &[String],
    list: &str,
    exists: impl Fn(&str) -> bool,
    is_test: impl Fn(&str) -> bool,
) -> (Vec<String>, Vec<String>) {
    let mut named = Vec::new();
    let mut stale = Vec::new();
    for l in list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let words: Vec<&str> = l.split_whitespace().collect();
        let what = words[0];
        let known = match words[1..] {
            [] => continue,
            ["night" | "night-weekly" | "by-hand"] => true,
            ["test", name] => is_test(name),
            _ => false,
        };
        let here = match what.strip_prefix("script:") {
            Some(path) => exists(path),
            None => found.iter().any(|f| f == what),
        };
        if known && here {
            named.push(what);
        } else {
            stale.push(l.to_owned());
        }
    }
    let missing = found
        .iter()
        .filter(|f| !named.contains(&f.as_str()))
        .cloned()
        .collect();
    (missing, stale)
}

/// The Rust sources under `dir` (symlinks not followed: a loop would never end).
fn sources_under(dir: &std::path::Path, out: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).expect("read_dir") {
        let e = e.expect("entry");
        let kind = e.file_type().expect("file type");
        let p = e.path();
        if kind.is_dir() {
            sources_under(&p, out);
        } else if kind.is_file() && p.extension().is_some_and(|x| x == "rs") {
            out.push(std::fs::read_to_string(&p).expect("read"));
        }
    }
}

/// A measurement the gate does not run is run by someone, named in tests/runners.txt: an #[ignore] test, a .#measure output, a long
/// check (the mining of 2026-12-23 found three that nothing ran).
#[test]
fn every_measurement_has_a_runner() {
    let repo = PathBuf::from(REPO);
    let mut sources = Vec::new();
    for dir in ["crates", "tests"] {
        sources_under(&repo.join(dir), &mut sources);
    }
    let mut found: Vec<String> = sources
        .iter()
        .flat_map(|s| ignored_in(s))
        .map(|n| format!("test:{n}"))
        .collect();
    let list = std::fs::read_to_string(repo.join("nix/measure-checks.txt"))
        .expect("nix/measure-checks.txt");
    found.extend(measures(&list).into_iter().map(|m| format!("measure:{m}")));
    let runners =
        std::fs::read_to_string(repo.join("tests/runners.txt")).expect("tests/runners.txt");
    let is_test = |name: &str| {
        let f = format!("fn {name}(");
        sources.iter().any(|s| s.contains(&f))
    };
    let (missing, stale) = unrun(&found, &runners, |p| repo.join(p).is_file(), is_test);
    assert!(
        missing.is_empty(),
        "no runner in tests/runners.txt for: {missing:?}"
    );
    assert!(
        stale.is_empty(),
        "tests/runners.txt: gone, or no known runner: {stale:?}"
    );
}

#[test]
fn the_runner_list_sees_a_new_measurement_and_a_gone_one() {
    let src = "    #[test]\n    #[ignore = \"a measurement\"]\n    fn new_one() {}\n#[test]\nfn plain() {}\n";
    assert_eq!(ignored_in(src), ["new_one"]);
    assert_eq!(measures("# names\na-b\n\n  c\n"), ["a-b", "c"]);
    let found = ["test:new_one".to_owned(), "measure:c".to_owned()];
    let (missing, stale) = unrun(
        &found,
        "  # an indented comment\nmeasure:c night\ntest:gone night\nscript:no/such night\n",
        |_| false,
        |_| true,
    );
    assert_eq!(missing, ["test:new_one"]);
    assert_eq!(stale, ["test:gone night", "script:no/such night"]);
    // a line that names no runner is none; one that names an unknown runner, or a test that is not there, is refused
    let (missing, _) = unrun(
        &found,
        "test:new_one\nmeasure:c night\n",
        |_| true,
        |_| true,
    );
    assert_eq!(missing, ["test:new_one"]);
    let (missing, stale) = unrun(
        &found,
        "test:new_one nightly\nmeasure:c test no_such\n",
        |_| true,
        |n| n != "no_such",
    );
    assert_eq!(missing, ["test:new_one", "measure:c"]);
    assert_eq!(stale, ["test:new_one nightly", "measure:c test no_such"]);
}

/// A flake evaluated by a plain path copies the whole working tree into the store, `target/` and ignored worktrees too: 21 GB a copy, 25 of them
/// on 2026-12-24 filled the disk to 0 bytes. git+file:// or `.#…` copy what git holds only. What is wrong with a file's text, if anything.
fn flake_by_path(file: &str, text: &str) -> Option<String> {
    let bad: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| {
            let l = l.replace(' ', "");
            l.contains("getFlake(toString")
                || l.contains("getFlake\"path:")
                || l.contains("getFlake./")
                || l.contains("getFlake(./")
                || l.contains("\"path:/")
                || l.contains("\"path:.")
                || l.contains("\"path:$")
        })
        .map(|(i, _)| i + 1)
        .collect();
    (!bad.is_empty())
        .then(|| format!("{file}: lines {bad:?} name a flake by a path: use git+file://… or .#…"))
}

/// Every file under `dir`, recursively; nothing when it is missing (the gate's copy of the source has no nix/).
fn files_under(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The files read walking the folders, not `git ls-files`: the gate's sandbox has no .git (and its copy holds only what git tracks).
#[test]
fn no_script_evaluates_a_flake_by_its_path() {
    let mut files = vec![std::path::PathBuf::from(format!("{REPO}/flake.nix"))];
    for d in ["scripts", "lab", ".githooks", "nix", "agent"] {
        files_under(&std::path::Path::new(REPO).join(d), &mut files);
    }
    assert!(files.len() > 10, "the walk found almost nothing: {files:?}");
    let mut wrong = Vec::new();
    for f in &files {
        let name = f.to_string_lossy();
        if name.ends_with(".patch") || name.ends_with(".txt") || name.ends_with(".json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(f) else {
            continue;
        };
        wrong.extend(flake_by_path(&name, &text));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_flake_path_guard_sees_each_spelling() {
    for bad in [
        "let f = builtins.getFlake (toString ./.); in f",
        "builtins.getFlake \"path:/srv/x/daneel\"",
        "builtins.getFlake ./.",
        "nix build \"path:$PWD#x\"",
        "nix build \"path:.#x\"",
    ] {
        assert!(flake_by_path("x.sh", bad).is_some(), "not seen: {bad}");
    }
    for good in [
        "builtins.getFlake \"git+file://$wt\"",
        "nix build .#checks.x86_64-linux.versions",
        "an absolute path: /x",
        "PATH=$out/bin:$PATH",
    ] {
        assert!(
            flake_by_path("x.sh", good).is_none(),
            "taken for one: {good}"
        );
    }
}

/// What starts a bare agent program in test code: the developer's PATH has the real claude, and a lab pane ran it once (snapshot2's first
/// run). A test runs a fake by its absolute path (daneel_lab::fake_agent, Hosts::as_agent) or a path that cannot exist. Comment lines are
/// left out. The words are put together here, so that this file does not hold what it looks for.
fn bare_agent_spawns(text: &str) -> Vec<String> {
    let mut spawns = Vec::new();
    for p in ["claude", "opencode"].map(|w| w.to_owned()) {
        for form in [
            "Command::new(\"{}\")",
            "\"exec {} ",
            "\"exec {}\"",
            "\"{} -",
            "\"{};",
            "'{} -",
            "'{};",
            "'{}'",
            "; {} ",
            "; {}'",
            "; {}\"",
            "-c '{} ",
            "-c '{}'",
            "-c \"{} ",
            "-c \"{};",
        ] {
            spawns.push(form.replace("{}", &p));
        }
    }
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| spawns.iter().any(|s| l.contains(s.as_str())))
        .map(str::to_owned)
        .collect()
}

/// No test starts a bare claude or opencode (audit of believe: a lab pane could have found the real one). Negative: each form is found;
/// a path, a comment and a word in a longer text are not.
#[test]
fn no_test_starts_a_bare_agent() {
    let repo = PathBuf::from(REPO);
    let mut found = Vec::new();
    let mut dirs = vec![repo.join("tests"), repo.join("crates/daneel-lab/src")];
    for e in std::fs::read_dir(repo.join("crates")).expect("crates") {
        let t = e.expect("entry").path().join("tests");
        if t.is_dir() {
            dirs.push(t);
        }
    }
    for d in dirs {
        let mut sources = Vec::new();
        sources_under(&d, &mut sources);
        for s in sources {
            found.extend(bare_agent_spawns(&s));
        }
    }
    assert!(found.is_empty(), "a bare agent program started: {found:#?}");
    let c = ["cla", "ude"].concat();
    for bad in [
        format!("Command::new(\"{c}\")"),
        format!("s.ok(&[\"new-window\", \"exec {c} --resume x\"]);"),
        format!("\"sh -c '{c}; exec sh'\""),
        format!("\"{c} -p hi\""),
        format!("\"true; {c}\""),
    ] {
        assert_eq!(bare_agent_spawns(&bad).len(), 1, "{bad}");
    }
    for fine in [
        format!("\"/nonexistent/{c} --resume x\""),
        format!("// sh -c '{c}; exec sh'"),
        format!("t.contains(\"host-a 0 {c} asks\")"),
        format!("\"command\":\"{c}\""),
        format!("until(\"{c} ran\", ms(5000)"),
        format!("\"sh -c '{c}=1; exec sleep 1000'\""),
    ] {
        assert!(bare_agent_spawns(&fine).is_empty(), "{fine}");
    }
}

/// The words the ask inbox's code has no reason to name: a program it would start, tmux, the transport that reaches other machines, the
/// functions that act on panes, and anything that pastes or sends (tmux's short names too: send, pasteb, loadb, setb). The words are put
/// together here, so that this file does not hold what it looks for. Every line counts, comments too: the inbox's files do not name them.
fn pane_words() -> [String; 8] {
    [
        ["Comm", "and"].concat(),
        ["tm", "ux"].concat(),
        ["daneel_", "transport"].concat(),
        ["ow", "n::"].concat(),
        ["pas", "te"].concat(),
        ["se", "nd"].concat(),
        ["lo", "adb"].concat(),
        ["se", "tb"].concat(),
    ]
}

/// The lines of `text` that name one of `pane_words`.
fn pane_writes(text: &str) -> Vec<String> {
    let words = pane_words();
    text.lines()
        .filter(|l| words.iter().any(|w| l.contains(w.as_str())))
        .map(str::to_owned)
        .collect()
}

/// The body of `fn NAME(` (or `pub fn`, `pub(crate) fn`) at the start of a line in `text`, to its first closing brace at the start of a line
/// that ends the line or the file; empty when there is none.
fn fn_body<'t>(text: &'t str, name: &str) -> &'t str {
    // at the start of the file, or of a line
    let Some(at) = ["", "pub ", "pub(crate) "].iter().find_map(|v| {
        let head = format!("{v}fn {name}(");
        if text.starts_with(&head) {
            Some(0)
        } else {
            text.find(&format!("\n{head}")).map(|i| i + 1)
        }
    }) else {
        return "";
    };
    let rest = &text[at..];
    let mut from = 0;
    while let Some(i) = rest[from..].find("\n}") {
        let end = from + i + 2;
        if matches!(rest.as_bytes().get(end), None | Some(b'\n')) {
            return &rest[..end];
        }
        from = end;
    }
    ""
}

/// Whether what follows `body`, a slice of `text`, begins another item: its next line that is not blank starts with a comment, an
/// attribute, `fn`, `pub`, `impl`, another item's word or a module's `}`, or the file ends. A body cut early (a `}` at the start of a line
/// inside a string literal) is followed by the rest of that body instead.
fn next_is_an_item(text: &str, body: &str) -> bool {
    let end = body.as_ptr() as usize - text.as_ptr() as usize + body.len();
    let Some(line) = text[end..].lines().skip(1).find(|l| !l.trim().is_empty()) else {
        return true;
    };
    let l = line.trim_start();
    [
        "///", "//", "#[", "fn ", "pub", "impl", "}", "const ", "static ", "struct ", "enum ",
        "use ", "mod ", "type ",
    ]
    .iter()
    .any(|w| l.starts_with(w))
}

/// What the service's read of the output counts may hold: the one `list-panes`, by one local call, and nothing that writes into a pane.
fn reads_only(body: &str) -> Result<(), String> {
    let call = ["local_", "tm", "ux"].concat();
    let writes = [
        ["pas", "te"].concat(),
        ["se", "nd"].concat(),
        ["lo", "adb"].concat(),
        ["se", "tb"].concat(),
        ["lo", "ad-buffer"].concat(),
        ["se", "t-buffer"].concat(),
    ];
    if !body.contains("list-panes") {
        return Err("no list-panes".to_owned());
    }
    let calls = body.matches(call.as_str()).count();
    if calls != 1 {
        return Err(format!("{calls} local calls"));
    }
    match writes.iter().find(|w| body.contains(w.as_str())) {
        Some(w) => Err(format!("names {w}")),
        None => Ok(()),
    }
}

/// The ask inbox only watches (the hard limit of the feature): no agent answers another's prompt through it. Its own file names nothing
/// that would act on a pane, and neither do the service's `keep_asks` nor the CLI's `asks` and `wait`; nor the review's path: the service's
/// `review_in` and `review_now`, the CLI's `review` (a review is kept in the inbox's memory and file, and reaches no pane). Negative: each
/// word is found, the short names and a call by another name too; a word that only looks alike is not; a function's body ends at its own
/// brace; a review body that acts on a pane is found. The private asks' path too: private.rs whole, the service's `asks_in`, `withheld`,
/// `place`, `private_in`, `save_marks`, `private_now`, `private_ask`, `private_list_now`, `private_forget_now`, `views` and `save_asks`, the CLI's `private`, `private_pane`, `private_list`, `private_forget` and `private_tab` (its tab read and its toast let through
/// by name); a mark is kept in the inbox's memory and its own file. A mark body that acts on a pane is found, in `private_tab` too. And
/// `daneel wait state`: pane_wait.rs whole, the service's `pane_in` and `pane_now`, the CLI's `wait_state`.
#[test]
fn the_ask_inbox_only_watches() {
    let repo = PathBuf::from(REPO);
    let read = |f: &str| std::fs::read_to_string(repo.join(f)).expect(f);
    let inbox = read("crates/daneel-client/src/asks.rs");
    assert!(inbox.contains("pub fn wait("), "not the inbox's file");
    let service = read("crates/daneel-client/src/service.rs");
    let cli = read("crates/daneel-cli/src/main.rs");
    // the private asks' marks (private.rs), whole
    let private = read("crates/daneel-client/src/private.rs");
    assert!(
        private.contains("pub(crate) fn set("),
        "not the marks' file"
    );
    // `daneel wait state`'s logic (pane_wait.rs), whole
    let pane_wait = read("crates/daneel-client/src/pane_wait.rs");
    assert!(
        pane_wait.contains("pub fn step("),
        "not the pane wait's file"
    );
    let mut scanned = vec![
        ("asks.rs", inbox.as_str()),
        ("private.rs", private.as_str()),
        ("pane_wait.rs", pane_wait.as_str()),
    ];
    for (file, text, name) in [
        ("service.rs", &service, "keep_asks"),
        ("service.rs", &service, "asks_now"),
        ("main.rs", &cli, "asks"),
        ("main.rs", &cli, "wait"),
        ("service.rs", &service, "review_in"),
        ("service.rs", &service, "review_now"),
        ("main.rs", &cli, "review"),
        ("service.rs", &service, "asks_in"),
        ("service.rs", &service, "place"),
        ("service.rs", &service, "private_in"),
        ("service.rs", &service, "save_marks"),
        ("service.rs", &service, "private_now"),
        ("main.rs", &cli, "private"),
        ("main.rs", &cli, "private_pane"),
        ("main.rs", &cli, "private_list"),
        ("main.rs", &cli, "private_forget"),
        ("service.rs", &service, "private_ask"),
        ("service.rs", &service, "private_list_now"),
        ("service.rs", &service, "private_forget_now"),
        ("service.rs", &service, "views"),
        ("service.rs", &service, "save_asks"),
        ("service.rs", &service, "pane_in"),
        ("service.rs", &service, "pane_now"),
        ("main.rs", &cli, "wait_state"),
    ] {
        let body = fn_body(text, name);
        assert!(body.lines().count() > 5, "{file}: no fn {name}: {body:?}");
        assert!(
            next_is_an_item(text, body),
            "{file}: fn {name} cut early: {body}"
        );
        scanned.push((name, body));
    }
    // a short one: three lines
    let short = fn_body(&service, "withheld");
    assert!(
        short.starts_with("fn withheld(") && next_is_an_item(&service, short),
        "service.rs: fn withheld: {short:?}"
    );
    scanned.push(("withheld", short));
    // the CLI's `private @WINDOW` arm, as a function: it reads the tab (own::tab_pane, a display-message) and says the result to the client
    // (own::whose, own::tell: a toast, else tmux's message), and those three calls alone are let through; any other word is caught
    let tab = fn_body(&cli, "private_tab");
    assert!(
        tab.lines().count() > 5 && next_is_an_item(&cli, tab),
        "main.rs: fn private_tab: {tab:?}"
    );
    let let_through = |body: &str| {
        let mut b = body.to_owned();
        for allowed in [
            "daneel_client::own::tab_pane(",
            "daneel_client::own::whose(",
            "daneel_client::own::tell(",
        ] {
            b = b.replace(allowed, "");
        }
        b
    };
    let tab_scanned = let_through(tab);
    scanned.push(("private_tab", tab_scanned.as_str()));
    let planted = format!(
        "{tab}\n    daneel_client::own::{}to(&c, p, t);",
        ["pas", "te_"].concat()
    );
    assert_eq!(pane_writes(&let_through(&planted)).len(), 1, "{planted}");
    let found: Vec<String> = scanned
        .iter()
        .flat_map(|(what, text)| {
            pane_writes(text)
                .into_iter()
                .map(move |l| format!("{what}: {l}"))
        })
        .collect();
    assert!(
        found.is_empty(),
        "the ask inbox names what acts on a pane: {found:#?}"
    );
    let q = |w: &str| format!("\"{w}\"");
    for bad in [
        format!(
            "args.extend([\"{}\", \"-t\", p]);",
            ["sen", "d-keys"].concat()
        ),
        format!("crate::own::{}to(c, p, text);", ["pas", "te_"].concat()),
        format!("{}(c, p, text);", ["pas", "te_to"].concat()),
        format!("run(&[{}, p]);", q(&["pas", "teb"].concat())),
        format!("run(&[{}, p, \"y\"]);", q(&["se", "nd"].concat())),
        format!("run(&[{}, f]);", q(&["lo", "adb"].concat())),
        format!("run(&[{}, t]);", q(&["se", "tb"].concat())),
        format!("std::process::{}::new(\"x\")", ["Comm", "and"].concat()),
        format!(
            "{}::local_{}(c, &a, d)",
            ["daneel_", "transport"].concat(),
            ["tm", "ux"].concat()
        ),
        format!("// a comment that names {}", ["tm", "ux"].concat()),
    ] {
        assert_eq!(pane_writes(&bad).len(), 1, "{bad}");
    }
    // a review path that would hand its text to a pane is caught, by its own function's body
    let review = format!(
        "fn review_in(\n    x,\n) {{\n    let t = text;\n    crate::{}::{}to(c, p, t);\n    \"ok\"\n}}\n\nfn after() {{}}\n",
        ["ow", "n"].concat(),
        ["pas", "te_"].concat()
    );
    let body = fn_body(&review, "review_in");
    assert!(next_is_an_item(&review, body));
    assert_eq!(pane_writes(body).len(), 1, "{body}");
    // and a mark's path that would type into the marked pane
    let mark = format!(
        "fn private_in(\n    x,\n) {{\n    run(&[\"{}\", p, \"y\"]);\n    \"ok on\"\n}}\n\nfn after() {{}}\n",
        ["sen", "d-keys"].concat()
    );
    let body = fn_body(&mark, "private_in");
    assert!(next_is_an_item(&mark, body));
    assert_eq!(pane_writes(body).len(), 1, "{body}");
    for fine in [
        "let sent = 3;",
        "// the commands of a tmp file",
        "a.seen = true;",
    ] {
        assert!(pane_writes(fine).is_empty(), "{fine}");
    }
    let text =
        "fn other() {\n}\n\nfn keep_asks(\n    x,\n) {\n    a;\n}\n\nfn after() {\n    b;\n}\n";
    assert_eq!(
        fn_body(text, "keep_asks"),
        "fn keep_asks(\n    x,\n) {\n    a;\n}"
    );
    assert_eq!(fn_body(text, "missing"), "");
    // pub fn too; a brace that does not end its line is not the end; the end of the file ends it
    let text = "pub fn asks_now(\n    x,\n) {\n}),\n    a;\n}";
    assert_eq!(fn_body(text, "asks_now"), text);
    assert!(next_is_an_item(text, fn_body(text, "asks_now")));
    let text = "pub(crate) fn y() {\n    b;\n}\n\nfn z() {}\n";
    assert_eq!(fn_body(text, "y"), "pub(crate) fn y() {\n    b;\n}");
    assert!(next_is_an_item(text, fn_body(text, "y")));
    // a `}` at the start of a line inside a string literal cuts the body early: what follows is no item
    let text = "fn keep_asks() {\n    let s = \"a\n}\nmore text\";\n    b;\n}\n\nfn after() {}\n";
    let cut = fn_body(text, "keep_asks");
    assert_eq!(cut, "fn keep_asks() {\n    let s = \"a\n}");
    assert!(!next_is_an_item(text, cut));
    // the service's one read: list-panes by one local call, writing nothing
    let read = fn_body(&service, "output_counts");
    assert!(
        next_is_an_item(&service, read),
        "output_counts cut early: {read}"
    );
    assert_eq!(reads_only(read), Ok(()), "{read}");
    let call = ["local_", "tm", "ux"].concat();
    let ok = format!("fn r() {{\n    {call}(c, &[\"list-panes\", \"-a\"], d)\n}}");
    assert_eq!(reads_only(&ok), Ok(()));
    for bad in [
        ok.replace("list-panes", "list-windows"),
        format!("{ok}\n{call}(c, &[\"x\"], d)"),
        ok.replace("\"-a\"", &format!("\"{}\"", ["sen", "d-keys"].concat())),
        ok.replace("\"-a\"", &format!("\"{}\"", ["lo", "ad-buffer"].concat())),
        ok.replace("\"-a\"", &format!("\"{}\"", ["se", "t-buffer"].concat())),
        ok.replace("\"-a\"", &format!("\"{}\"", ["pas", "teb"].concat())),
    ] {
        assert!(reads_only(&bad).is_err(), "{bad}");
    }
}
