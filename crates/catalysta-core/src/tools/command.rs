//! `run_command` (`TL-2`, `TL-5`, PB-057, D-041).
//!
//! Runs one shell command in the workspace root as a plain child process with
//! piped output (a PTY arrives with the terminal, PB-018). The shell is
//! configurable; the default is `powershell -NoProfile -NonInteractive
//! -Command`. On Windows the process is placed in a Job Object, so a timeout
//! or a cancel ends every process it started, and the job is closed when the
//! command ends: a command cannot leave background processes running. On Unix
//! the command runs in its own process group, which is killed the same way. A child
//! started in the instant between spawning and joining the job could escape;
//! shells take far longer than that to start running a command.
//!
//! Approval of commands is the policy engine's job (PB-016). Until it exists
//! this tool is reachable only from the headless loop inside a disposable
//! working copy (D-041).

use std::process::Command;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::process::{run_captured, Killer};
use super::{ErrorKind, PermissionClass, Tool, ToolContext, ToolResult, ToolSpec};

/// Seconds a command may run when the call gives no timeout.
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;
/// The longest timeout a call may ask for.
pub const MAX_TIMEOUT_SECS: u64 = 1_800;

/// The shell `run_command` uses: a program and the arguments that come before
/// the command text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub program: String,
    pub args: Vec<String>,
    /// Text put before the command, for example to set the output encoding.
    pub prelude: String,
    /// Text put after the command on its own line, for example to report the
    /// right exit code.
    pub postlude: String,
}

/// After a command, exit with the last native program's exit code if one ran,
/// else 1 if the last statement failed. Windows PowerShell 5.1 otherwise
/// reports failure for a program that succeeded but wrote to stderr through
/// `2>&1` (cargo prints its progress to stderr), which would tell the agent a
/// passing build failed.
const POWERSHELL_POSTLUDE: &str =
    "\nif ($null -ne $global:LASTEXITCODE) { exit $global:LASTEXITCODE } \
    elseif (-not $?) { exit 1 } else { exit 0 }";

impl Shell {
    /// `powershell -NoProfile -NonInteractive -Command`, writing UTF-8.
    pub fn powershell() -> Self {
        Self {
            program: "powershell".to_string(),
            args: ["-NoProfile", "-NonInteractive", "-Command"]
                .map(String::from)
                .to_vec(),
            prelude: "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
                      $global:LASTEXITCODE = $null; "
                .to_string(),
            postlude: POWERSHELL_POSTLUDE.to_string(),
        }
    }

    /// `cmd /D /S /C`.
    pub fn cmd() -> Self {
        Self {
            program: "cmd".to_string(),
            args: ["/D", "/S", "/C"].map(String::from).to_vec(),
            prelude: String::new(),
            postlude: String::new(),
        }
    }

    /// `sh -c`.
    pub fn sh() -> Self {
        Self {
            program: "sh".to_string(),
            args: vec!["-c".to_string()],
            prelude: String::new(),
            postlude: String::new(),
        }
    }

    /// The platform default: PowerShell on Windows, `sh` elsewhere.
    pub fn platform_default() -> Self {
        if cfg!(windows) {
            Self::powershell()
        } else {
            Self::sh()
        }
    }
}

/// `run_command`: run a shell command in the workspace root.
pub struct RunCommand {
    pub shell: Shell,
}

impl Default for RunCommand {
    fn default() -> Self {
        Self {
            shell: Shell::platform_default(),
        }
    }
}

impl Tool for RunCommand {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "run_command",
            description: "Run a shell command in the workspace root and return its exit code \
                and output (stdout, then stderr). The command must finish on its own: there is \
                no input, and any process it starts is stopped when it ends. Long output is \
                shortened to its start and end. Default timeout 120 seconds.",
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": { "type": "string", "description": "The command line to run." },
                    "timeout_seconds": { "type": "integer", "minimum": 1, "description": "Time limit in seconds (at most 1800). Default 120." }
                },
                "required": ["command"],
                "additionalProperties": false
            }),
            permission: PermissionClass::Execute,
        }
    }

    fn execute(&self, args: &Value, ctx: &ToolContext<'_>) -> ToolResult {
        let text = args["command"].as_str().unwrap_or_default();
        if text.trim().is_empty() {
            return ToolResult::error(ErrorKind::InvalidArguments, "the command is empty");
        }
        let timeout = args
            .get("timeout_seconds")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_TIMEOUT_SECS)
            .min(MAX_TIMEOUT_SECS);
        let limited = ToolContext {
            workspace: ctx.workspace,
            cancel: ctx.cancel,
            deadline: ctx
                .deadline
                .min(Instant::now() + Duration::from_secs(timeout)),
        };
        let mut command = Command::new(&self.shell.program);
        command
            .args(&self.shell.args)
            .arg(format!(
                "{}{text}{}",
                self.shell.prelude, self.shell.postlude
            ))
            .current_dir(ctx.workspace.display_root());
        let mut killer = tree_killer();
        match run_captured(command, &limited, killer.as_mut()) {
            Ok(output) => {
                let code = output.code.unwrap_or(-1);
                let body = format!("exit code {code}\n{}", output.combined());
                if code == 0 {
                    ToolResult::ok(body)
                } else {
                    ToolResult::error(ErrorKind::NonZeroExit, body)
                }
            }
            Err(stopped) => stopped,
        }
    }
}

/// The killer for a command's process tree.
fn tree_killer() -> Box<dyn Killer> {
    #[cfg(windows)]
    {
        Box::new(job::JobKiller::default())
    }
    #[cfg(unix)]
    {
        Box::new(group::GroupKiller::default())
    }
    #[cfg(not(any(windows, unix)))]
    {
        Box::new(super::process::ChildKiller)
    }
}

#[cfg(unix)]
mod group {
    //! Process-group control on Unix: the command leads a new group, and the
    //! whole group gets SIGKILL on timeout, on cancel, and when the shell
    //! exits, so descendants cannot hold the output pipes open. Signals are
    //! sent with the `kill` program, which avoids a libc dependency.

    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    use crate::tools::process::Killer;

    #[derive(Default)]
    pub struct GroupKiller {
        group: Option<u32>,
    }

    impl GroupKiller {
        fn kill_group(&self) {
            if let Some(group) = self.group {
                let _ = Command::new("kill")
                    .args(["-KILL", "--", &format!("-{group}")])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }

    impl Killer for GroupKiller {
        fn prepare(&mut self, command: &mut Command) {
            // 0: the child's own pid becomes the group id.
            command.process_group(0);
        }

        fn attach(&mut self, child: &std::process::Child) -> std::io::Result<()> {
            self.group = Some(child.id());
            Ok(())
        }

        fn kill(&mut self, child: &mut std::process::Child) {
            self.kill_group();
            let _ = child.kill();
        }

        fn finish(&mut self) {
            self.kill_group();
        }
    }
}

// `unsafe` is allowed here only: Job Objects, which end a command's whole process
// tree, have no safe API. Each block states why it is sound.
#[cfg(windows)]
#[allow(unsafe_code)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    use crate::tools::process::Killer;

    /// Holds a Job Object that kills its processes when closed.
    #[derive(Default)]
    pub struct JobKiller {
        job: Option<HANDLE>,
    }

    /// Ends `pid` and everything below it by parent process, which also reaches
    /// a process that Windows started outside the job, as it can happen with
    /// Python from the Microsoft Store (K-067). Works only while the parents live.
    fn end_descendants(pid: u32) {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }

    // SAFETY: a job handle is a kernel handle usable from any thread.
    unsafe impl Send for JobKiller {}

    impl Killer for JobKiller {
        fn attach(&mut self, child: &std::process::Child) -> std::io::Result<()> {
            // SAFETY: null attributes and name create an anonymous job; the
            // returned handle is checked and owned by `self` until `drop`.
            let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if job.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            self.job = Some(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION =
                // SAFETY: the struct is plain data; all-zero is a valid value.
                unsafe { std::mem::zeroed() };
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: `job` is a valid job handle and `limits` outlives the
            // call; the size matches the information class.
            let set = unsafe {
                SetInformationJobObject(
                    job,
                    JobObjectExtendedLimitInformation,
                    std::ptr::addr_of!(limits).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if set == 0 {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: both handles are valid: the job above and the child's
            // process handle, which `child` keeps open.
            let assigned = unsafe { AssignProcessToJobObject(job, child.as_raw_handle()) };
            if assigned == 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        }

        fn kill(&mut self, child: &mut std::process::Child) {
            end_descendants(child.id());
            if let Some(job) = self.job {
                // SAFETY: `job` is a valid job handle owned by `self`.
                unsafe { TerminateJobObject(job, 1) };
            }
            let _ = child.kill();
        }

        fn finish(&mut self) {
            if let Some(job) = self.job {
                // SAFETY: `job` is a valid job handle owned by `self`. Ends
                // whatever the command left running so its pipes close.
                unsafe { TerminateJobObject(job, 0) };
            }
        }
    }

    impl Drop for JobKiller {
        fn drop(&mut self) {
            if let Some(job) = self.job.take() {
                // SAFETY: `job` is owned by `self` and closed exactly once.
                // Closing it ends any process still in the job.
                unsafe { CloseHandle(job) };
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;

    fn run_with(dir: &TempDir, args: Value, cancel: &CancellationHandle) -> ToolResult {
        let ws = Workspace::new(dir.path()).unwrap();
        let ctx = ToolContext::new(&ws, cancel, Duration::from_secs(120));
        RunCommand::default().execute(&args, &ctx)
    }

    fn run(dir: &TempDir, args: Value) -> ToolResult {
        run_with(dir, args, &CancellationHandle::new())
    }

    fn process_alive(pid: u32) -> bool {
        let out = Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).contains(&pid.to_string())
    }

    /// A command that starts a long-lived grandchild, records its PID, then
    /// waits.
    const SPAWN_AND_WAIT: &str = "$p = Start-Process -PassThru -NoNewWindow -FilePath ping \
        -ArgumentList '-n','60','127.0.0.1'; $p.Id | Out-File -Encoding ascii pid.txt; \
        Start-Sleep -Seconds 60";

    fn wait_for_pid(dir: &TempDir) -> u32 {
        let path = dir.path().join("pid.txt");
        // Up to 30 s: PowerShell can take seconds to start while the rest of
        // the suite runs in parallel (K-038).
        for _ in 0..600 {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(pid) = text.trim().parse() {
                    return pid;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the command never wrote its grandchild's PID");
    }

    #[test]
    fn runs_in_the_workspace_root_and_reports_the_exit_code() {
        let dir = TempDir::new("cmd");
        let ok = run(
            &dir,
            json!({"command": "(Get-Location).Path; Write-Output 'héllo'"}),
        );
        assert!(ok.ok, "{ok:?}");
        assert!(ok.content.starts_with("exit code 0\n"));
        let root = Workspace::new(dir.path()).unwrap().display_root();
        assert!(
            ok.content.contains(&root.display().to_string()),
            "{}",
            ok.content
        );
        assert!(ok.content.contains("héllo"), "UTF-8 output: {}", ok.content);

        let failed = run(&dir, json!({"command": "Write-Error 'bad'; exit 3"}));
        assert_eq!(failed.error_kind, Some(ErrorKind::NonZeroExit));
        assert!(failed.content.starts_with("exit code 3\n"));
        assert!(failed.content.contains("[stderr]"));
    }

    #[test]
    fn exit_codes_come_from_the_program_not_from_stderr_redirection() {
        let dir = TempDir::new("cmd-exit");
        // Succeeds but writes to stderr, piped through 2>&1: exit code 0.
        let ok = run(
            &dir,
            json!({"command": "cmd /c \"echo progress 1>&2 & echo done\" 2>&1 | Select-Object -Last 5"}),
        );
        assert!(ok.ok, "{ok:?}");
        assert!(ok.content.starts_with("exit code 0\n"), "{}", ok.content);
        // A failing program through a pipeline: its own exit code.
        let failed = run(
            &dir,
            json!({"command": "cmd /c \"exit 4\" 2>&1 | Select-Object -Last 5"}),
        );
        assert!(
            failed.content.starts_with("exit code 4\n"),
            "{}",
            failed.content
        );
        // A failing cmdlet with no program run: exit code 1.
        let cmdlet = run(&dir, json!({"command": "Get-Content no-such-file.txt"}));
        assert!(
            cmdlet.content.starts_with("exit code 1\n"),
            "{}",
            cmdlet.content
        );
        // A trailing comment does not swallow the exit-code line.
        let comment = run(&dir, json!({"command": "cmd /c \"exit 0\" # done"}));
        assert!(comment.ok, "{comment:?}");
        // An explicit exit still wins.
        let explicit = run(&dir, json!({"command": "Write-Output hi; exit 7"}));
        assert!(
            explicit.content.starts_with("exit code 7\n"),
            "{}",
            explicit.content
        );
    }

    #[test]
    fn a_timeout_kills_the_whole_process_tree() {
        let dir = TempDir::new("cmd-timeout");
        let started = Instant::now();
        let dir_ref = &dir;
        let result = std::thread::scope(|s| {
            let handle = s.spawn(|| {
                run(
                    dir_ref,
                    // Long enough for a loaded machine to start PowerShell and
                    // write the grandchild's PID before the timeout (K-038).
                    json!({"command": SPAWN_AND_WAIT, "timeout_seconds": 10}),
                )
            });
            let pid = wait_for_pid(dir_ref);
            (handle.join().unwrap(), pid)
        });
        let (result, pid) = result;
        assert_eq!(result.error_kind, Some(ErrorKind::Timeout));
        assert!(started.elapsed() < Duration::from_secs(40));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!process_alive(pid), "grandchild {pid} survived the timeout");
    }

    #[test]
    fn a_cancel_kills_the_whole_process_tree() {
        let dir = TempDir::new("cmd-cancel");
        let cancel = CancellationHandle::new();
        let (result, pid) = std::thread::scope(|s| {
            let handle = s.spawn(|| run_with(&dir, json!({"command": SPAWN_AND_WAIT}), &cancel));
            let pid = wait_for_pid(&dir);
            cancel.cancel();
            (handle.join().unwrap(), pid)
        });
        assert_eq!(result.error_kind, Some(ErrorKind::Cancelled));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!process_alive(pid), "grandchild {pid} survived the cancel");
    }

    #[test]
    fn background_processes_end_with_the_command() {
        let dir = TempDir::new("cmd-bg");
        let command = "$p = Start-Process -PassThru -NoNewWindow -FilePath ping \
            -ArgumentList '-n','60','127.0.0.1'; $p.Id | Out-File -Encoding ascii pid.txt";
        let result = run(&dir, json!({"command": command}));
        assert!(result.ok, "{result:?}");
        let pid = wait_for_pid(&dir);
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            !process_alive(pid),
            "background process {pid} outlived the command"
        );
    }

    #[test]
    fn the_cmd_shell_works_too() {
        let dir = TempDir::new("cmd-shell");
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(30));
        let tool = RunCommand {
            shell: Shell::cmd(),
        };
        let result = tool.execute(&json!({"command": "echo hi && exit /b 2"}), &ctx);
        assert_eq!(result.error_kind, Some(ErrorKind::NonZeroExit));
        assert!(result.content.starts_with("exit code 2\nhi"));
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;
    use crate::request_queue::CancellationHandle;
    use crate::workspace::test_support::TempDir;
    use crate::workspace::Workspace;

    #[test]
    fn a_timeout_ends_descendants_that_hold_the_pipes() {
        let dir = TempDir::new("cmd-unix");
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(60));
        let started = Instant::now();
        let result = RunCommand { shell: Shell::sh() }.execute(
            &json!({"command": "sleep 30 & sleep 30", "timeout_seconds": 1}),
            &ctx,
        );
        assert_eq!(result.error_kind, Some(ErrorKind::Timeout), "{result:?}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn background_processes_end_with_the_command() {
        let dir = TempDir::new("cmd-unix-bg");
        let ws = Workspace::new(dir.path()).unwrap();
        let cancel = CancellationHandle::new();
        let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(60));
        let started = Instant::now();
        let result = RunCommand { shell: Shell::sh() }
            .execute(&json!({"command": "sleep 30 & echo started"}), &ctx);
        assert!(result.ok, "{result:?}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }
}
