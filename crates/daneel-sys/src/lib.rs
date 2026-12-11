//! The only `unsafe` crate: `extern "C"` libc declarations with exact C types, all in one file (std itself uses some of these symbols; a mismatched signature warns `suspicious_runtime_symbol_definitions`).

use std::ffi::{CStr, c_char, c_int, c_short, c_uint, c_ulong, c_void};
use std::fs::File;
use std::io::{self, Seek, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

/// `struct pollfd`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PollFd {
    fd: c_int,
    events: c_short,
    revents: c_short,
}

const POLLIN: c_short = 1;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
/// Linux value, the same on x86_64 and aarch64.
const O_NONBLOCK: c_int = 0o4000;
const PR_SET_PDEATHSIG: c_int = 1;
const SIGKILL: c_int = 9;
pub const SIGTERM: u8 = 15;

const MFD_CLOEXEC: c_uint = 1;

const CLOCK_BOOTTIME: c_int = 7;

/// `struct timespec` where `time_t` and `long` are 64 bits, as on every system this is built for.
#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, nfds: c_ulong, timeout: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn clock_gettime(clock: c_int, ts: *mut Timespec) -> c_int;
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
    fn tcgetattr(fd: c_int, state: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, when: c_int, state: *const Termios) -> c_int;
    fn cfmakeraw(state: *mut Termios);
    // glibc; musl's takes a c_int request. Nothing builds against musl so far.
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn signal(sig: c_int, handler: usize) -> usize;
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    fn __errno_location() -> *mut c_int;
    fn setsid() -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn prctl(option: c_int, ...) -> c_int;
}

impl PollFd {
    /// Waits for input or end of file; `None` is a slot poll ignores.
    pub fn input(fd: Option<BorrowedFd<'_>>) -> Self {
        PollFd {
            fd: fd.map_or(-1, |f| f.as_raw_fd()),
            events: POLLIN,
            revents: 0,
        }
    }

    /// Something happened on it: input, end of file or an error, all of which a read reports.
    pub fn ready(&self) -> bool {
        self.revents != 0
    }
}

/// Waits until a descriptor is ready or the time is up. An interrupting signal counts as time up: callers loop on their own deadline.
pub fn poll_fds(fds: &mut [PollFd], timeout_ms: c_int) -> io::Result<()> {
    let n = fds.len() as c_ulong;
    // SAFETY: `fds` is a valid, exclusively borrowed array of `n` pollfd structures for the whole call.
    let r = unsafe { poll(fds.as_mut_ptr(), n, timeout_ms) };
    if r < 0 {
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
        for f in fds {
            f.revents = 0;
        }
    }
    Ok(())
}

pub fn set_nonblocking(fd: BorrowedFd<'_>) -> io::Result<()> {
    // SAFETY: F_GETFL takes no argument and only reads the flags of a descriptor that `fd` keeps open.
    let flags = unsafe { fcntl(fd.as_raw_fd(), F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: F_SETFL takes an int and changes only the status flags of the same open descriptor.
    if unsafe { fcntl(fd.as_raw_fd(), F_SETFL, flags | O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// A file in memory, to be read from its start. As a program's input it cannot block whoever fills it, as a pipe can.
pub fn memory_file(content: &[u8]) -> io::Result<File> {
    const NAME: &CStr = c"daneel";
    // SAFETY: NAME is a string with its NUL; the call keeps no pointer to it.
    let fd = unsafe { memfd_create(NAME.as_ptr(), MFD_CLOEXEC) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the descriptor has just been made, is open, and nothing else has it.
    let mut f = unsafe { File::from_raw_fd(fd) };
    f.write_all(content)?;
    f.rewind()?;
    Ok(f)
}

/// `struct termios`, which nothing here looks into. The real one has 60 bytes on x86_64 and needs an alignment of 4.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Termios([u8; 256]);

/// Every key as it is pressed, unseen and without meaning to the terminal. Returns the state before.
pub fn raw_mode(fd: BorrowedFd<'_>) -> io::Result<Termios> {
    let mut state = Termios([0; 256]);
    // SAFETY: `state` is larger than any struct termios, suitably aligned, and any bytes in it are valid.
    if unsafe { tcgetattr(fd.as_raw_fd(), &mut state) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let mut raw = state;
    // SAFETY: as above; `raw` is a copy of a state that the system has just filled in.
    unsafe { cfmakeraw(&mut raw) };
    set_terminal(fd, &raw)?;
    Ok(state)
}

pub fn set_terminal(fd: BorrowedFd<'_>, state: &Termios) -> io::Result<()> {
    const TCSANOW: c_int = 0;
    // SAFETY: `state` comes from tcgetattr, the only way to make one outside this file, and is only read.
    if unsafe { tcsetattr(fd.as_raw_fd(), TCSANOW, state) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Columns and rows; a terminal that has only just been made can have none.
pub fn window_size(fd: BorrowedFd<'_>) -> io::Result<(u16, u16)> {
    const TIOCGWINSZ: c_ulong = 0x5413;
    // `struct winsize`: rows, columns, and the size in pixels.
    let mut size = [0_u16; 4];
    // SAFETY: TIOCGWINSZ writes one struct winsize, four unsigned shorts, which `size` is.
    if unsafe { ioctl(fd.as_raw_fd(), TIOCGWINSZ, size.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((size[1], size[0]))
}

pub const SIGHUP: u8 = 1;
pub const SIGINT: u8 = 2;
pub const SIGQUIT: u8 = 3;
pub const SIGCONT: u8 = 18;
pub const SIGWINCH: u8 = 28;

static SIGNALS: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(sig: c_int) {
    let byte = sig as u8;
    // SAFETY: write and __errno_location are async-signal-safe; the byte is on this stack, and the descriptor is never closed. Whatever was interrupted
    // finds its errno as it was.
    unsafe {
        let errno = __errno_location();
        let was = *errno;
        write(SIGNALS.load(Ordering::Relaxed), (&raw const byte).cast(), 1);
        *errno = was;
    }
}

/// From now on these signals do nothing but put their number into the pipe that is returned. Once in the life of a program.
pub fn catch_signals(signals: &[u8]) -> io::Result<io::PipeReader> {
    let (from, to) = io::pipe()?;
    // Full, it says all there is to say.
    set_nonblocking(to.as_fd())?;
    SIGNALS.store(to.into_raw_fd(), Ordering::Relaxed);
    for s in signals {
        // SAFETY: `on_signal` only does what a handler may, and stays for as long as the program does.
        unsafe { signal((*s).into(), on_signal as extern "C" fn(c_int) as usize) };
    }
    Ok(from)
}

/// Time since the machine started, counting the time it was suspended, which `Instant` leaves out.
pub fn since_boot() -> Duration {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is a valid, exclusively borrowed timespec. The clock exists since Linux 2.6.39, so the call cannot fail.
    unsafe { clock_gettime(CLOCK_BOOTTIME, &mut t) };
    Duration::new(t.sec.unsigned_abs(), t.nsec as u32)
}

/// Makes the program run in a session of its own: it and what it starts have no terminal to ask questions on, and `kill_group` reaches all of them.
/// It gets SIGTERM if the thread that starts it ends first, because Ctrl-C no longer reaches it.
pub fn new_session(cmd: &mut Command) {
    let setup = || {
        // SAFETY: neither call takes a pointer, and both are async-signal-safe, as what runs between fork and exec has to be.
        unsafe {
            if setsid() < 0 || prctl(PR_SET_PDEATHSIG, c_ulong::from(SIGTERM)) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    };
    // SAFETY: `setup` only makes the two system calls above; it does not allocate, lock or touch shared state.
    unsafe { cmd.pre_exec(setup) };
}

/// SIGKILL to every process of the group a `new_session` program leads. Only while that program has not been waited for: afterwards its number can be another's.
pub fn kill_group(leader: u32) {
    let Ok(pid) = c_int::try_from(leader) else {
        return;
    };
    // 0 and -1 would be this process's own group and every process there is.
    if pid > 1 {
        // SAFETY: kill takes no pointers.
        unsafe { kill(-pid, SIGKILL) };
    }
}
