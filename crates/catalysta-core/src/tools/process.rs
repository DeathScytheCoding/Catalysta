//! Running a child process for a tool, bounded by the tool's deadline and
//! cancellation (`TL-5`).
//!
//! Output is drained on reader threads (so a full pipe never blocks the child)
//! and kept up to [`MAX_CAPTURE_BYTES`] per stream. When the deadline passes or
//! the run is cancelled, the child is killed and the partial output is
//! returned with the stop reason. On Windows the child gets no console window.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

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

fn drain(mut pipe: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match pipe.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let room = MAX_CAPTURE_BYTES.saturating_sub(kept.len());
                    kept.extend_from_slice(&buf[..n.min(room)]);
                }
            }
        }
        kept
    })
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
    let stdout = drain(child.stdout.take().expect("stdout is piped"));
    let stderr = drain(child.stderr.take().expect("stderr is piped"));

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
    let output = ProcessOutput {
        code,
        stdout: String::from_utf8_lossy(&stdout.join().unwrap_or_default()).into_owned(),
        stderr: String::from_utf8_lossy(&stderr.join().unwrap_or_default()).into_owned(),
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
