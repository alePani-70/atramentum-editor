//! Go formatter delegating to `gofmt`, the canonical formatter shipped with
//! the Go toolchain. Reimplementing gofmt would require a full Go parser, so
//! (like VS Code's Go extension) we pipe the buffer through the tool.
//!
//! If `gofmt` is not installed, `format()` returns an error telling the user
//! to install Go; syntax errors reported by gofmt are surfaced as parse
//! errors. `format()` is called synchronously on the UI thread (see
//! `app.rs::format_document`), so the wait on the child process is bounded by
//! `GOFMT_TIMEOUT` — an external `gofmt` that hangs (bad PATH entry, a
//! misbehaving wrapper script) kills the process instead of freezing the app.

use crate::{FormatError, FormatSettings, Formatter};
use std::io::{Read, Write};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Upper bound on how long we'll wait for `gofmt` to exit. Formatting a
/// single buffer is normally near-instant; this only exists to bound the
/// worst case.
const GOFMT_TIMEOUT: Duration = Duration::from_secs(10);

/// Formats Go source via the external `gofmt` tool.
pub struct GoFormatter;

impl Formatter for GoFormatter {
    fn name(&self) -> &'static str {
        "gofmt"
    }

    fn language_ids(&self) -> &'static [&'static str] {
        &["go"]
    }

    fn format(&self, text: &str, _settings: &FormatSettings) -> Result<String, FormatError> {
        let mut child = Command::new("gofmt")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| {
                FormatError::ParseError(
                    "gofmt not found in PATH — install the Go toolchain to format Go files".into(),
                )
            })?;

        let mut stdin = child.stdin.take().expect("stdin was piped");
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| FormatError::ParseError(format!("failed to write to gofmt: {e}")))?;
        drop(stdin); // close stdin so gofmt sees EOF and starts formatting

        let out = wait_with_timeout(child, GOFMT_TIMEOUT)
            .map_err(|e| FormatError::ParseError(format!("failed to run gofmt: {e}")))?
            .ok_or_else(|| {
                FormatError::ParseError(format!(
                    "gofmt did not respond within {}s and was stopped",
                    GOFMT_TIMEOUT.as_secs()
                ))
            })?;

        if !out.status.success() {
            // gofmt prints "stdin:3:5: expected ..." lines; keep the first.
            let stderr = String::from_utf8_lossy(&out.stderr);
            let first = stderr.lines().next().unwrap_or("syntax error").to_string();
            return Err(FormatError::ParseError(first));
        }

        String::from_utf8(out.stdout)
            .map_err(|_| FormatError::ParseError("gofmt produced non-UTF-8 output".into()))
    }
}

/// Wait for `child` to exit, killing it if it doesn't finish within `timeout`.
///
/// Stdout/stderr are read concurrently on background threads (like
/// `Child::wait_with_output` does internally) so a full pipe buffer can never
/// deadlock the wait loop, but unlike `wait_with_output` this returns
/// `Ok(None)` instead of blocking forever once `timeout` elapses.
fn wait_with_timeout(mut child: Child, timeout: Duration) -> std::io::Result<Option<Output>> {
    let mut stdout = child.stdout.take().expect("stdout was piped");
    let mut stderr = child.stderr.take().expect("stderr was piped");
    let (stdout_tx, stdout_rx) = mpsc::channel();
    let (stderr_tx, stderr_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = stdout_tx.send(buf);
    });
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        let _ = stderr_tx.send(buf);
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(10));
    };

    Ok(Some(Output {
        status,
        stdout: stdout_rx.recv().unwrap_or_default(),
        stderr: stderr_rx.recv().unwrap_or_default(),
    }))
}

/// A `cmd /C <script>` on Windows, `sh -c <script>` everywhere else, so the
/// timeout tests exercise the same code path on macOS and Linux.
#[cfg(test)]
fn shell_command(script: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", script]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", script]);
        c
    }
}

/// A script that takes far longer than the 200 ms timeout under test.
#[cfg(test)]
fn slow_command() -> &'static str {
    if cfg!(windows) {
        "ping -n 30 127.0.0.1"
    } else {
        "sleep 30"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> FormatSettings {
        FormatSettings::default()
    }

    /// True when the Go toolchain is installed on this machine.
    fn gofmt_available() -> bool {
        Command::new("gofmt").arg("-h").output().is_ok()
    }

    #[test]
    fn formats_when_gofmt_is_available() {
        if !gofmt_available() {
            return; // Go toolchain not installed on this machine
        }
        let input = "package main\n\nimport \"fmt\"\n\nfunc main() { fmt.Println(\"hi\") }\n";
        let out = GoFormatter.format(input, &settings()).unwrap();
        assert_eq!(
            out,
            "package main\n\nimport \"fmt\"\n\nfunc main() { fmt.Println(\"hi\") }\n"
        );
    }

    #[test]
    fn syntax_error_reported_when_gofmt_is_available() {
        if !gofmt_available() {
            return;
        }
        assert!(GoFormatter.format("package", &settings()).is_err());
    }

    #[test]
    fn wait_with_timeout_kills_a_process_that_never_exits() {
        // `ping -n 30` runs for ~30s; a 200ms timeout must cut it off, not
        // block the caller for anywhere near that long.
        let child = shell_command(slow_command())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("failed to spawn test process");

        let start = Instant::now();
        let result = wait_with_timeout(child, Duration::from_millis(200)).unwrap();
        assert!(
            result.is_none(),
            "expected a timeout; the process should have been killed"
        );
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "wait_with_timeout must return promptly once the deadline passes"
        );
    }

    #[test]
    fn wait_with_timeout_returns_output_for_a_fast_process() {
        let child = shell_command("echo hello")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("failed to spawn test process");

        let out = wait_with_timeout(child, Duration::from_secs(5))
            .unwrap()
            .expect("fast process should not time out");
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("hello"));
    }
}
