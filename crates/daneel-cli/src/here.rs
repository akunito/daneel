//! Which names of ~/.ssh/config are this machine (board 42). Only `init --detect` and the setup popup look names up; the settings popup reads
//! IP literals, which needs no lookup and no thread.

use daneel_core::detect::{self, Found, Me};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A hostile ~/.ssh/config cannot make this a thread bomb.
pub const MAX_NAMES: usize = 64;
const DEADLINE: Duration = Duration::from_secs(1);

/// How many times the system resolver was asked (a test holds it at 0 where no lookup is allowed).
#[cfg(test)]
static LOOKUPS: AtomicUsize = AtomicUsize::new(0);

pub type Resolve = Arc<dyn Fn(&str) -> Vec<SocketAddr> + Send + Sync>;
pub type Bind = Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>;

pub fn system_resolve() -> Resolve {
    Arc::new(|name| {
        #[cfg(test)]
        LOOKUPS.fetch_add(1, Ordering::Relaxed);
        (name, 22)
            .to_socket_addrs()
            .map(Iterator::collect)
            .unwrap_or_default()
    })
}

/// A UDP socket bound sends nothing, and every interface counts, a VPN's too. The zone of a link-local address stays in the address.
pub fn system_bind() -> Bind {
    Arc::new(|a| UdpSocket::bind(a).is_ok())
}

/// With `ip_nonlocal_bind` a bind to any address succeeds: then it says nothing, and only loopback (a literal, or what a name resolves to) is
/// this machine's.
pub fn bind_means_something(bind: &dyn Fn(SocketAddr) -> bool) -> bool {
    let docs = [
        IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
        IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1)),
    ];
    !docs.iter().any(|ip| bind(SocketAddr::new(*ip, 0)))
}

pub fn classify(mut addr: SocketAddr, meaningful: bool, bind: &dyn Fn(SocketAddr) -> bool) -> Me {
    let ip = addr.ip();
    let broadcast = matches!(ip, IpAddr::V4(v) if v.is_broadcast());
    if ip.is_multicast() || broadcast {
        return Me::No;
    }
    let mapped_loopback =
        matches!(ip, IpAddr::V6(v) if v.to_ipv4_mapped().is_some_and(|m| m.is_loopback()));
    if ip.is_loopback() || ip.is_unspecified() || mapped_loopback {
        return Me::Loopback;
    }
    addr.set_port(0);
    if meaningful && bind(addr) {
        Me::Mine
    } else {
        Me::No
    }
}

fn literal(name: &str) -> Option<IpAddr> {
    name.trim_start_matches('[')
        .trim_end_matches(']')
        .parse()
        .ok()
}

/// Each name on a thread of its own, given up on after `deadline`: a dead DNS cannot hold the caller (a thread still waiting is left to die with
/// the process). A name that cannot get a thread is not this machine's: `panic = "abort"` makes `thread::spawn` unfit here.
pub fn resolve_all(
    names: Vec<String>,
    resolve: &Resolve,
    bind: &Bind,
    deadline: Duration,
) -> HashMap<String, Me> {
    let meaningful = bind_means_something(bind.as_ref());
    let (tx, rx) = std::sync::mpsc::channel::<(String, Me)>();
    for name in names.into_iter().take(MAX_NAMES) {
        let (tx, resolve, bind) = (tx.clone(), Arc::clone(resolve), Arc::clone(bind));
        let _ = std::thread::Builder::new().spawn(move || {
            let addrs = match literal(&name) {
                Some(ip) => vec![SocketAddr::new(ip, 0)],
                None => resolve(&name),
            };
            let mut best = Me::No;
            for a in addrs {
                match classify(a, meaningful, bind.as_ref()) {
                    Me::Mine => {
                        best = Me::Mine;
                        break;
                    }
                    Me::Loopback => best = Me::Loopback,
                    Me::No => {}
                }
            }
            if best != Me::No {
                let _ = tx.send((name, best));
            }
        });
    }
    drop(tx);
    let end = Instant::now() + deadline;
    let mut out = HashMap::new();
    while let Ok((n, me)) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
        out.insert(n, me);
    }
    out
}

/// `init --detect` and setup: every name looked up.
pub fn detect_resolving(hostname: &str, ssh: &[u8]) -> Found {
    detect_with(hostname, ssh, &system_resolve(), &system_bind(), DEADLINE)
}

pub fn detect_with(
    hostname: &str,
    ssh: &[u8],
    resolve: &Resolve,
    bind: &Bind,
    deadline: Duration,
) -> Found {
    let mine = resolve_all(detect::names_to_resolve(ssh), resolve, bind, deadline);
    detect::detect(hostname, ssh, &|n| mine.get(n).copied().unwrap_or(Me::No))
}

/// The settings popup: IP literals only (parsed, bound), no lookup and no thread.
#[cfg(feature = "client")]
pub fn detect_literals(hostname: &str, ssh: &[u8]) -> Found {
    detect_literals_with(hostname, ssh, system_bind().as_ref())
}

#[cfg(any(feature = "client", test))]
pub fn detect_literals_with(
    hostname: &str,
    ssh: &[u8],
    bind: &dyn Fn(SocketAddr) -> bool,
) -> Found {
    let meaningful = bind_means_something(bind);
    detect::detect(hostname, ssh, &|n| match literal(n) {
        Some(ip) => classify(SocketAddr::new(ip, 0), meaningful, bind),
        None => Me::No,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two tests that read the global counter take turns.
    static COUNTER: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn sa(ip: IpAddr) -> SocketAddr {
        SocketAddr::new(ip, 22)
    }

    fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(a, b, c, d))
    }

    #[test]
    fn an_address_is_classified() {
        let mine = |a: SocketAddr| a.ip() == v4(192, 0, 2, 7);
        let on = true;
        assert_eq!(classify(sa(v4(192, 0, 2, 7)), on, &mine), Me::Mine);
        assert_eq!(classify(sa(v4(192, 0, 2, 8)), on, &mine), Me::No);
        assert_eq!(
            classify(sa(IpAddr::V4(Ipv4Addr::LOCALHOST)), on, &mine),
            Me::Loopback
        );
        assert_eq!(
            classify(sa(IpAddr::V6(Ipv6Addr::LOCALHOST)), on, &mine),
            Me::Loopback
        );
        assert_eq!(
            classify(sa(IpAddr::V4(Ipv4Addr::UNSPECIFIED)), on, &mine),
            Me::Loopback
        );
        let all = |_: SocketAddr| true;
        assert_eq!(
            classify(sa(v4(224, 0, 0, 1)), on, &all),
            Me::No,
            "multicast"
        );
        assert_eq!(
            classify(sa(IpAddr::V4(Ipv4Addr::BROADCAST)), on, &all),
            Me::No
        );
        assert_eq!(
            classify(sa(v4(192, 0, 2, 7)), false, &all),
            Me::No,
            "a bind that says yes to anything"
        );
        assert_eq!(
            classify(sa(IpAddr::V4(Ipv4Addr::LOCALHOST)), false, &all),
            Me::Loopback
        );
    }

    #[test]
    fn a_bind_that_accepts_anything_means_nothing() {
        assert!(!bind_means_something(&|_| true));
        assert!(!bind_means_something(&|a| a.is_ipv6()));
        assert!(bind_means_something(&|a| a.ip() == v4(192, 0, 2, 7)));
    }

    fn fixed<const N: usize>(table: [(&'static str, IpAddr); N]) -> Resolve {
        Arc::new(move |n| {
            table
                .iter()
                .filter(|(h, _)| *h == n)
                .map(|(_, ip)| sa(*ip))
                .collect()
        })
    }

    fn mine_is_7() -> Bind {
        Arc::new(|a| a.ip() == v4(192, 0, 2, 7))
    }

    #[test]
    fn a_name_that_resolves_to_an_address_of_this_machine_is_mine() {
        let r = fixed([
            ("a.example.org", v4(192, 0, 2, 7)),
            ("b.example.org", v4(192, 0, 2, 9)),
        ]);
        let got = resolve_all(
            vec![
                "a.example.org".into(),
                "b.example.org".into(),
                v4(192, 0, 2, 7).to_string(),
            ],
            &r,
            &mine_is_7(),
            Duration::from_secs(1),
        );
        assert_eq!(got.get("a.example.org"), Some(&Me::Mine));
        assert_eq!(got.get(&v4(192, 0, 2, 7).to_string()), Some(&Me::Mine));
        assert_eq!(got.get("b.example.org"), None);
    }

    /// A lookup that never comes back: the call returns at the deadline and the name is not this machine's.
    #[test]
    fn a_lookup_that_hangs_is_given_up_on() {
        let r: Resolve = Arc::new(|n| {
            if n == "slow.example.org" {
                std::thread::sleep(Duration::from_secs(30)); // sleep: the lookup that hangs, longer than the deadline
            }
            vec![sa(v4(192, 0, 2, 7))]
        });
        let t = Instant::now();
        let got = resolve_all(
            vec!["slow.example.org".into(), "fast.example.org".into()],
            &r,
            &mine_is_7(),
            Duration::from_millis(200),
        );
        assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
        assert_eq!(got.get("fast.example.org"), Some(&Me::Mine));
        assert_eq!(got.get("slow.example.org"), None);
    }

    #[test]
    fn at_most_64_names_are_asked() {
        let asked = Arc::new(AtomicUsize::new(0));
        let n = Arc::clone(&asked);
        let r: Resolve = Arc::new(move |_| {
            n.fetch_add(1, Ordering::Relaxed);
            Vec::new()
        });
        let names = (0..200).map(|i| format!("h{i}.example.org")).collect();
        resolve_all(names, &r, &mine_is_7(), Duration::from_secs(1));
        assert_eq!(asked.load(Ordering::Relaxed), MAX_NAMES);
    }

    /// The settings popup never asks the resolver; its literals are read.
    #[test]
    fn the_popup_path_looks_nothing_up() {
        let _turn = COUNTER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = LOOKUPS.load(Ordering::Relaxed);
        let me = Ipv4Addr::new(192, 0, 2, 7);
        let cfg = format!(
            "Host web\n  HostName never-asked.example.org\nHost desk\n  HostName {me}\nHost fwd\n  HostName {}\n",
            Ipv4Addr::LOCALHOST
        );
        let f = detect_literals_with("other", cfg.as_bytes(), &|a| a.ip() == IpAddr::V4(me));
        assert_eq!(LOOKUPS.load(Ordering::Relaxed), before);
        assert_eq!(f.self_name.as_deref(), Some("desk"));
        let out: Vec<&str> = f.left_out.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(out, ["desk", "fwd"]);
        assert_eq!(f.hosts, vec![("web".into(), "web".into())]);
    }

    /// The system resolver is the one that counts: the counter moves with it.
    #[test]
    fn the_system_resolver_is_counted() {
        let _turn = COUNTER
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = LOOKUPS.load(Ordering::Relaxed);
        let _ = system_resolve()("localhost");
        assert!(LOOKUPS.load(Ordering::Relaxed) > before);
    }
}
