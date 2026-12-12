//! The mock endpoint for dry runs (`--dry-run`, `TI-1`, spec §6.10: "dry-run
//! the harness and metrics on the mock endpoint first").

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use anyhow::{bail, Context, Result};

/// A running mock, stopped on drop.
pub struct MockServer {
    child: Child,
    pub base_url: String,
}

impl Drop for MockServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The mock binary next to this executable (both build into the same target
/// directory).
pub fn default_mock_binary() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let mut dir = exe
        .parent()
        .context("the runner has no directory")?
        .to_path_buf();
    // Test binaries live in target/<profile>/deps.
    if dir.ends_with("deps") {
        dir.pop();
    }
    Ok(dir.join(format!("catalysta-mock{}", std::env::consts::EXE_SUFFIX)))
}

/// Start the mock with `script` and a context window, on a free port.
pub fn start(binary: &Path, script: &Path, window: u32) -> Result<MockServer> {
    if !binary.exists() {
        bail!(
            "mock binary not found at {} (run cargo build --workspace)",
            binary.display()
        );
    }
    let mut child = Command::new(binary)
        .args(["--host", "127.0.0.1", "--port", "0", "--script"])
        .arg(script)
        .args(["--context-window", &window.to_string()])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("starting {}", binary.display()))?;
    let stdout = child.stdout.take().context("mock stdout")?;
    let mut reader = std::io::BufReader::new(stdout);
    let mut banner = String::new();
    reader.read_line(&mut banner)?;
    // Keep draining: the mock prints more, and a closed pipe would end it.
    std::thread::spawn(move || std::io::copy(&mut reader, &mut std::io::sink()));
    let Some(base_url) = banner
        .trim()
        .strip_prefix("catalysta-mock listening on ")
        .map(str::to_string)
    else {
        let _ = child.kill();
        bail!("unexpected mock banner: {banner}");
    };
    Ok(MockServer { child, base_url })
}
