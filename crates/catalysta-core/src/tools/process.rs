//! Running a child process for a tool, bounded by the tool's deadline and
//! cancellation (`TL-5`).
//!
//! Output is drained on reader threads (so a full pipe never blocks the child)
//! and kept up to [`MAX_CAPTURE_BYTES`] per stream. When the deadline passes or
//! the run is cancelled, the child is killed and the partial output is
//! returned with the stop reason. A process that escapes the killer cannot hold
//! the tool up: the output is read for [`DRAIN_GRACE`] longer at most (K-067).
//! On Windows the child gets no console window.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::{ErrorKind, ToolContext, ToolResult};

/// Bytes kept per stream; the rest is read and discarded.
pub const MAX_CAPTURE_BYTES: usize = 16 * 1024 * 1024;

/// A finished process.
#[derive(Debug)]
pub struct ProcessOutput {
    /// The exit code, or `None` if the process was ended by a signal.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl ProcessOutput {
    /// Stdout, then stderr under a header when there is any.
    pub fn combined(&self) -> String {
        let mut out = self.stdout.clone();
        if !self.stderr.trim().is_empty() {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str("[stderr]\n");
            out.push_str(&self.stderr);
        }
        out
    }
}

/// Something that can end a process tree. The default kills the direct child;
/// `run_command` supplies a Windows Job Object that ends every descendant.
pub trait Killer: Send {
    /// Called just before spawning, for example to start a process group.
    fn prepare(&mut self, command: &mut Command) {
        let _ = command;
    }
    /// Called right after spawning.
    fn attach(&mut self, child: &std::process::Child) -> std::io::Result<()> {
        let _ = child;
        Ok(())
    }
    /// End the process (tree).
    fn kill(&mut self, child: &mut std::process::Child) {
        let _ = child.kill();
    }
    /// Called once the direct child has exited, before its output is drained:
    /// anything it left running would otherwise hold the pipes open.
    fn finish(&mut self) {}
}

/// Kills only the direct child.
pub struct ChildKiller;

impl Killer for ChildKiller {}

/// How long the output may stay open after the command has ended or was
/// stopped. A process that escaped the killer can hold a pipe open forever.
const DRAIN_GRACE: Duration = Duration::from_secs(2);

/// Added to the output when a process still held it open after the grace time.
const STILL_OPEN: &str =
    "[a process that the command started is still running; its later output is not shown]";

/// One stream, read on its own thread so a full pipe never blocks the child.
struct Drain {
    kept: Arc<Mutex<Vec<u8>>>,
    done: Receiver<()>,
}

impl Drain {
    fn start(mut pipe: impl Read + Send + 'static) -> Self {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let (finished, done) = channel();
        let sink = Arc::clone(&kept);
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match pipe.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let mut kept = sink.lock().expect("output mutex poisoned");
                        let room = MAX_CAPTURE_BYTES.saturating_sub(kept.len());
                        kept.extend_from_slice(&buf[..n.min(room)]);
                    }
                }
            }
            let _ = finished.send(());
        });
        Self { kept, done }
    }

    /// The text read by `until`, and whether the stream had ended by then. The
    /// thread of a stream that is still open is left behind.
    fn finish(self, until: Instant) -> (String, bool) {
        let left = until.saturating_duration_since(Instant::now());
        let ended = self.done.recv_timeout(left).is_ok();
        let kept = self.kept.lock().expect("output mutex poisoned");
        (String::from_utf8_lossy(&kept).into_owned(), ended)
    }
}

/// Run `command` to completion within `ctx`'s deadline. A stop returns an
/// error result that includes the output so far.
pub fn run_captured(
    mut command: Command,
    ctx: &ToolContext<'_>,
    killer: &mut dyn Killer,
) -> Result<ProcessOutput, ToolResult> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    killer.prepare(&mut command);
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command.spawn().map_err(|e| {
        ToolResult::error(ErrorKind::Io, format!("could not start `{program}`: {e}"))
    })?;
    if let Err(e) = killer.attach(&child) {
        killer.kill(&mut child);
        let _ = child.wait();
        return Err(ToolResult::error(
            ErrorKind::Io,
            format!("could not supervise `{program}`: {e}"),
        ));
    }
    let stdout = Drain::start(child.stdout.take().expect("stdout is piped"));
    let stderr = Drain::start(child.stderr.take().expect("stderr is piped"));

    let (code, stopped) = loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                killer.finish();
                break (status.code(), None);
            }
            Ok(None) => {}
            Err(e) => {
                killer.kill(&mut child);
                break (None, Some(ToolResult::error(ErrorKind::Io, e.to_string())));
            }
        }
        if let Some(stop) = ctx.interrupted() {
            killer.kill(&mut child);
            let _ = child.wait();
            break (None, Some(stop));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let until = Instant::now() + DRAIN_GRACE;
    let (stdout, stdout_ended) = stdout.finish(until);
    let (mut stderr, stderr_ended) = stderr.finish(until);
    if !(stdout_ended && stderr_ended) {
        if !stderr.is_empty() && !stderr.ends_with('\n') {
            stderr.push('\n');
        }
        stderr.push_str(STILL_OPEN);
    }
    let output = ProcessOutput {
        code,
        stdout,
        stderr,
    };
    match stopped {
        None => Ok(output),
        Some(mut stop) => {
            let partial = output.combined();
            if !partial.is_empty() {
                stop.content = format!("{}; output so far:\n{partial}", stop.content);
            }
            Err(stop)
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;

    /// Runs `script` with a killer that cannot reach what the shell started.
    fn run(script: &str, timeout: Duration) -> (Result<ProcessOutput, ToolResult>, Duration) {
        let dir = TempDir::new("process");
        let workspace = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&workspace, &cancel, timeout);
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        let started = Instant::now();
        let result = run_captured(command, &ctx, &mut ChildKiller);
        (result, started.elapsed())
    }

    #[test]
    fn a_process_that_outlives_the_command_does_not_hold_it_up() {
        let (result, took) = run("echo early; sleep 20 & exit 3", Duration::from_secs(10));
        let output = result.unwrap();
        assert_eq!(output.code, Some(3));
        assert_eq!(output.stdout, "early\n");
        assert_eq!(output.stderr, STILL_OPEN);
        assert!(took < Duration::from_secs(8), "{took:?}");
    }

    #[test]
    fn a_timeout_ends_the_call_although_a_process_survives_it() {
        let (result, took) = run("echo early; sleep 20 & wait", Duration::from_secs(1));
        let stopped = result.unwrap_err();
        assert_eq!(stopped.error_kind, Some(ErrorKind::Timeout));
        assert!(stopped.content.contains("early") && stopped.content.contains(STILL_OPEN));
        assert!(took < Duration::from_secs(8), "{took:?}");
    }

    #[test]
    fn output_that_has_ended_gets_no_note() {
        let (result, _) = run("echo out; echo err >&2", Duration::from_secs(10));
        let output = result.unwrap();
        assert_eq!(
            (output.stdout.as_str(), output.stderr.as_str()),
            ("out\n", "err\n")
        );
    }
}
