//! How a run finishes: `todo_write`, `attempt_final` and the check of the goal
//! (B-060 to B-062, D-104 to D-106; `TL-7`).
//!
//! Both are harness tools: they touch no file, so the agent loop runs them
//! itself instead of the registry, like the context tools. The model finishes
//! with `attempt_final`, or by answering without a tool call; small models do
//! both, so [`Finish`] judges both alike:
//!
//! 1. An unfinished todo list sends the model back, at most
//!    [`MOST_TODO_REFUSALS`] times.
//! 2. A goal is checked ([`super::goal`]). What is missing goes to the model
//!    as a note and the run goes on, at most [`MOST_GOAL_REFUSALS`] times. When
//!    it is met after a bare reply, the model is asked to submit; the check is
//!    not repeated unless something changed or ran since.
//! 3. Without either, a bare reply after changed files is questioned once:
//!    it often announces work instead of ending it.
//!
//! The limits end the refusals, never the run's own limits: a run that cannot
//! meet its goal ends as finished with the goal `unmet`, and its report says so.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use super::goal::{self, Finding, Goal, GoalStatus, Material};
use super::AgentDeps;
use crate::context::compaction::cap_text;
use crate::context::pipeline::TurnError;
use crate::context::todo::{self, TODO_WRITE};
use crate::context::{ItemKind, LedgerItem, LedgerStore};
use crate::conversation::models::ToolCall;
use crate::request_queue::CancellationHandle;
use crate::tools::{ErrorKind, ToolContext, ToolResult};

/// The tool that submits finished work.
pub const ATTEMPT_FINAL: &str = "attempt_final";

/// After how many steps with changed files, and no update, the agent is asked
/// to bring its todo list up to date. Agents tend to finish several entries
/// before they tick any off (D-111).
pub const NUDGE_AFTER: u32 = 5;

/// How often an unfinished todo list may send the model back.
pub const MOST_TODO_REFUSALS: u32 = 2;

/// How often an unmet goal may send the model back.
pub const MOST_GOAL_REFUSALS: u32 = 5;

/// Wanting to finish this often in a row with nothing done in between ends
/// the refusals.
const MOST_IDLE: u32 = 2;

/// How many of the last commands, and how many documents, the check is shown.
const MOST_COMMANDS: usize = 8;
const MOST_DOCUMENTS: usize = 6;

const FILE_CHANGE_TOOLS: &[&str] = &["edit_file", "write_file", "delete_file"];

const SENDER: &str = "[Automatic note from Catalysta, not from the user]";

/// What a run offers and checks around its end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FinishOptions {
    /// Offer `todo_write` and `attempt_final`.
    pub tools: bool,
    /// Ask for an update of the todo list once this many steps have changed
    /// files without one; 0 for never. See [`NUDGE_AFTER`].
    pub nudge_after: u32,
    /// Check finished work against this goal, with or without the tools.
    pub goal: Option<Goal>,
}

/// One successful `todo_write`, to see whether the list went stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoUpdate {
    /// Steps since the update before it, and how many of them changed files.
    pub steps: u32,
    pub changed_steps: u32,
    /// Entries that this update completed: more than one means that the list
    /// lagged behind the work.
    pub completed: u32,
    /// Whether the agent had been asked for it.
    pub asked: bool,
}

/// What happened around the run's end, for its record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishReport {
    /// Whether the run ended with an accepted `attempt_final`. Without a user
    /// present it is accepted automatically.
    pub submitted: bool,
    /// The successful `todo_write` calls, in order.
    pub todo_updates: Vec<TodoUpdate>,
    /// Requests that asked for an update of the list.
    pub todo_nudges: u32,
    /// Entries open in the todo list when the model last wanted to finish.
    pub todo_open: u32,
    /// Times the model wanted to finish and was sent back: by the todo list,
    /// by the goal, and by the request to submit after a bare reply.
    pub todo_refusals: u32,
    pub goal_refusals: u32,
    pub reply_questions: u32,
    /// Separate checks of the goal, and their tokens, which are part of the
    /// run's total.
    pub goal_reviews: u32,
    pub review_prompt_tokens: u64,
    pub review_completion_tokens: u64,
    /// The time the goal took: its commands and the separate checks.
    #[serde(with = "super::duration_secs")]
    pub review_time: Duration,
    /// `None` when the run has no goal.
    pub goal: Option<GoalStatus>,
    /// What the last check found missing.
    pub findings: Vec<Finding>,
}

/// The definitions of both tools.
pub fn tool_definitions() -> Vec<Value> {
    let define = |name: &str, description: &str, parameters: Value| {
        json!({
            "type": "function",
            "function": { "name": name, "description": description, "parameters": parameters }
        })
    };
    vec![
        define(
            TODO_WRITE,
            "Write your todo list for work with three or more parts. Each call replaces the \
             whole list, so always send every entry; the saved list is shown to you with \
             every request. Keep one entry in_progress, and mark an \
             entry completed only after a check of it has passed, and right then: this call can \
             go in the same turn as your next one. Add what you discover, and \
             leave out what is no longer needed. Not for a question or a single small change.",
            todo::parameters(),
        ),
        define(
            ATTEMPT_FINAL,
            "Submit the finished work and end. Call it only when every part of the request \
             works, and alone; only a last todo_write may go with it. An unfinished todo list \
             or an unmet goal sends you back to work.",
            final_parameters(),
        ),
    ]
}

fn final_parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "message": {
                "type": "string",
                "description": "The complete answer for the user: what you changed, which checks \
                    ran and their results, and what is untested or still open."
            }
        },
        "required": ["message"],
        "additionalProperties": false
    })
}

/// Whether the agent loop runs the tool `name` itself.
pub fn is_finish_tool(name: &str) -> bool {
    matches!(name, TODO_WRITE | ATTEMPT_FINAL)
}

/// Run `todo_write`: save the list in place of the earlier one.
pub fn todo_write(ledger: &dyn LedgerStore, conversation_id: &str, call: &ToolCall) -> ToolResult {
    let entries = match todo::parse(&call.arguments) {
        Ok(entries) => entries,
        Err(problem) => return ToolResult::error(ErrorKind::InvalidArguments, problem),
    };
    match ledger.save_todo_list(conversation_id, &entries) {
        Ok(()) => ToolResult::ok(todo::summary(&entries)),
        Err(e) => ToolResult::error(ErrorKind::Io, format!("the list was not saved: {e}")),
    }
}

/// The message of an `attempt_final` call.
///
/// # Errors
/// The result for the model when there is none.
pub fn final_message(call: &ToolCall) -> Result<String, ToolResult> {
    let refuse = |problem: String| ToolResult::error(ErrorKind::InvalidArguments, problem);
    crate::tools::schema::validate(&final_parameters(), &call.arguments).map_err(refuse)?;
    match call.arguments["message"].as_str().map(str::trim) {
        Some(message) if !message.is_empty() => Ok(message.to_string()),
        _ => Err(refuse("the message is empty".to_string())),
    }
}

/// Why none of a turn's calls may run: `attempt_final` stands beside a call
/// whose result the model has not seen (`TL-7`).
pub fn mixed_final(calls: &[ToolCall]) -> Option<ToolResult> {
    let of = |name: &str| calls.iter().filter(|c| c.function_name == name).count();
    let finals = of(ATTEMPT_FINAL);
    if finals == 0 || finals + of(TODO_WRITE) == calls.len() && finals == 1 {
        return None;
    }
    Some(ToolResult::error(
        ErrorKind::Denied,
        format!(
            "nothing in this turn was run: {ATTEMPT_FINAL} goes alone. Make the other calls \
             first, read their results, and then submit"
        ),
    ))
}

/// Whether the model may finish.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judgement {
    Accept,
    /// Go on, with this note.
    GoOn(String),
}

/// Judges each time the model wants to finish.
pub struct Finish<'a> {
    options: &'a FinishOptions,
    request: &'a str,
    pub report: FinishReport,
    changed: Vec<String>,
    /// Documents that the run read and did not write.
    read: Vec<String>,
    commands: Vec<(String, String)>,
    /// Whether anything ran or changed since the last refusal over the goal.
    worked: bool,
    idle: u32,
    /// The todo list's entries that were completed at its last update, and the
    /// steps since: all, and those that changed files.
    completed: Vec<String>,
    steps: u32,
    changed_steps: u32,
    /// Whether the current step changed a file, or updated the list.
    changed_now: bool,
    updated_now: bool,
    asked: bool,
}

impl<'a> Finish<'a> {
    pub fn new(options: &'a FinishOptions, request: &'a str) -> Self {
        let goal = options.goal.as_ref().filter(|g| !g.is_empty());
        Self {
            options,
            request,
            report: FinishReport {
                submitted: false,
                todo_updates: Vec::new(),
                todo_nudges: 0,
                todo_open: 0,
                todo_refusals: 0,
                goal_refusals: 0,
                reply_questions: 0,
                goal_reviews: 0,
                review_prompt_tokens: 0,
                review_completion_tokens: 0,
                review_time: Duration::ZERO,
                goal: goal.map(|_| GoalStatus::NotChecked),
                findings: Vec::new(),
            },
            changed: Vec::new(),
            read: Vec::new(),
            commands: Vec::new(),
            worked: true,
            idle: 0,
            completed: Vec::new(),
            steps: 0,
            changed_steps: 0,
            changed_now: false,
            updated_now: false,
            asked: false,
        }
    }

    /// Take in a finished call.
    pub fn observe(&mut self, call: &ToolCall, result: &ToolResult) {
        let tool = call.function_name.as_str();
        let ran = result.error_kind.is_none();
        if tool == "run_command" {
            let refused = matches!(
                result.error_kind,
                Some(ErrorKind::InvalidArguments | ErrorKind::Denied)
            );
            if let (Some(command), false) = (call.arguments["command"].as_str(), refused) {
                self.worked = true;
                self.commands
                    .push((command.to_string(), result.to_model_text()));
                if self.commands.len() > MOST_COMMANDS {
                    self.commands.remove(0);
                }
            }
            return;
        }
        if tool == TODO_WRITE {
            if ran {
                self.list_updated(call);
            }
            return;
        }
        let Some(path) = goal::path_of(&call.arguments).filter(|_| ran) else {
            return;
        };
        if FILE_CHANGE_TOOLS.contains(&tool) {
            self.changed_now = true;
            self.worked = true;
            // What ran before the change says nothing about the work as it is.
            self.commands.clear();
            self.read.retain(|p| *p != path);
            if !self.changed.contains(&path) {
                self.changed.push(path);
            }
        } else if tool == "read_file"
            && goal::is_document(&path)
            && !self.changed.contains(&path)
            && !self.read.contains(&path)
        {
            self.read.push(path);
        }
    }

    fn list_updated(&mut self, call: &ToolCall) {
        let completed: Vec<String> = todo::parse(&call.arguments)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.status == todo::Status::Completed)
            .map(|e| e.text)
            .collect();
        let newly = completed.iter().filter(|t| !self.completed.contains(t));
        self.report.todo_updates.push(TodoUpdate {
            steps: self.steps,
            changed_steps: self.changed_steps,
            completed: newly.count() as u32,
            asked: self.asked,
        });
        self.completed = completed;
        self.updated_now = true;
        self.asked = false;
    }

    /// Take in the end of a step's calls. Returns a line for the next request,
    /// beside the list, while the list lags behind the changes.
    pub fn end_step(&mut self) -> Option<String> {
        let changed = std::mem::take(&mut self.changed_now);
        if std::mem::take(&mut self.updated_now) {
            self.steps = 0;
            self.changed_steps = 0;
            return None;
        }
        self.steps += 1;
        self.changed_steps += u32::from(changed);
        let after = self.options.nudge_after;
        // Without a list there is nothing to update.
        if after == 0 || self.report.todo_updates.is_empty() || self.changed_steps < after {
            return None;
        }
        self.asked = true;
        self.report.todo_nudges += 1;
        Some(format!(
            "[{} steps have changed files since you updated this list. If an entry is done or \
             you have moved on, send {TODO_WRITE} now, in the same turn as your next call.]",
            self.changed_steps
        ))
    }

    /// Judge the model's wish to finish with `message`; `bare` when it only
    /// stopped calling tools.
    ///
    /// # Errors
    /// When the run is cancelled or the ledger fails.
    pub fn judge(
        &mut self,
        deps: &AgentDeps<'_>,
        conversation_id: &str,
        message: &str,
        bare: bool,
        timeout: Duration,
        cancel: &CancellationHandle,
    ) -> Result<Judgement, TurnError> {
        if self.options.tools {
            if let Some(note) = self.open_todos(deps, conversation_id)? {
                return Ok(Judgement::GoOn(note));
            }
        }
        if let Some(goal) = self.options.goal.as_ref().filter(|g| !g.is_empty()) {
            let started = Instant::now();
            let judged = self.check_goal(deps, conversation_id, goal, message, timeout, cancel);
            self.report.review_time += started.elapsed();
            let judged = judged?;
            if judged != Judgement::Accept {
                return Ok(judged);
            }
            // The goal holds: `attempt_final` ends the work. A model that
            // stops once more without it is done all the same.
            if bare
                && self.options.tools
                && self.report.goal == Some(GoalStatus::Met)
                && self.report.reply_questions == 0
            {
                self.report.reply_questions += 1;
                return Ok(Judgement::GoOn(format!(
                    "{SENDER} The goal is met. Call {ATTEMPT_FINAL} now with your message for \
                     the user."
                )));
            }
        } else if self.options.tools
            && bare
            && !self.changed.is_empty()
            && self.report.reply_questions == 0
        {
            self.report.reply_questions += 1;
            return Ok(Judgement::GoOn(format!(
                "{SENDER} Your last reply called no tool. If a part of the request is still open, \
                 go on with it now. If every part works, call {ATTEMPT_FINAL} with your message \
                 for the user."
            )));
        }
        self.report.submitted = !bare;
        Ok(Judgement::Accept)
    }

    /// The note about an unfinished list, if it is to send the model back.
    fn open_todos(
        &mut self,
        deps: &AgentDeps<'_>,
        conversation_id: &str,
    ) -> Result<Option<String>, TurnError> {
        let saved = deps
            .turn
            .ledger
            .todo_list(conversation_id)
            .map_err(|e| TurnError::Storage(e.to_string()))?;
        let open = todo::open(&saved);
        self.report.todo_open = open.len() as u32;
        if open.is_empty() || self.report.todo_refusals >= MOST_TODO_REFUSALS {
            return Ok(None);
        }
        self.report.todo_refusals += 1;
        Ok(Some(format!(
            "{SENDER} Not finished yet: these entries of your todo list are open.\n{}\nTake the \
             first one: finish it and check it. If it is already done or no longer needed, \
             update the list with {TODO_WRITE}. Submit when no entry is open.",
            todo::render(&open)
        )))
    }

    fn check_goal(
        &mut self,
        deps: &AgentDeps<'_>,
        conversation_id: &str,
        goal: &Goal,
        message: &str,
        timeout: Duration,
        cancel: &CancellationHandle,
    ) -> Result<Judgement, TurnError> {
        // A goal that was met stays met until something changes or runs.
        if !self.worked && self.report.goal == Some(GoalStatus::Met) {
            return Ok(Judgement::Accept);
        }
        if !self.worked {
            self.idle += 1;
            if self.idle >= MOST_IDLE {
                return Ok(Judgement::Accept);
            }
            return Ok(self.unmet(
                "The goal is still not met, and nothing was changed or run since the last check. \
                 What it found:"
                    .to_string(),
            ));
        }
        self.idle = 0;
        let earlier = std::mem::take(&mut self.report.findings);
        for command in &goal.checks {
            if let Some(output) = failed_check(deps, command, timeout, cancel)? {
                self.report.findings.push(Finding {
                    requirement: format!("this command succeeds: {command}"),
                    problem: format!("it failed with\n{output}"),
                    check: String::new(),
                });
            }
        }
        if !self.report.findings.is_empty() {
            return Ok(self.unmet("The goal is not met yet:".to_string()));
        }
        if goal.text.trim().is_empty() {
            return Ok(self.met());
        }
        let review = goal::review(
            deps,
            conversation_id,
            &self.material(deps, goal, message, earlier, cancel),
            cancel,
        )?;
        self.report.goal_reviews += 1;
        self.report.review_prompt_tokens += review.prompt_tokens;
        self.report.review_completion_tokens += review.completion_tokens;
        match review.findings {
            None => {
                self.report.goal = Some(GoalStatus::Unverified);
                Ok(Judgement::Accept)
            }
            Some(findings) if findings.is_empty() => Ok(self.met()),
            Some(findings) => {
                self.report.findings = findings;
                Ok(self.unmet(
                    "The goal is not met yet. A separate check read your changes and found:"
                        .to_string(),
                ))
            }
        }
    }

    fn met(&mut self) -> Judgement {
        self.report.goal = Some(GoalStatus::Met);
        self.worked = false;
        Judgement::Accept
    }

    /// Send the model back with what is missing, or give up on the goal.
    fn unmet(&mut self, opening: String) -> Judgement {
        self.report.goal = Some(GoalStatus::Unmet);
        if self.report.goal_refusals >= MOST_GOAL_REFUSALS {
            return Judgement::Accept;
        }
        self.report.goal_refusals += 1;
        self.worked = false;
        let again = if self.options.tools {
            format!("call {ATTEMPT_FINAL} again")
        } else {
            "reply with your summary again".to_string()
        };
        Judgement::GoOn(format!(
            "{SENDER} {opening}\n{}\nSee each point for yourself by running the program, fix what \
             is wrong, and then {again}. If a point is mistaken, run an example that shows it \
             and say so in your message.",
            goal::list(&self.report.findings)
        ))
    }

    fn material(
        &self,
        deps: &AgentDeps<'_>,
        goal: &Goal,
        message: &str,
        earlier: Vec<Finding>,
        cancel: &CancellationHandle,
    ) -> Material {
        let mut documents = goal::named_documents(self.request, deps);
        for path in &self.read {
            if !documents.contains(path) {
                documents.push(path.clone());
            }
        }
        documents.retain(|path| !self.changed.contains(path));
        documents.truncate(MOST_DOCUMENTS);
        Material {
            goal: goal.text.clone(),
            request: self.request.to_string(),
            documents: documents
                .into_iter()
                .filter_map(|path| goal::read(&path, deps).map(|text| (path, text)))
                .collect(),
            changes: self
                .changed
                .iter()
                .map(|path| (path.clone(), goal::changes_to(path, deps, cancel)))
                .collect(),
            commands: self.commands.clone(),
            earlier,
            message: message.to_string(),
        }
    }
}

/// What the separate check of a goal says about a finished run, made again from
/// its ledger and its folder (K-069). `items` give the request, the files
/// changed, the documents read, the last commands and the last message; `deps`
/// give the folder and the model, and a ledger that takes the new usage.
///
/// # Errors
/// When the ledger holds no request, is not readable, or the run is cancelled.
pub fn recheck(
    deps: &AgentDeps<'_>,
    conversation_id: &str,
    items: &[LedgerItem],
    goal: &Goal,
    cancel: &CancellationHandle,
) -> Result<goal::Review, TurnError> {
    let request = items
        .iter()
        .find(|i| i.kind == ItemKind::UserMessage)
        .map(|i| i.content.clone())
        .ok_or_else(|| TurnError::Storage("the ledger holds no request".to_string()))?;
    let options = FinishOptions::default();
    let mut finish = Finish::new(&options, &request);
    let results: HashMap<&str, &str> = items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .filter_map(|i| Some((i.refs.first()?.as_str(), i.content.as_str())))
        .collect();
    let mut message = String::new();
    for item in items {
        match item.kind {
            ItemKind::AssistantMessage if !item.content.trim().is_empty() => {
                message.clone_from(&item.content);
            }
            ItemKind::ToolCall => {
                let calls: Vec<ToolCall> = serde_json::from_str(&item.content)
                    .map_err(|e| TurnError::Storage(format!("a tool call: {e}")))?;
                for call in &calls {
                    if call.function_name == ATTEMPT_FINAL {
                        if let Ok(submitted) = final_message(call) {
                            message = submitted;
                        }
                    }
                    if let Some(result) = results.get(call.id.as_str()) {
                        finish.observe(call, &ToolResult::from_model_text(result));
                    }
                }
            }
            _ => {}
        }
    }
    let material = finish.material(deps, goal, &message, Vec::new(), cancel);
    goal::review(deps, conversation_id, &material, cancel)
}

/// How much of a failed command's output the model is shown, in tokens.
const FAILED_OUTPUT_TOKENS: u32 = 600;

/// Run a command of the goal as the harness: what it printed if it failed.
fn failed_check(
    deps: &AgentDeps<'_>,
    command: &str,
    timeout: Duration,
    cancel: &CancellationHandle,
) -> Result<Option<String>, TurnError> {
    let call = ToolCall {
        id: crate::context::new_id("chk"),
        function_name: "run_command".to_string(),
        arguments: json!({ "command": command }),
    };
    let ctx = ToolContext::new(deps.workspace, cancel, timeout);
    let result = deps.registry.call(&call, &ctx);
    match result.error_kind {
        None => Ok(None),
        Some(ErrorKind::Cancelled) => Err(TurnError::Cancelled),
        Some(_) => Ok(Some(cap_text(
            &result.to_model_text(),
            FAILED_OUTPUT_TOKENS,
        ))),
    }
}
