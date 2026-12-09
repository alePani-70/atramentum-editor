//! Single-instance support: open files in the already-running window.
//!
//! The first NotepadRust process becomes the *primary*: it listens on a
//! loopback TCP port and records `port` + a random token in
//! `%APPDATA%\NotepadRust\instance.lock`. A later launch (e.g. double-click in
//! Explorer) connects to that port, hands over its file paths and exits, and
//! the primary opens them as tabs and brings its window to the front.
//!
//! Launches are serialized by a named mutex so that opening several files at
//! once from Explorer (which starts one process per file) still ends up in a
//! single window. Every failure path falls back to opening a normal window.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LOCK_FILE: &str = "instance.lock";
const PROTOCOL: &str = "NOTEPADRUST/1";
const CONNECT_TIMEOUT: Duration = Duration::from_millis(500);
const IO_TIMEOUT: Duration = Duration::from_secs(3);
/// Upper bound on a request, so a stray client can't make us buffer forever.
const MAX_REQUEST_BYTES: u64 = 1 << 20;

/// Outcome of the startup check.
pub enum Startup {
    /// The files were handed to the running instance; this process should exit.
    Forwarded,
    /// Run normally. `Some` if this process is now the instance others forward to.
    Run(Option<InstanceServer>),
}

/// Decide whether to run or hand off to an existing instance.
///
/// `forward` is the user setting: when false we never hand off, but we still
/// become the listening instance if there is none, so turning the setting on
/// later works without restarting the open window.
pub fn startup(config_dir: &Path, forward: bool, files: &[PathBuf]) -> Startup {
    let _lock = StartupLock::acquire();
    let lock_path = config_dir.join(LOCK_FILE);

    if let Some(info) = read_lock_file(&lock_path) {
        let request = if forward {
            absolute_utf8_paths(files).map(Request::Open)
        } else {
            Some(Request::Ping)
        };
        // Non-UTF-8 paths can't be sent over the text protocol: open them here.
        if let Some(request) = request {
            match send_request(&info, &request) {
                Ok(()) if forward => return Startup::Forwarded,
                // Someone else is already listening; just run a plain window.
                Ok(()) => return Startup::Run(None),
                Err(e) => tracing::debug!("No live instance at {:?}: {}", info.port, e),
            }
        }
    }

    match InstanceServer::start(&lock_path) {
        Ok(server) => Startup::Run(Some(server)),
        Err(e) => {
            tracing::warn!("Single-instance listener unavailable: {}", e);
            Startup::Run(None)
        }
    }
}

enum Request {
    Ping,
    Open(Vec<String>),
}

struct LockInfo {
    port: u16,
    token: String,
}

fn read_lock_file(path: &Path) -> Option<LockInfo> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut lines = content.lines();
    let port = lines.next()?.trim().parse().ok()?;
    let token = lines.next()?.trim().to_string();
    (!token.is_empty()).then_some(LockInfo { port, token })
}

/// Make every path absolute (the primary has a different working directory)
/// and convert to UTF-8. Returns `None` if any path is not valid Unicode.
fn absolute_utf8_paths(files: &[PathBuf]) -> Option<Vec<String>> {
    files
        .iter()
        .map(|p| {
            let abs = std::path::absolute(p).unwrap_or_else(|_| p.clone());
            abs.into_os_string().into_string().ok()
        })
        .collect()
}

fn send_request(info: &LockInfo, request: &Request) -> std::io::Result<()> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, info.port));
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;

    // Let the primary take focus: Windows only lets a process that recently
    // received user input (this one, just launched) grant foreground rights.
    #[cfg(windows)]
    if matches!(request, Request::Open(_)) {
        unsafe {
            winapi::um::winuser::AllowSetForegroundWindow(winapi::um::winuser::ASFW_ANY);
        }
    }

    let mut msg = format!("{PROTOCOL}\n{}\n", info.token);
    match request {
        Request::Ping => msg.push_str("PING\n"),
        Request::Open(paths) => {
            msg.push_str("OPEN\n");
            for p in paths {
                msg.push_str(p);
                msg.push('\n');
            }
        }
    }
    msg.push('\n');
    stream.write_all(msg.as_bytes())?;
    stream.flush()?;

    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    if reply.trim_end() == "OK" {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "unexpected reply",
        ))
    }
}

/// Listener owned by the primary instance; yields batches of paths to open.
pub struct InstanceServer {
    rx: Receiver<Vec<PathBuf>>,
    ctx: Arc<Mutex<Option<egui::Context>>>,
    lock_path: PathBuf,
    token: String,
}

impl InstanceServer {
    fn start(lock_path: &Path) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let token = random_token();
        if let Some(dir) = lock_path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(lock_path, format!("{port}\n{token}\n"))?;

        let (tx, rx) = mpsc::channel();
        let ctx: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
        let thread_ctx = Arc::clone(&ctx);
        let thread_token = token.clone();
        std::thread::Builder::new()
            .name("single-instance".into())
            .spawn(move || {
                for stream in listener.incoming().flatten() {
                    if let Err(e) = handle_client(stream, &thread_token, &tx, &thread_ctx) {
                        tracing::debug!("Rejected instance request: {}", e);
                    }
                }
            })?;

        Ok(Self {
            rx,
            ctx,
            lock_path: lock_path.to_path_buf(),
            token,
        })
    }

    /// Give the listener a context so it can wake the UI when files arrive.
    pub fn set_context(&self, ctx: egui::Context) {
        if let Ok(mut slot) = self.ctx.lock() {
            *slot = Some(ctx);
        }
    }

    /// Next batch of forwarded paths, if any (an empty batch means "focus").
    pub fn try_recv(&self) -> Option<Vec<PathBuf>> {
        self.rx.try_recv().ok()
    }
}

impl Drop for InstanceServer {
    fn drop(&mut self) {
        // Remove the lock file only if it still points at us.
        if read_lock_file(&self.lock_path).is_some_and(|i| i.token == self.token) {
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

fn handle_client(
    stream: TcpStream,
    token: &str,
    tx: &Sender<Vec<PathBuf>>,
    ctx: &Arc<Mutex<Option<egui::Context>>>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut writer = stream.try_clone()?;
    let reader = BufReader::new(stream.take(MAX_REQUEST_BYTES));

    let mut lines = reader.lines();
    let mut next = || lines.next().transpose().map(|l| l.unwrap_or_default());
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidData, "bad request");

    if next()? != PROTOCOL || next()? != token {
        return Err(invalid());
    }
    let command = next()?;
    let mut paths = Vec::new();
    loop {
        let line = next()?;
        if line.is_empty() {
            break;
        }
        paths.push(PathBuf::from(line));
    }

    match command.as_str() {
        "PING" => {}
        "OPEN" => {
            let _ = tx.send(paths);
            if let Ok(slot) = ctx.lock() {
                if let Some(ctx) = slot.as_ref() {
                    ctx.request_repaint();
                }
            }
        }
        _ => return Err(invalid()),
    }
    writer.write_all(b"OK\n")?;
    writer.flush()
}

fn random_token() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    (0..2)
        .map(|i| {
            let mut h = RandomState::new().build_hasher();
            h.write_u128(nanos);
            h.write_u32(std::process::id());
            h.write_u8(i);
            format!("{:016x}", h.finish())
        })
        .collect()
}

/// Cross-process lock held while deciding who becomes the primary.
struct StartupLock {
    #[cfg(windows)]
    handle: winapi::um::winnt::HANDLE,
}

impl StartupLock {
    #[cfg(windows)]
    fn acquire() -> Option<Self> {
        use winapi::um::synchapi::{CreateMutexW, WaitForSingleObject};
        use winapi::um::winbase::{WAIT_ABANDONED, WAIT_OBJECT_0};

        let name: Vec<u16> = "Local\\NotepadRust.SingleInstance.Startup"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let handle = CreateMutexW(std::ptr::null_mut(), 0, name.as_ptr());
            if handle.is_null() {
                return None;
            }
            match WaitForSingleObject(handle, 5000) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Some(Self { handle }),
                _ => {
                    winapi::um::handleapi::CloseHandle(handle);
                    None
                }
            }
        }
    }

    #[cfg(not(windows))]
    fn acquire() -> Option<Self> {
        Some(Self {})
    }
}

#[cfg(windows)]
impl Drop for StartupLock {
    fn drop(&mut self) {
        unsafe {
            winapi::um::synchapi::ReleaseMutex(self.handle);
            winapi::um::handleapi::CloseHandle(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_lock_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nr-single-instance-{}-{}",
            name,
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(LOCK_FILE)
    }

    #[test]
    fn forwards_paths_to_server() {
        let lock = temp_lock_path("forward");
        let server = InstanceServer::start(&lock).unwrap();
        let info = read_lock_file(&lock).unwrap();
        let paths = vec!["C:\\a b\\x.txt".to_string(), "C:\\y.rs".to_string()];
        send_request(&info, &Request::Open(paths)).unwrap();
        let got = server.rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(
            got,
            vec![PathBuf::from("C:\\a b\\x.txt"), PathBuf::from("C:\\y.rs")]
        );
        drop(server);
        assert!(!lock.exists(), "lock file removed on shutdown");
    }

    #[test]
    fn ping_does_not_open_anything() {
        let lock = temp_lock_path("ping");
        let server = InstanceServer::start(&lock).unwrap();
        let info = read_lock_file(&lock).unwrap();
        send_request(&info, &Request::Ping).unwrap();
        assert!(server.rx.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn wrong_token_is_rejected() {
        let lock = temp_lock_path("token");
        let server = InstanceServer::start(&lock).unwrap();
        let mut info = read_lock_file(&lock).unwrap();
        info.token = "nope".into();
        assert!(send_request(&info, &Request::Open(vec!["x".into()])).is_err());
        assert!(server.rx.try_recv().is_err());
    }

    #[test]
    fn stale_lock_file_falls_back_to_new_server() {
        let lock = temp_lock_path("stale");
        // Port 1 on loopback: nothing listens there.
        std::fs::write(&lock, "1\nstale-token\n").unwrap();
        match startup(lock.parent().unwrap(), true, &[PathBuf::from("a.txt")]) {
            Startup::Run(Some(_server)) => {
                assert_ne!(read_lock_file(&lock).unwrap().token, "stale-token");
            }
            _ => panic!("expected to become the primary"),
        }
    }
}
