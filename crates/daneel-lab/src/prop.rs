//! Property tests: steps made at random from a seed, a failure (an error or a panic) shrunk to the shortest sequence that still fails by
//! dropping steps, and the seeds that once failed run first, forever (kept in the test as `SAVED`).

use std::cell::Cell;
use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

/// xorshift64*.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.max(1))
    }

    pub fn word(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// In `0..n`; `n` > 0.
    pub fn below(&mut self, n: u64) -> u64 {
        (self.word() >> 32) % n
    }

    /// In `lo..=hi`.
    pub fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below((hi - lo + 1) as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len() as u64) as usize]
    }
}

/// The seeds of a run: the saved ones, then `n` more.
pub fn seeds(saved: &[u64], n: u64) -> impl Iterator<Item = u64> + '_ {
    saved
        .iter()
        .copied()
        .chain((1..=n).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
}

/// `n` times `DANEEL_PROP_SCALE` when set (a night run asks for more than a push can wait for).
pub fn cases(n: u64) -> u64 {
    let scale = std::env::var("DANEEL_PROP_SCALE")
        .ok()
        .and_then(|v| v.parse().ok());
    n.saturating_mul(scale.unwrap_or(1))
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}
static HOOK: Once = Once::new();

/// Runs `f` with the panic message of this thread kept quiet: shrinking panics hundreds of times.
fn quiet<R>(f: impl FnOnce() -> R) -> R {
    HOOK.call_once(|| {
        let was = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            if !QUIET.with(Cell::get) {
                was(i);
            }
        }));
    });
    QUIET.with(|q| q.set(true));
    let r = f();
    QUIET.with(|q| q.set(false));
    r
}

fn run<S>(prop: &impl Fn(&[S]) -> Result<(), String>, steps: &[S]) -> Result<(), String> {
    match quiet(|| catch_unwind(AssertUnwindSafe(|| prop(steps)))) {
        Ok(r) => r,
        Err(p) => Err(format!(
            "panic: {}",
            p.downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| p.downcast_ref::<String>().cloned())
                .unwrap_or_default()
        )),
    }
}

/// Runs `prop` on the steps `make` gives for each seed: the saved ones, then `n` (times `DANEEL_PROP_SCALE`) more. A failure is shrunk by
/// dropping halves, quarters, … single steps while it still fails, and reported with its seed, to be added to the test's saved ones.
pub fn check<S: Clone + Debug>(
    name: &str,
    saved: &[u64],
    n: u64,
    make: impl Fn(&mut Rng) -> Vec<S>,
    prop: impl Fn(&[S]) -> Result<(), String>,
) {
    for (case, seed) in seeds(saved, cases(n)).enumerate() {
        let mut steps = make(&mut Rng::new(seed));
        let Err(mut why) = run(&prop, &steps) else {
            continue;
        };
        let mut chunk = steps.len().div_ceil(2).max(1);
        loop {
            let mut at = 0;
            while at < steps.len() {
                let end = (at + chunk).min(steps.len());
                let fewer: Vec<S> = steps[..at].iter().chain(&steps[end..]).cloned().collect();
                match run(&prop, &fewer) {
                    Err(w) => {
                        steps = fewer;
                        why = w;
                    }
                    Ok(()) => at += chunk,
                }
            }
            if chunk == 1 {
                break;
            }
            chunk = chunk.div_ceil(2);
        }
        panic!(
            "{name}: seed {seed:#x} (case {case}) fails: {why}\n  shortest ({} steps): {steps:?}\n  add {seed:#x} to its saved seeds",
            steps.len()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{Rng, check};

    fn some(r: &mut Rng) -> Vec<u64> {
        (0..r.range(0, 30)).map(|_| r.below(10)).collect()
    }

    #[test]
    #[should_panic(expected = "shortest (1 steps): [7]")]
    fn a_failure_is_shrunk_to_the_step_that_fails() {
        check("seven", &[], 200, some, |s| match s.contains(&7) {
            true => Err("a seven".to_owned()),
            false => Ok(()),
        });
    }

    #[test]
    #[should_panic(expected = "panic: no sevens")]
    fn a_panic_is_a_failure() {
        check("seven", &[], 200, some, |s| {
            assert!(!s.contains(&7), "no sevens");
            Ok(())
        });
    }

    #[test]
    #[should_panic(expected = "seed 0x7 (case 0)")]
    fn the_saved_seeds_come_first() {
        check(
            "first",
            &[7],
            5,
            |r| vec![r.word()],
            |_| Err("any".to_owned()),
        );
    }

    #[test]
    fn a_property_that_holds_passes() {
        check("holds", &[], 200, some, |s| {
            match s.iter().all(|x| *x < 10) {
                true => Ok(()),
                false => Err("out of range".to_owned()),
            }
        });
    }
}
