use std::time::{Duration, Instant};

/// The one way a test waits for something (scripts/check-test-sleeps): `f` is asked every `every` until it gives `Ok`, or `within` has
/// passed, which fails saying what never came and the last `Err` it gave. A fixed sleep elsewhere needs `// sleep: <why>` on its line.
#[track_caller]
pub fn until<T>(
    what: &str,
    within: Duration,
    every: Duration,
    mut f: impl FnMut() -> Result<T, String>,
) -> T {
    let end = Instant::now() + within;
    loop {
        match f() {
            Ok(v) => return v,
            Err(last) => {
                assert!(Instant::now() < end, "never: {what}; last: {last}");
                std::thread::sleep(every);
            }
        }
    }
}
