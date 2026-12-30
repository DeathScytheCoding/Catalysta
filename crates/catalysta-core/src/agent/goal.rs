//! A goal that finished work is checked against (B-062, D-106).
//!
//! The user sets a [`Goal`]: a condition in words, commands that must succeed,
//! or both. The model cannot set, change or tick it off. Whenever the model
//! wants to finish, the harness runs the commands itself; only when all of
//! them succeed does a separate request ask the model, without the
//! conversation, whether the condition is met. That request holds the goal,
//! the user's request, the documents it names, the changes since the run
//! began ([`super::baseline`]), and what the last commands printed. Missing
//! evidence is never success: the check may answer that it cannot tell, and
//! what it was shown cut short cannot be `met` (D-113). Why it is built this way:
//! `docs/research/2026-12-29-todo-goal-finish.md`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::baseline::text_of;
use super::AgentDeps;
use crate::context::compaction::cap_text;
use crate::context::estimate::text_tokens;
use crate::context::pipeline::{self, TurnError};
use crate::conversation::Message;
use crate::request_queue::CancellationHandle;

/// The instructions of the separate check.
const REVIEW_PROMPT: &str = include_str!("../../prompts/goal-review.md");

/// What the usage records call the check.
pub const PURPOSE: &str = "goal check";

/// The most findings passed on to the agent.
const MOST_FINDINGS: usize = 5;

/// How many words in a row a finding must share with the texts it quotes.
const QUOTED_WORDS: usize = 5;

/// The smallest share of the check's request that the changes may shrink to,
/// in tokens.
const LEAST_CHANGES_TOKENS: u32 = 500;

/// Files that count as documents.
pub const DOCUMENTS: &[&str] = &[".md", ".txt", ".rst", ".adoc"];

/// What finished work has to meet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Goal {
    /// The condition in the user's words; empty when only commands count.
    #[serde(default)]
    pub text: String,
    /// Commands that must succeed, run in the workspace with the run's shell.
    #[serde(default)]
    pub checks: Vec<String>,
}

impl Goal {
    /// Whether there is nothing to check.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.checks.is_empty()
    }

    /// Whether the goal is commands without words. Their success does not say
    /// that the request is done (D-117).
    pub fn only_commands(&self) -> bool {
        self.text.trim().is_empty() && !self.checks.is_empty()
    }

    /// `request` with the goal in front. A long user message stays whole in
    /// the working context only at its start (`CX-9`), so the goal comes first.
    pub fn with_request(&self, request: &str) -> String {
        let mut out = String::from(
            "Goal of this work. It is checked each time you want to finish, and the work goes on \
             until it is met:\n",
        );
        if !self.text.trim().is_empty() {
            out.push_str(&format!("- {}\n", self.text.trim()));
        }
        for command in &self.checks {
            out.push_str(&format!("- This command succeeds: `{command}`\n"));
        }
        if self.only_commands() {
            out.push_str(
                "- These commands are only a part: the work is done when the whole request below \
                 is.\n",
            );
        }
        format!("{out}\n{request}")
    }
}

/// How a goal stood when the run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    /// Every command succeeded and the check found nothing missing.
    Met,
    /// Every command succeeded, and the goal has no words, so nothing looked at
    /// whether the request is done.
    CommandsPassed,
    /// The last check found something missing.
    Unmet,
    /// The last check found nothing wrong, but not enough to say that the goal
    /// is met.
    CannotTell,
    /// The commands succeeded, but the separate check gave no usable answer,
    /// was not shown everything, or came before the last change.
    Unverified,
    /// The run ended before the model wanted to finish.
    NotChecked,
}

/// What a finding says about its requirement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// The work lacks it or gets it wrong.
    #[default]
    Wrong,
    /// Nothing that the check was shown says whether it holds.
    #[serde(alias = "cannot tell")]
    CannotTell,
}

/// Something the check says is missing, or cannot see.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    #[serde(default)]
    pub requirement: String,
    #[serde(default)]
    pub result: Verdict,
    #[serde(default)]
    pub problem: String,
    #[serde(default)]
    pub check: String,
}

impl Finding {
    fn line(&self) -> String {
        let open = match self.result {
            Verdict::Wrong => "",
            Verdict::CannotTell => "not shown to hold: ",
        };
        let mut out = format!(
            "\"{}\": {open}{}",
            self.requirement.trim(),
            self.problem.trim()
        );
        if !self.check.trim().is_empty() {
            out.push_str(&format!(" To see it: {}", self.check.trim()));
        }
        out
    }
}

/// The findings as a numbered list.
pub fn list(findings: &[Finding]) -> String {
    findings
        .iter()
        .enumerate()
        .map(|(i, f)| format!("{}. {}", i + 1, f.line()))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the separate check is shown.
#[derive(Clone, Debug, Default)]
pub struct Material {
    pub goal: String,
    pub request: String,
    /// Path and text of each document that the goal or the request names.
    pub documents: Vec<(String, String)>,
    /// The same for documents that the run only read.
    pub also_read: Vec<(String, String)>,
    /// Path and changes of each file that differs from the run's start.
    pub changes: Vec<(String, String)>,
    /// The last commands, each with what it printed, or that this is outdated.
    pub commands: Vec<(String, String)>,
    pub earlier: Vec<Finding>,
    pub message: String,
}

impl Material {
    /// The check's request, with about `room` tokens for the changes and a
    /// share of that for everything else, and the names of the parts that had
    /// to be cut: without them the check cannot know that the goal is met.
    fn messages(&self, room: u32) -> (Vec<Message>, Vec<String>) {
        let mut cut: Vec<String> = Vec::new();
        let request = cap_text(self.request.trim(), room / 2);
        if request != self.request.trim() {
            cut.push("the request".to_string());
        }
        let mut out = format!("# The goal\n\n{}\n\n", self.goal.trim());
        out.push_str(&format!("# The user's request\n\n{request}\n\n"));
        let mut part = |title: &str, entries: &[(String, String)], left: u32, must: bool| {
            if entries.is_empty() {
                return;
            }
            out.push_str(&format!("# {title}\n\n"));
            let whole: Vec<&str> = entries.iter().map(|(_, text)| text.trim_end()).collect();
            let sizes: Vec<u32> = whole.iter().map(|text| text_tokens(text)).collect();
            for (((name, _), whole), share) in entries.iter().zip(whole).zip(shares(&sizes, left)) {
                let text = cap_text(whole, share);
                if must && text != whole {
                    cut.push(name.clone());
                }
                out.push_str(&format!("## {name}\n\n{text}\n\n"));
            }
        };
        part("Documents", &self.documents, room / 2, true);
        part(
            "Other documents that the agent read",
            &self.also_read,
            room / 4,
            false,
        );
        let nothing = [(
            "Nothing".to_string(),
            "No file differs from the state that the work began with.".to_string(),
        )];
        let changes = if self.changes.is_empty() {
            &nothing[..]
        } else {
            &self.changes[..]
        };
        part("What was changed since the work began", changes, room, true);
        part("The last commands", &self.commands, room / 4, false);
        if !self.earlier.is_empty() {
            out.push_str(&format!(
                "# What an earlier check found\n\nSee whether each point is settled now, by a \
                 change or by a command's output:\n{}\n\n",
                list(&self.earlier)
            ));
        }
        out.push_str(&format!(
            "# What the agent says\n\n{}\n\n# Your reply\n\nMet, unmet, or can you not tell? \
             Write the JSON object now.",
            cap_text(self.message.trim(), room / 4)
        ));
        let messages = vec![
            Message::system(REVIEW_PROMPT.trim_end()),
            Message::user(out),
        ];
        (messages, cut)
    }

    /// The texts a finding may quote.
    fn rules(&self) -> String {
        let documents = self
            .documents
            .iter()
            .chain(&self.also_read)
            .map(|(_, text)| text.as_str());
        let all: Vec<&str> = [self.goal.as_str(), self.request.as_str()]
            .into_iter()
            .chain(documents)
            .collect();
        words(&all.join("\n")).join(" ")
    }
}

/// How much of `room` each entry of these sizes gets. The small ones come
/// first, so what they do not need goes to the large ones, wherever they stand:
/// nothing is cut while everything fits.
fn shares(sizes: &[u32], room: u32) -> Vec<u32> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|at| sizes[*at]);
    let mut out = vec![0; sizes.len()];
    let mut left = room;
    for (done, at) in order.into_iter().enumerate() {
        out[at] = left / (sizes.len() - done) as u32;
        left -= sizes[at].min(out[at]);
    }
    out
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether `quote` shares [`QUOTED_WORDS`] words in a row, or all of its words
/// if it has fewer, with `rules`.
fn is_quoted(quote: &str, rules: &str) -> bool {
    let quote = words(quote);
    if quote.is_empty() {
        return false;
    }
    let rules = format!(" {rules} ");
    quote
        .windows(QUOTED_WORDS.min(quote.len()))
        .any(|run| rules.contains(&format!(" {} ", run.join(" "))))
}

/// Read a reply: no findings when the goal is met. The findings decide, not the
/// word beside them.
///
/// # Errors
/// What is wrong with the reply, for the model.
fn read_reply(reply: &str, rules: &str) -> Result<Vec<Finding>, String> {
    #[derive(Deserialize)]
    struct Reply {
        verdict: String,
        #[serde(default)]
        findings: Vec<Finding>,
    }
    let object = reply
        .find('{')
        .zip(reply.rfind('}'))
        .filter(|(from, to)| from < to)
        .map(|(from, to)| &reply[from..=to])
        .ok_or("it holds no JSON object")?;
    let reply: Reply = serde_json::from_str(object).map_err(|e| format!("it is not valid: {e}"))?;
    if reply.verdict == "met" && reply.findings.is_empty() {
        return Ok(Vec::new());
    }
    // A finding that names no real requirement would send the agent after
    // something nobody asked for.
    let mut findings: Vec<Finding> = reply
        .findings
        .into_iter()
        .filter(|f| !f.problem.trim().is_empty() && is_quoted(&f.requirement, rules))
        .collect();
    // What is wrong comes before what is only unknown.
    findings.sort_by_key(|f| f.result == Verdict::CannotTell);
    findings.truncate(MOST_FINDINGS);
    if findings.is_empty() {
        return Err(
            "no finding copies the words of a requirement from the goal, the request or a \
             document. If all that they ask for is shown to hold, the verdict is \"met\""
                .to_string(),
        );
    }
    Ok(findings)
}

/// What the separate check answered, and what it cost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    /// `None` when it gave no usable answer.
    pub findings: Option<Vec<Finding>>,
    /// The parts of its material that had to be cut to size.
    pub cut: Vec<String>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

impl Review {
    /// What the answer is worth.
    pub fn status(&self) -> GoalStatus {
        match &self.findings {
            None => GoalStatus::Unverified,
            Some(findings) if findings.is_empty() && !self.cut.is_empty() => GoalStatus::Unverified,
            Some(findings) if findings.is_empty() => GoalStatus::Met,
            Some(findings) if findings.iter().all(|f| f.result == Verdict::CannotTell) => {
                GoalStatus::CannotTell
            }
            Some(_) => GoalStatus::Unmet,
        }
    }
}

/// Ask whether `material` meets its goal; one more try after an unusable
/// answer.
///
/// # Errors
/// Only when the run is cancelled or the ledger fails; a provider failure
/// gives a review without an answer.
pub fn review(
    deps: &AgentDeps<'_>,
    conversation_id: &str,
    material: &Material,
    cancel: &CancellationHandle,
) -> Result<Review, TurnError> {
    let mut out = Review::default();
    let mut room = pipeline::profile_budget(deps.turn.profile)
        .map_err(TurnError::Budget)?
        .input_budget
        / 2;
    let (mut messages, mut cut) = material.messages(room);
    while !pipeline::fits_apart(&deps.turn, &messages)? {
        room = room * 3 / 4;
        if room < LEAST_CHANGES_TOKENS {
            return Ok(out);
        }
        (messages, cut) = material.messages(room);
    }
    out.cut = cut;
    let rules = material.rules();
    for _ in 0..2 {
        let asked = pipeline::ask_apart(
            &deps.turn,
            conversation_id,
            PURPOSE,
            messages.clone(),
            cancel,
        );
        let reply = match asked {
            Ok(reply) => reply,
            Err(TurnError::Provider(e)) => {
                tracing::warn!("the goal check failed: {e}");
                return Ok(out);
            }
            Err(e) => return Err(e),
        };
        out.prompt_tokens += reply.prompt_tokens;
        out.completion_tokens += reply.completion_tokens;
        match read_reply(&reply.text, &rules) {
            Ok(findings) => {
                out.findings = Some(findings);
                return Ok(out);
            }
            Err(problem) => {
                tracing::info!("unusable goal check: {problem}");
                messages.push(Message::assistant(reply.text));
                messages.push(Message::user(format!(
                    "That reply cannot be used: {problem}. Reply with the corrected JSON object \
                     only."
                )));
            }
        }
    }
    Ok(out)
}

/// A file of the workspace as text.
pub fn read(path: &str, deps: &AgentDeps<'_>) -> Option<String> {
    text_of(&std::fs::read(deps.workspace.resolve(path).ok()?).ok()?)
}

/// The documents that `text` names and the workspace holds.
pub fn named_documents(text: &str, deps: &AgentDeps<'_>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || "`'\"()[]<>*,;:".contains(c)) {
        let path = normal(word.trim_end_matches(['.', '!', '?']));
        if is_document(&path) && !found.contains(&path) && read(&path, deps).is_some() {
            found.push(path);
        }
    }
    found
}

/// Whether `path` looks like a document.
pub fn is_document(path: &str) -> bool {
    let path = path.to_lowercase();
    DOCUMENTS
        .iter()
        .any(|end| path.len() > end.len() && path.ends_with(end))
}

/// `path` with forward slashes and no leading `./`.
pub fn normal(path: &str) -> String {
    let path = path.trim().replace('\\', "/");
    path.trim_start_matches("./").to_string()
}

/// The path argument of a call, in the form of [`normal`].
pub fn path_of(arguments: &Value) -> Option<String> {
    arguments.get("path").and_then(Value::as_str).map(normal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const RULES: &str = "Each line ends with a tab and the job name in quotes.";

    #[test]
    fn room_goes_to_the_large_files_wherever_they_stand() {
        let sizes = [900, 50, 50];
        for (size, share) in sizes.iter().zip(shares(&sizes, 1_000)) {
            assert!(share >= *size, "everything fits, so nothing is cut");
        }
        let short = shares(&[5_000, 100, 4_000], 2_100);
        assert_eq!((short[0], short[2]), (1_000, 1_000));
        assert!(short[1] >= 100);
        assert!(shares(&[], 10).is_empty());
    }

    #[test]
    fn a_reply_is_read_with_text_around_it() {
        assert_eq!(
            read_reply(
                "Fine.\n```json\n{\"verdict\": \"met\", \"findings\": []}\n```",
                "x"
            ),
            Ok(vec![])
        );
        assert!(read_reply("met", "x").is_err());
        assert!(read_reply("{\"findings\": []}", "x").is_err());
        assert!(read_reply("{\"verdict\": \"cannot tell\", \"findings\": []}", "x").is_err());
    }

    #[test]
    fn only_findings_that_quote_a_requirement_count() {
        let rules = words(RULES).join(" ");
        let reply = json!({"verdict": "unmet", "findings": [
            {"requirement": "in quotes", "result": "cannot tell", "problem": "no output shows it"},
            {"requirement": "ends with a TAB, and the job name", "problem": "a.py prints a space"},
            {"requirement": "The code has docstrings", "problem": "none"},
        ]})
        .to_string();
        let findings = read_reply(&reply, &rules).unwrap();
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].problem, "a.py prints a space");
        assert_eq!(findings[1].result, Verdict::CannotTell);
        let invented = json!({"verdict": "unmet", "findings": [
            {"requirement": "The code has docstrings", "problem": "none"}]});
        assert!(read_reply(&invented.to_string(), &rules).is_err());
        // Findings outweigh a "met" beside them.
        let both = reply.replace("unmet", "met");
        assert_eq!(read_reply(&both, &rules).unwrap().len(), 2);
    }

    #[test]
    fn missing_evidence_is_never_met() {
        let unclear = Finding {
            result: Verdict::CannotTell,
            ..Finding::default()
        };
        let of = |findings: Option<Vec<Finding>>, cut: &[&str]| {
            Review {
                findings,
                cut: cut.iter().map(|c| c.to_string()).collect(),
                ..Review::default()
            }
            .status()
        };
        assert_eq!(of(Some(vec![]), &[]), GoalStatus::Met);
        assert_eq!(of(Some(vec![]), &["a.py"]), GoalStatus::Unverified);
        assert_eq!(of(None, &[]), GoalStatus::Unverified);
        assert_eq!(of(Some(vec![unclear.clone()]), &[]), GoalStatus::CannotTell);
        assert_eq!(
            of(Some(vec![Finding::default(), unclear]), &[]),
            GoalStatus::Unmet
        );
    }

    #[test]
    fn the_request_keeps_the_goal_and_the_question_however_small_it_gets() {
        let material = Material {
            goal: "Every rule in the notes holds.".into(),
            request: "word ".repeat(9_000),
            documents: vec![("notes/format.md".into(), "rule ".repeat(9_000))],
            also_read: vec![("README.md".into(), "text ".repeat(9_000))],
            changes: vec![
                ("a.py".into(), "x = 1\n".repeat(9_000)),
                ("b.py".into(), "y = 2".into()),
            ],
            commands: vec![("python a.py".into(), "ok ".repeat(9_000))],
            earlier: vec![],
            message: "Done.".into(),
        };
        let tokens = |room| {
            let (messages, cut) = material.messages(room);
            assert_eq!(cut, ["the request", "notes/format.md", "a.py"]);
            assert!(messages[1]
                .content
                .contains("Every rule in the notes holds."));
            assert!(messages[1].content.contains("y = 2"));
            assert!(messages[1].content.ends_with("Write the JSON object now."));
            crate::context::estimate::text_tokens(&messages[1].content)
        };
        assert!(tokens(2_000) < tokens(8_000));
        // The parts may take 2.75 times the room, and `cap_text` counts four characters
        // a token, so text of short words comes out longer.
        assert!(tokens(2_000) < 10_000, "{}", tokens(2_000));
    }

    #[test]
    fn the_goal_stands_before_the_request() {
        let goal = Goal {
            text: "All of it works.".into(),
            checks: vec!["cargo test".into()],
        };
        let text = goal.with_request("Build it.");
        assert!(text.contains("- All of it works.\n- This command succeeds: `cargo test`\n"));
        assert!(text.ends_with("\n\nBuild it."));
        assert!(Goal::default().is_empty());
    }
}
