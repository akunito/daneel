//! The only `unsafe` crate: `extern "C"` libc declarations with exact C types, all in one file (std itself uses some of these symbols; a mismatched signature warns `suspicious_runtime_symbol_definitions`).

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
compile_error!("daneel-sys has the values of Linux and macOS only");

#[cfg(target_os = "linux")]
use std::ffi::CStr;
use std::ffi::{c_char, c_int, c_short, c_uint, c_ulong, c_void};
use std::fs::File;
use std::io::{self, Seek, Write};
#[cfg(target_os = "linux")]
use std::os::fd::FromRawFd;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, IntoRawFd};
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

// Where Linux and macOS differ, the macOS values are those of the `libc` crate 0.2.185 (vendored in the rust-lib-src of the pinned nixpkgs), not
// measured on a Mac. Linux values are the same on x86_64 and aarch64, but for OPEN_NOFOLLOW (its own cfgs).
const POLLIN: c_short = 1;
const F_GETFL: c_int = 3;
const F_SETFL: c_int = 4;
#[cfg(target_os = "linux")]
const O_NONBLOCK: c_int = 0o4000;
#[cfg(target_os = "macos")]
const O_NONBLOCK: c_int = 0x4;
/// For `OpenOptionsExt::custom_flags`: an open that does not wait (a FIFO with no writer would hold `open` for ever).
pub const OPEN_NONBLOCK: i32 = O_NONBLOCK;
// O_NOFOLLOW differs between Linux architectures too (libc 0.2.185: 0x8000 on arm, aarch64, m68k, powerpc and powerpc64, 0x20000 on every
// other one); macOS's is the BSDs' 0x100.
#[cfg(all(
    target_os = "linux",
    any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "m68k",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    )
))]
const O_NOFOLLOW: c_int = 0x8000;
#[cfg(all(
    target_os = "linux",
    not(any(
        target_arch = "aarch64",
        target_arch = "arm",
        target_arch = "m68k",
        target_arch = "powerpc",
        target_arch = "powerpc64"
    ))
))]
const O_NOFOLLOW: c_int = 0x20000;
#[cfg(target_os = "macos")]
const O_NOFOLLOW: c_int = 0x100;
/// For `OpenOptionsExt::custom_flags`: an open that refuses a symbolic link as the path's last part (ELOOP), so that a link put in place
/// of a file after it was checked is not followed.
pub const OPEN_NOFOLLOW: i32 = O_NOFOLLOW;
// The peer's pid of a Unix socket: Linux SO_PEERCRED's struct ucred (SOL_SOCKET 1 and SO_PEERCRED 17 on x86_64 and aarch64, libc 0.2.185's
// generic arch; mips, powerpc and sparc have others, and get none here); macOS LOCAL_PEERPID at SOL_LOCAL (0 and 0x002).
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
const PEER_LEVEL: c_int = 1;
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
const PEER_NAME: c_int = 17;
#[cfg(target_os = "macos")]
const PEER_LEVEL: c_int = 0;
#[cfg(target_os = "macos")]
const PEER_NAME: c_int = 0x002;
#[cfg(target_os = "linux")]
const PR_SET_PDEATHSIG: c_int = 1;
const SIGKILL: c_int = 9;
pub const SIGTERM: u8 = 15;

#[cfg(target_os = "linux")]
const MFD_CLOEXEC: c_uint = 1;

/// Counts the time suspended: Linux's CLOCK_BOOTTIME; macOS's CLOCK_MONOTONIC does too (its man page), unlike CLOCK_UPTIME_RAW.
#[cfg(target_os = "linux")]
const CLOCK_SINCE_BOOT: c_int = 7;
#[cfg(target_os = "macos")]
const CLOCK_SINCE_BOOT: c_int = 6;

/// The program that prints the SHA-256 of its stdin in hex (no cryptography in Daneel): coreutils' on Linux; macOS has no sha256sum
/// in its base system, its Perl `shasum` does SHA-256 with `-a 256`. Both print `<hex>  -`.
#[cfg(target_os = "linux")]
pub const SHA256_COMMAND: (&str, &[&str]) = ("sha256sum", &["-"]);
#[cfg(target_os = "macos")]
pub const SHA256_COMMAND: (&str, &[&str]) = ("shasum", &["-a", "256", "-"]);

/// `sun_path` of `struct sockaddr_un`, with its NUL.
#[cfg(target_os = "linux")]
pub const SUN_PATH: usize = 108;
#[cfg(target_os = "macos")]
pub const SUN_PATH: usize = 104;

#[cfg(target_os = "linux")]
type Nfds = c_ulong;
#[cfg(target_os = "macos")]
type Nfds = c_uint;

/// `struct timespec` where `time_t` and `long` are 64 bits, as on every system this is built for.
#[repr(C)]
struct Timespec {
    sec: i64,
    nsec: i64,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, nfds: Nfds, timeout: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn clock_gettime(clock: c_int, ts: *mut Timespec) -> c_int;
    #[cfg(target_os = "linux")]
    fn memfd_create(name: *const c_char, flags: c_uint) -> c_int;
    fn tcgetattr(fd: c_int, state: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, when: c_int, state: *const Termios) -> c_int;
    fn cfmakeraw(state: *mut Termios);
    // glibc; musl's takes a c_int request. Nothing builds against musl so far.
    fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    fn signal(sig: c_int, handler: usize) -> usize;
    fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
    #[cfg(target_os = "linux")]
    fn __errno_location() -> *mut c_int;
    #[cfg(target_os = "macos")]
    fn __error() -> *mut c_int;
    fn setsid() -> c_int;
    fn kill(pid: c_int, sig: c_int) -> c_int;
    fn getsockopt(fd: c_int, level: c_int, name: c_int, value: *mut c_void, len: *mut u32)
    -> c_int;
    #[cfg(target_os = "linux")]
    fn prctl(option: c_int, ...) -> c_int;
    fn getuid() -> c_uint;
    fn gethostname(name: *mut c_char, len: usize) -> c_int;
}

#[cfg(target_os = "macos")]
use __error as __errno_location;

/// The real user of this process.
pub fn uid() -> u32 {
    // SAFETY: getuid takes nothing and cannot fail.
    unsafe { getuid() }
}

/// This machine's name; empty where it cannot be read.
pub fn hostname() -> String {
    let mut buf = [0_u8; 256];
    // SAFETY: `buf` is valid for its length; the call writes at most that much and keeps no pointer.
    if unsafe { gethostname(buf.as_mut_ptr().cast(), buf.len() - 1) } < 0 {
        return String::new();
    }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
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
    let n = fds.len() as Nfds;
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
#[cfg(target_os = "linux")]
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

/// macOS has no memfd: a file only this user can open in the per-user `$TMPDIR`, gone from the directory before anything is written into it.
#[cfg(target_os = "macos")]
pub fn memory_file(content: &[u8]) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("daneel-{}-{n}", std::process::id()));
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    std::fs::remove_file(&path)?;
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
    #[cfg(target_os = "linux")]
    const TIOCGWINSZ: c_ulong = 0x5413;
    #[cfg(target_os = "macos")]
    const TIOCGWINSZ: c_ulong = 0x4008_7468;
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
#[cfg(target_os = "linux")]
pub const SIGCONT: u8 = 18;
#[cfg(target_os = "macos")]
pub const SIGCONT: u8 = 19;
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
    catch(signals, false)
}

/// `catch_signals`, but a signal that was ignored when the program started stays so (nohup: SIGHUP; a shell's background job: SIGINT).
pub fn catch_unless_ignored(signals: &[u8]) -> io::Result<io::PipeReader> {
    catch(signals, true)
}

fn catch(signals: &[u8], unless_ignored: bool) -> io::Result<io::PipeReader> {
    const SIG_IGN: usize = 1;
    let (from, to) = io::pipe()?;
    // Full, it says all there is to say.
    set_nonblocking(to.as_fd())?;
    SIGNALS.store(to.into_raw_fd(), Ordering::Relaxed);
    for s in signals {
        // SAFETY: `on_signal` only does what a handler may, and stays for as long as the program does.
        let was = unsafe { signal((*s).into(), on_signal as extern "C" fn(c_int) as usize) };
        // the handler first, then back: asked the other way round, a SIGTERM between the two calls would be lost
        if unless_ignored && was == SIG_IGN {
            // SAFETY: SIG_IGN is what the signal had.
            unsafe { signal((*s).into(), SIG_IGN) };
        }
    }
    Ok(from)
}

/// Time since the machine started, counting the time it was suspended, which `Instant` leaves out.
pub fn since_boot() -> Duration {
    let mut t = Timespec { sec: 0, nsec: 0 };
    // SAFETY: `t` is a valid, exclusively borrowed timespec. The clock exists since Linux 2.6.39, so the call cannot fail.
    unsafe { clock_gettime(CLOCK_SINCE_BOOT, &mut t) };
    Duration::new(t.sec.unsigned_abs(), t.nsec as u32)
}

/// Makes the program run in a session of its own: it and what it starts have no terminal to ask questions on, and `kill_group` reaches all of them.
/// On Linux it gets SIGTERM if the thread that starts it ends first, because Ctrl-C no longer reaches it; macOS has no such call, so there the caller's
/// `kill_group` is all there is.
pub fn new_session(cmd: &mut Command) {
    let setup = || {
        // SAFETY: neither call takes a pointer, and both are async-signal-safe, as what runs between fork and exec has to be.
        unsafe {
            if setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            #[cfg(target_os = "linux")]
            if prctl(PR_SET_PDEATHSIG, c_ulong::from(SIGTERM)) < 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    };
    // SAFETY: `setup` only makes the two system calls above; it does not allocate, lock or touch shared state.
    unsafe { cmd.pre_exec(setup) };
}

/// Makes the program run in a session of its own and outlive its starter: `new_session` without the parent-death signal. Move's child
/// (daneel-client move_here.rs) is started from the panel's popup and must go on once the popup closes, which hangs up the popup's pty
/// (measured on tmux 3.8a, plans' move measurement 6: a setsid child lived on in 15 of 15 popup ends, 11 of 11 `display-popup -C`, 10 of 10
/// detaches; a plain child died each time).
pub fn detach(cmd: &mut Command) {
    let setup = || {
        // SAFETY: setsid takes no pointer and is async-signal-safe, as what runs between fork and exec has to be.
        if unsafe { setsid() } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    };
    // SAFETY: `setup` only makes the system call above; it does not allocate, lock or touch shared state.
    unsafe { cmd.pre_exec(setup) };
}

/// SIGWINCH to one process: a view tab's frame reads its pane again on it (r1b-2c). Any other process ignores it unless it asked for it.
pub fn nudge(pid: u32) {
    let Ok(pid) = c_int::try_from(pid) else {
        return;
    };
    if pid > 1 {
        // SAFETY: kill takes no pointers.
        unsafe { kill(pid, c_int::from(SIGWINCH)) };
    }
}

/// `struct ucred`.
#[cfg(target_os = "linux")]
#[repr(C)]
#[derive(Default)]
struct Ucred {
    pid: c_int,
    uid: c_uint,
    gid: c_uint,
}

/// The pid of the process at the other end of a connected Unix socket, as the kernel took it at the connect (Linux), or the last process that used the peer's end (macOS, XNU's LOCAL_PEERPID): not
/// a word of the peer's own, as an environment variable is. Linux on other arches than x86_64 and aarch64: Unsupported.
pub fn peer_pid(fd: BorrowedFd<'_>) -> io::Result<u32> {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        let mut c = Ucred::default();
        let mut len = std::mem::size_of::<Ucred>() as u32;
        // SAFETY: the value is a struct ucred of its own size, len says that size; the fd is borrowed for the call.
        let r = unsafe {
            getsockopt(
                fd.as_raw_fd(),
                PEER_LEVEL,
                PEER_NAME,
                (&raw mut c).cast(),
                &raw mut len,
            )
        };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        let _ = (c.uid, c.gid);
        u32::try_from(c.pid)
            .ok()
            .filter(|&p| p > 0)
            .ok_or_else(|| io::Error::other("no peer pid"))
    }
    #[cfg(target_os = "macos")]
    {
        let mut pid: c_int = 0;
        let mut len = std::mem::size_of::<c_int>() as u32;
        // SAFETY: the value is one pid_t (c_int), len says its size; the fd is borrowed for the call.
        let r = unsafe {
            getsockopt(
                fd.as_raw_fd(),
                PEER_LEVEL,
                PEER_NAME,
                (&raw mut pid).cast(),
                &raw mut len,
            )
        };
        if r != 0 {
            return Err(io::Error::last_os_error());
        }
        u32::try_from(pid)
            .ok()
            .filter(|&p| p > 0)
            .ok_or_else(|| io::Error::other("no peer pid"))
    }
    #[cfg(all(
        target_os = "linux",
        not(any(target_arch = "x86_64", target_arch = "aarch64"))
    ))]
    {
        let _ = fd;
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// The parent of process `pid`, or None (gone, or not to be read). Linux: field 4 of /proc/PID/stat, after the name in parentheses (which may
/// hold blanks and parentheses: the last ") " ends it); macOS: `/bin/ps -o ppid= -p PID` (no /proc there; by its path, not PATH's).
pub fn parent_pid(pid: u32) -> Option<u32> {
    #[cfg(target_os = "linux")]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let (_, rest) = stat.rsplit_once(") ")?;
        rest.split(' ').nth(1)?.parse().ok()
    }
    #[cfg(target_os = "macos")]
    {
        #[allow(
            clippy::disallowed_methods,
            reason = "ps prints one number and ends; no stdin, no tty"
        )]
        let o = Command::new("/bin/ps")
            .args(["-o", "ppid=", "-p"])
            .arg(pid.to_string())
            .stdin(std::process::Stdio::null())
            .output()
            .ok()?;
        if !o.status.success() {
            return None;
        }
        std::str::from_utf8(&o.stdout).ok()?.trim().parse().ok()
    }
}

/// SIGTERM to one process of this user's, by its number: for one that this process did not start and cannot wait for (ssh's master of a
/// shared connection, which ssh started in the background). A number can be another process's once that one is gone: callers send it only
/// seconds after they read the number, and only a process of this user's can receive it.
pub fn terminate(pid: u32) {
    let Ok(pid) = c_int::try_from(pid) else {
        return;
    };
    // 0 and -1 would be this process's own group and every process there is.
    if pid > 1 {
        // SAFETY: kill takes no pointers.
        unsafe { kill(pid, c_int::from(SIGTERM)) };
    }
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
