//! The system prompt that the app and the experiments send (`SP-1`, `SP-8`,
//! D-095).
//!
//! There is one text, `prompts/agent-small.md`. Lines of the form
//! `{{with tools}}`, `{{without tools}}` and `{{always}}` say for which requests
//! the lines after them are, so a chat without tools is not told about tools.
//! `{{with finish tools}}` and `{{without finish tools}}` tell agents with and
//! without the todo list and `attempt_final` apart (B-061).
//! The Environment section is filled in from the real system.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::context::{ItemKind, LedgerStore, NewItem};
use crate::tools::command::Shell;

/// The text with its markers.
const AGENT_SMALL: &str = include_str!("../prompts/agent-small.md");

const SECONDS_PER_DAY: u64 = 86_400;

/// What the prompt tells an agent that has tools about where it works.
#[derive(Clone, Copy, Debug)]
pub struct ToolEnvironment<'a> {
    /// The workspace root, which relative paths start from, as shown to the
    /// model.
    pub workspace: &'a str,
    /// The shell that `run_command` uses.
    pub shell: &'a Shell,
    /// Whether `todo_write` and `attempt_final` are offered.
    pub finish_tools: bool,
}

/// The system prompt: with `tools`, the coding agent's; without, the one for a
/// chat that offers no tools. `date` is left out when there is none, so that
/// runs of an experiment on different days send the same text.
pub fn system_prompt(tools: Option<ToolEnvironment<'_>>, date: Option<&str>) -> String {
    let date = date.map_or_else(String::new, |date| format!(" Date: {date}."));
    let mut shown = true;
    let mut out = String::new();
    for line in AGENT_SMALL.lines() {
        match line {
            "{{always}}" => shown = true,
            "{{with tools}}" => shown = tools.is_some(),
            "{{without tools}}" => shown = tools.is_none(),
            "{{with finish tools}}" => shown = tools.is_some_and(|t| t.finish_tools),
            "{{without finish tools}}" => shown = tools.is_some_and(|t| !t.finish_tools),
            _ if shown => {
                out.push_str(line);
                out.push('\n');
            }
            _ => {}
        }
    }
    let out = out.replace("{{os}}", os_name()).replace("{{date}}", &date);
    match tools {
        Some(environment) => out
            .replace("{{shell}}", &shell_note(environment.shell))
            .replace("{{workspace}}", environment.workspace),
        None => out,
    }
}

/// Record `text` as the pinned system item that opens a conversation. A
/// conversation that already holds something is left as it is, because servers
/// accept a system message only at the start.
///
/// # Errors
/// When the ledger cannot be read or written.
pub fn open_conversation(
    ledger: &dyn LedgerStore,
    conversation_id: &str,
    run_id: &str,
    text: &str,
) -> anyhow::Result<()> {
    if ledger.items(conversation_id)?.is_empty() {
        ledger.append_item(NewItem::new(
            conversation_id,
            run_id,
            0,
            ItemKind::System,
            text,
        ))?;
    }
    Ok(())
}

fn os_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    }
}

/// The shell's name, and for Windows PowerShell the syntax that models get
/// wrong most often.
fn shell_note(shell: &Shell) -> String {
    match shell.program.as_str() {
        "powershell" => "Windows PowerShell 5.1. Separate commands with `;` (`&&` and `||` do not \
             exist). Use `Select-Object -Last 20` for `tail` and `Select-String` for `grep`."
            .to_string(),
        "cmd" => "Windows cmd.exe.".to_string(),
        other => format!("{other}."),
    }
}

/// Today's date (UTC) as `YYYY-MM-DD`.
pub fn today() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() / SECONDS_PER_DAY);
    date_of(days)
}

/// The date `days` after 1970-01-01, in the Gregorian calendar.
fn date_of(days: u64) -> String {
    let is_leap = |year: u64| year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let mut left = days;
    let mut year = 1970;
    loop {
        let length = if is_leap(year) { 366 } else { 365 };
        if left < length {
            break;
        }
        left -= length;
        year += 1;
    }
    let february = if is_leap(year) { 29 } else { 28 };
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if left < length {
            break;
        }
        left -= length;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}", left + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{estimate, MemoryLedgerStore};
    use crate::tools::builtin_registry;

    fn agent_prompt(shell: &Shell) -> String {
        let workspace = "/work/project";
        agent_prompt_with(shell, workspace, true)
    }

    fn agent_prompt_with(shell: &Shell, workspace: &str, finish_tools: bool) -> String {
        let environment = ToolEnvironment {
            workspace,
            shell,
            finish_tools,
        };
        system_prompt(Some(environment), Some("2026-12-26"))
    }

    #[test]
    fn an_agent_without_the_finish_tools_ends_with_a_reply() {
        let with = agent_prompt(&Shell::sh());
        let without = agent_prompt_with(&Shell::sh(), "/work/project", false);
        for name in ["todo_write", "attempt_final"] {
            assert!(with.contains(name) && !without.contains(name), "{name}");
        }
        assert!(without.contains("Then reply without tool calls"));
        assert!(!with.contains("reply without tool calls"));
    }

    #[test]
    fn no_marker_or_blank_is_left_in_either_prompt() {
        for text in [
            agent_prompt(&Shell::sh()),
            agent_prompt_with(&Shell::sh(), "/work/project", false),
            system_prompt(None, Some("2026-12-26")),
        ] {
            assert!(!text.contains("{{") && !text.contains("}}"), "{text}");
            assert!(!text.contains("\n\n\n"), "{text}");
            assert!(text.contains("Date: 2026-12-26."));
        }
    }

    #[test]
    fn the_agent_is_told_its_workspace_and_shell() {
        let text = agent_prompt(&Shell::powershell());
        assert!(text.contains("- Workspace: /work/project\n"));
        assert!(text.contains("PowerShell 5.1") && text.contains("Select-String"));
        assert!(!agent_prompt(&Shell::sh()).contains("PowerShell"));
        let undated = system_prompt(None, None);
        assert!(!undated.contains("Date") && undated.contains(os_name()));
    }

    #[test]
    fn only_tools_that_every_agent_has_are_named() {
        let registry = builtin_registry(Shell::sh());
        let mut known = registry.names();
        known.extend(["todo_write", "attempt_final", "in_progress"]);
        let text = agent_prompt(&Shell::sh());
        let named: Vec<&str> = text
            .split(|c: char| !(c.is_ascii_lowercase() || c == '_'))
            .filter(|word| word.contains('_'))
            .collect();
        assert!(named.contains(&"edit_file") && named.contains(&"write_file"));
        for name in named {
            assert!(known.contains(&name), "{name} is not offered");
        }
    }

    #[test]
    fn a_chat_without_tools_is_not_told_about_them() {
        let text = system_prompt(None, Some("2026-12-26"));
        assert!(text.contains("This chat has no tools"));
        for word in ["edit_file", "write_file", "# Working", "Workspace", "Shell"] {
            assert!(!text.contains(word), "{word}");
        }
        assert!(text.contains("# The request") && text.contains("# Older context"));
        assert!(!agent_prompt(&Shell::sh()).contains("This chat has no tools"));
    }

    #[test]
    fn only_a_new_conversation_gets_the_prompt() {
        let ledger = MemoryLedgerStore::default();
        let id = ledger.create_conversation("chat").unwrap().id;
        open_conversation(&ledger, &id, "r1", "be brief").unwrap();
        open_conversation(&ledger, &id, "r2", "be long").unwrap();
        let items = ledger.items(&id).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, ItemKind::System);
        assert_eq!(items[0].content, "be brief");
    }

    #[test]
    fn the_prompt_stays_small() {
        let tokens = estimate::text_tokens(&agent_prompt(&Shell::powershell()));
        assert!(tokens <= 750, "{tokens} tokens");
    }

    #[test]
    fn dates_follow_the_calendar() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(11_016), "2000-02-29");
        assert_eq!(date_of(11_017), "2000-03-01");
        assert_eq!(date_of(20_813), "2026-12-26");
        assert_eq!(date_of(20_819), "2027-01-01");
    }
}
