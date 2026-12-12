use std::time::{Duration, Instant};

/// The one way a test waits for something (scripts/check-test-sleeps): `f` is asked every `every` until it gives `Ok`, or `within` has
/// passed, which fails saying what never came and the last `Err` it gave. A fixed sleep elsewhere needs `// sleep: <why>` on its line.
#[track_caller]
pub fn until<T>(
    what: &str,
    within: Duration,
    every: Duration,
    f: impl FnMut() -> Result<T, String>,
) -> T {
    match try_until(what, within, every, f) {
        Ok(v) => v,
        Err(e) => panic!("{e}"),
    }
}

/// The same, saying it instead of failing (the daneel-lab command).
pub fn try_until<T>(
    what: &str,
    within: Duration,
    every: Duration,
    mut f: impl FnMut() -> Result<T, String>,
) -> Result<T, String> {
    let end = Instant::now() + within;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(last) if Instant::now() >= end => {
                return Err(format!("never: {what}; last: {last}"));
            }
            Err(_) => std::thread::sleep(every),
        }
    }
}
