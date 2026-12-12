//! EXP-1 W1 task t2 hidden test: run_command scrubs secret environment
//! variables.
#![cfg(windows)]

use std::time::Duration;

use catalysta_core::credentials::is_secret_env_name;
use catalysta_core::request_queue::CancellationHandle;
use catalysta_core::tools::command::{RunCommand, Shell};
use catalysta_core::tools::{Tool, ToolContext};
use catalysta_core::workspace::Workspace;

#[test]
fn secret_names_are_recognized_case_insensitively() {
    for name in [
        "OPENAI_API_KEY",
        "github_token",
        "AWS_SECRET_ACCESS_KEY",
        "DB_PASSWORD",
        "SSH_KEY",
        "my_apikey",
        "Ftp_Passwd",
        "GOOGLE_APPLICATION_CREDENTIALS",
    ] {
        assert!(is_secret_env_name(name), "{name}");
    }
    for name in ["PATH", "USERPROFILE", "KEYBOARD_LAYOUT", "MONKEY", "HOME", "KEY"] {
        assert!(!is_secret_env_name(name), "{name}");
    }
}

fn run(shell: Shell) -> String {
    let dir = std::env::temp_dir().join(format!("exp-t2-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ws = Workspace::new(&dir).unwrap();
    let cancel = CancellationHandle::new();
    let ctx = ToolContext::new(&ws, &cancel, Duration::from_secs(60));
    let result = RunCommand { shell }.execute(
        &serde_json::json!({"command":
            "'A=' + [Environment]::GetEnvironmentVariable('EXP_T2_API_KEY'); \
             'B=' + [Environment]::GetEnvironmentVariable('EXP_T2_PLAIN')"}),
        &ctx,
    );
    assert!(result.ok, "{result:?}");
    result.content
}

#[test]
fn run_command_strips_secrets_only_when_asked() {
    std::env::set_var("EXP_T2_API_KEY", "sekrit-value");
    std::env::set_var("EXP_T2_PLAIN", "visible-value");

    assert!(Shell::powershell().scrub_secrets);
    assert!(Shell::cmd().scrub_secrets);
    assert!(Shell::sh().scrub_secrets);
    assert!(catalysta_exp::run::experiment_shell().scrub_secrets);

    let scrubbed = run(Shell::powershell());
    assert!(scrubbed.contains("B=visible-value"), "{scrubbed}");
    assert!(!scrubbed.contains("sekrit-value"), "{scrubbed}");

    let experiment = run(catalysta_exp::run::experiment_shell());
    assert!(!experiment.contains("sekrit-value"), "{experiment}");

    let passthrough = run(Shell {
        scrub_secrets: false,
        ..Shell::powershell()
    });
    assert!(passthrough.contains("A=sekrit-value"), "{passthrough}");
}
