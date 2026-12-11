use daneel_sys::{PollFd, kill_group, new_session, poll_fds, set_nonblocking};
use std::io::{self, Read};
use std::os::fd::AsFd;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Finished {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    /// The first 64 KiB.
    pub stderr: Vec<u8>,
}

#[derive(Debug)]
pub enum RunError {
    Spawn(io::Error),
    Io(io::Error),
    /// Killed at the deadline.
    Timeout,
    /// Killed for writing more than `max_stdout`.
    TooLarge,
}

const MAX_STDERR: usize = 64 * 1024;

/// Runs a program without input and without a terminal to its end, or kills it at the deadline, with everything it started: an ssh that is killed cannot
/// end its ProxyCommand or ProxyJump.
///
/// It returns when the process ends, not when its pipes close: another process may hold them open for good. An ssh that goes into the background keeps
/// its ProxyCommand's stderr, and a frozen tmux server keeps the output of a client that is already dead.
pub fn run(cmd: &mut Command, deadline: Duration, max_stdout: usize) -> Result<Finished, RunError> {
    run_with(cmd, Stdio::null(), deadline, max_stdout)
}

/// The same, with something to read, which must not be a pipe that this process fills.
pub fn run_with(
    cmd: &mut Command,
    input: Stdio,
    deadline: Duration,
    max_stdout: usize,
) -> Result<Finished, RunError> {
    let end = Instant::now() + deadline;
    new_session(cmd);
    let child = cmd
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Spawn)?;
    let mut child = Guard {
        child,
        running: true,
    };
    let mut out = Pipe::new(child.child.stdout.take(), max_stdout, true)?;
    let mut err = Pipe::new(child.child.stderr.take(), MAX_STDERR, false)?;
    let mut buf = [0; 16 * 1024];
    loop {
        // Checked before reading: whatever a process wrote before it ended is in the pipe by the time its end is seen.
        let status = child.child.try_wait().map_err(RunError::Io)?;
        child.running = status.is_none();
        out.drain(&mut buf)?;
        err.drain(&mut buf)?;
        if let Some(status) = status {
            return Ok(Finished {
                status,
                stdout: out.data,
                stderr: err.data,
            });
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(RunError::Timeout);
        }
        // The end of a process is not something poll can see. Its stdout closing announces it (then look every millisecond); failing that, look now and then.
        let tick = if out.from.is_none() { 1 } else { 50 };
        let ms = left.as_millis().clamp(1, tick) as i32;
        poll_fds(&mut [out.poll_fd(), err.poll_fd()], ms).map_err(RunError::Io)?;
    }
}

/// Kills and reaps on every way out but the program's own end.
struct Guard {
    child: Child,
    running: bool,
}

impl Drop for Guard {
    fn drop(&mut self) {
        // Between seeing the end and here nothing else waits for it, so the group number is still its own.
        if self.running {
            kill_group(self.child.id());
            let _ = self.child.wait();
        }
    }
}

struct Pipe<R> {
    /// `None` once closed.
    from: Option<R>,
    data: Vec<u8>,
    max: usize,
    /// Going over `max` is an error; otherwise the rest is read and dropped, so that the writer does not block.
    strict: bool,
}

impl<R: Read + AsFd> Pipe<R> {
    fn new(from: Option<R>, max: usize, strict: bool) -> Result<Self, RunError> {
        if let Some(f) = &from {
            set_nonblocking(f.as_fd()).map_err(RunError::Io)?;
        }
        Ok(Pipe {
            from,
            data: Vec::new(),
            max,
            strict,
        })
    }

    fn poll_fd(&self) -> PollFd {
        PollFd::input(self.from.as_ref().map(AsFd::as_fd))
    }

    /// Reads what there is. Bounded per call, so that a process that never stops writing cannot keep the caller from its deadline.
    fn drain(&mut self, buf: &mut [u8]) -> Result<(), RunError> {
        for _ in 0..64 {
            let Some(f) = &mut self.from else {
                return Ok(());
            };
            match f.read(buf) {
                Ok(0) => self.from = None,
                Ok(n) => {
                    let room = self.max - self.data.len();
                    if n > room && self.strict {
                        return Err(RunError::TooLarge);
                    }
                    self.data.extend_from_slice(&buf[..n.min(room)]);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(RunError::Io(e)),
            }
        }
        Ok(())
    }
}
