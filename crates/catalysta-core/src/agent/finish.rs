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
//! A run that never wants to finish would never be checked, so its goal is also
//! checked once when little of its time is left ([`Finish::low_time`], D-115).
//! What a check found open stands at the end of every request until the next
//! one ([`Finish::open_findings`]), where no compaction reaches it.
//!
//! The limits end the refusals, never the run's own limits: a run that cannot
//! meet its goal ends as finished with the goal `unmet`, and its report says so.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use super::baseline::{is_data, Baseline, Versions};
use super::goal::{self, Finding, Goal, GoalStatus, Material, Verdict};
use super::AgentDeps;
use crate::context::compaction::cap_text;
use crate::context::pipeline::TurnError;
use crate::context::todo::{self, TODO_WRITE};
use crate::context::{ItemKind, LedgerItem, LedgerStore};
use crate::conversation::models::ToolCall;
use crate::request_queue::CancellationHandle;
use crate::tools::{ErrorKind, ToolContext, ToolResult};
use crate::workspace::Workspace;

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

/// The share of a run's time kept for a last check of its goal and for
/// repairs, in percent (D-115).
pub const RESERVE_PERCENT: u32 = 15;

/// How long one command of a goal may run. A build with its tests takes longer
/// than the default of `run_command`.
const CHECK_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// How often plain replies are questioned when the goal is commands alone.
const MOST_QUESTIONS: u32 = 5;

/// Wanting to finish this often in a row with nothing done in between ends
/// the refusals.
const MOST_IDLE: u32 = 2;

/// How many of the last commands, and how many documents, the check is shown.
const MOST_COMMANDS: usize = 8;
const MOST_DOCUMENTS: usize = 6;
/// How many changed files the check is shown; the rest it is told of by name.
const MOST_CHANGES: usize = 40;

/// How much of each open finding every request repeats, in characters.
const FINDING_CHARS: usize = 300;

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
    /// The share of the run's time, in percent, from which on the goal is
    /// checked although the model still works; 0 for never. See
    /// [`RESERVE_PERCENT`].
    pub reserve_percent: u32,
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
    /// Whether the goal was checked because the time ran low.
    pub low_time_check: bool,
    pub review_prompt_tokens: u64,
    pub review_completion_tokens: u64,
    /// The time the goal took: its commands and the separate checks.
    #[serde(with = "super::duration_secs")]
    pub review_time: Duration,
    /// `None` when the run has no goal.
    pub goal: Option<GoalStatus>,
    /// What the last check found missing, or could not see.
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

/// A command that ran, and the workspace right after it, if that is known.
struct Ran {
    command: String,
    output: String,
    after: Option<Rc<Versions>>,
}

/// Judges each time the model wants to finish.
pub struct Finish<'a> {
    options: &'a FinishOptions,
    request: &'a str,
    pub report: FinishReport,
    /// The workspace as the run found it; only with a goal.
    start: Option<Baseline>,
    /// Files that the run changed with a file tool.
    changed: Vec<String>,
    /// Documents that the run read and did not write.
    read: Vec<String>,
    commands: Vec<Ran>,
    /// Whether a file tool changed something since a plain reply was last
    /// questioned.
    changed_since_question: bool,
    /// The workspace when the goal was last found met.
    met_at: Option<Rc<Versions>>,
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
                low_time_check: false,
                review_prompt_tokens: 0,
                review_completion_tokens: 0,
                review_time: Duration::ZERO,
                goal: goal.map(|_| GoalStatus::NotChecked),
                findings: Vec::new(),
            },
            start: None,
            met_at: None,
            changed_since_question: false,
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

    /// Keep the workspace as it is now: what the run changes is measured
    /// against it. Without a goal nobody asks, so nothing is kept.
    pub fn begin(&mut self, deps: &AgentDeps<'_>) {
        if self.report.goal.is_some() {
            self.start = Some(Baseline::take(deps.workspace));
        }
    }

    /// The files changed by a file tool, spelled as the workspace spells them.
    fn written(&self, deps: &AgentDeps<'_>) -> Vec<String> {
        self.changed
            .iter()
            .map(|path| {
                deps.workspace
                    .resolve(path)
                    .map_or_else(|_| path.clone(), |found| deps.workspace.relative(&found))
            })
            .collect()
    }

    /// The workspace's files now; `None` without a start to compare with.
    fn now(&mut self, deps: &AgentDeps<'_>) -> Option<Rc<Versions>> {
        let written = self.written(deps);
        let start = self.start.as_mut()?;
        Some(Rc::new(start.scan(deps.workspace, &written)))
    }

    /// Whether the goal was met and the work has not changed since.
    fn still_met(&mut self, deps: &AgentDeps<'_>) -> bool {
        if self.report.goal != Some(GoalStatus::Met) {
            return false;
        }
        let (Some(then), Some(now)) = (self.met_at.clone(), self.now(deps)) else {
            return !self.worked;
        };
        let written = self.written(deps);
        self.start
            .as_ref()
            .is_some_and(|start| start.outdating(&then, &now, &written).is_empty())
    }

    /// Settle how the goal stands at the run's end: a goal that was met before
    /// the last change is not known to be met.
    pub fn end(&mut self, deps: &AgentDeps<'_>) {
        if self.report.goal == Some(GoalStatus::Met) && !self.still_met(deps) {
            self.report.goal = Some(GoalStatus::Unverified);
        }
        let commands = self.options.goal.as_ref().is_some_and(Goal::only_commands);
        if commands && self.report.goal == Some(GoalStatus::Met) {
            self.report.goal = Some(GoalStatus::CommandsPassed);
        }
    }

    /// Take in a finished call.
    pub fn observe(&mut self, deps: &AgentDeps<'_>, call: &ToolCall, result: &ToolResult) {
        let tool = call.function_name.as_str();
        let ran = result.error_kind.is_none();
        if tool == "run_command" {
            let refused = matches!(
                result.error_kind,
                Some(ErrorKind::InvalidArguments | ErrorKind::Denied)
            );
            if let (Some(command), false) = (call.arguments["command"].as_str(), refused) {
                self.worked = true;
                let after = self.now(deps);
                self.commands.push(Ran {
                    command: command.to_string(),
                    output: result.to_model_text(),
                    after,
                });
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
            self.changed_since_question = true;
            self.worked = true;
            // What ran before the change says nothing about the work as it is.
            // Where the workspace is known, the check compares it instead.
            self.commands.retain(|ran| ran.after.is_some());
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
            // Commands do not show that the whole request is done. A request of
            // several tasks brings a plain reply after each, so every reply that
            // follows new changes is questioned, up to a limit.
            let more = self.changed_since_question && self.report.reply_questions < MOST_QUESTIONS;
            if bare
                && self.options.tools
                && goal.only_commands()
                && self.report.goal == Some(GoalStatus::Met)
                && (self.report.reply_questions == 0 || more)
            {
                self.report.reply_questions += 1;
                self.changed_since_question = false;
                return Ok(Judgement::GoOn(format!(
                    "{SENDER} The commands of the goal succeed, but they do not show that the \
                     whole request is done. If a part of it is still open, go on with it now. \
                     If every part works, call {ATTEMPT_FINAL} with your message for the user."
                )));
            }
            // The goal holds: `attempt_final` ends the work. A model that
            // stops once more without it is done all the same.
            if bare
                && self.options.tools
                && !goal.only_commands()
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

    /// What the last check left open, for the end of every request.
    pub fn open_findings(&self) -> Option<String> {
        if self.report.findings.is_empty() {
            return None;
        }
        let lines: Vec<String> = self
            .report
            .findings
            .iter()
            .map(|finding| {
                let line = goal::list(std::slice::from_ref(finding));
                let line = line.split_whitespace().skip(1).collect::<Vec<_>>();
                let line = line.join(" ");
                let short: String = line.chars().take(FINDING_CHARS).collect();
                format!("- {short}")
            })
            .collect();
        Some(format!(
            "[Open since the last check of the goal, kept by Catalysta. What you have settled \
             since then still stands here until the next check.]\n{}",
            lines.join("\n")
        ))
    }

    /// Check the goal because only `left` of the run's time remains. Returns
    /// what the model is told.
    ///
    /// # Errors
    /// When the run is cancelled or the ledger fails.
    pub fn low_time(
        &mut self,
        deps: &AgentDeps<'_>,
        conversation_id: &str,
        left: Duration,
        cancel: &CancellationHandle,
    ) -> Result<Option<String>, TurnError> {
        let Some(goal) = self.options.goal.as_ref().filter(|g| !g.is_empty()) else {
            return Ok(None);
        };
        self.report.low_time_check = true;
        let end = if self.options.tools {
            format!("call {ATTEMPT_FINAL}")
        } else {
            "reply with your summary".to_string()
        };
        let started = Instant::now();
        // Nothing to look at again when the last check still says it all.
        let known = !self.worked && self.report.goal != Some(GoalStatus::NotChecked);
        if !known && !self.still_met(deps) {
            // At most half of what is left, so that repairs stay possible.
            let judged = self.look(
                deps,
                conversation_id,
                goal,
                "(The agent is still working. This check is made because its time runs low.)",
                left / 2,
                cancel,
            );
            self.report.review_time += started.elapsed();
            judged?;
        }
        let left = left.saturating_sub(started.elapsed()).as_secs() / 60;
        let time = format!("{SENDER} About {left} minutes are left of this run.");
        Ok(Some(match self.report.goal {
            Some(GoalStatus::Met) if goal.only_commands() => format!(
                "{time} The commands of the goal succeed as the work stands, but they do not show \
                 that the whole request is done. Go on with the most important part that is still \
                 open. Leave the work in a state that runs, and then {end}."
            ),
            Some(GoalStatus::Met) => format!(
                "{time} The goal was checked just now and is met. Start nothing new: {end} now."
            ),
            _ if self.report.findings.is_empty() => format!(
                "{time} Finish what you are doing, leave the work in a state that runs, and then \
                 {end}."
            ),
            _ => format!(
                "{time} So the work was checked as it stands, and this is open:\n{}\nTake the \
                 most serious point first and start nothing new. Leave the work in a state that \
                 runs, and then {end}.",
                goal::list(&self.report.findings)
            ),
        }))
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
        // A goal that was met stays met until the work changes.
        if self.still_met(deps) {
            return Ok(Judgement::Accept);
        }
        if !self.worked {
            self.idle += 1;
            // Nothing open means that the last check gave no usable answer.
            if self.idle >= MOST_IDLE || self.report.findings.is_empty() {
                return Ok(Judgement::Accept);
            }
            return Ok(self.send_back(
                "The goal is still not shown to be met, and nothing was changed or run since the last check. \
                 What it found:"
                    .to_string(),
            ));
        }
        self.idle = 0;
        self.look(deps, conversation_id, goal, message, timeout, cancel)?;
        Ok(match self.report.goal {
            Some(GoalStatus::Unmet) => self.send_back(
                "The goal is not met yet. A check of the work as it is now found:".to_string(),
            ),
            Some(GoalStatus::CannotTell) => self.send_back(
                "Nothing wrong was found, but these points of the goal are not shown to hold. \
                 Run something that shows each of them, so that its output can be read:"
                    .to_string(),
            ),
            _ => Judgement::Accept,
        })
    }

    /// Run the goal's commands and make the separate check. The result stands
    /// in the report.
    fn look(
        &mut self,
        deps: &AgentDeps<'_>,
        conversation_id: &str,
        goal: &Goal,
        message: &str,
        timeout: Duration,
        cancel: &CancellationHandle,
    ) -> Result<(), TurnError> {
        let earlier = std::mem::take(&mut self.report.findings);
        // Until this look is over, nothing is known of the work as it is.
        self.report.goal = Some(GoalStatus::Unverified);
        self.worked = false;
        let mut passed = Vec::new();
        for command in &goal.checks {
            match run_check(deps, command, timeout, cancel)? {
                Ok(output) => passed.push((
                    format!("{command} (run just now by Catalysta, it succeeded)"),
                    output,
                )),
                Err(finding) => self.report.findings.push(finding),
            }
        }
        if !self.report.findings.is_empty() {
            let wrong = |f: &Finding| f.result == Verdict::Wrong;
            self.report.goal = Some(if self.report.findings.iter().any(wrong) {
                GoalStatus::Unmet
            } else {
                GoalStatus::CannotTell
            });
            return Ok(());
        }
        if goal.text.trim().is_empty() {
            self.met(deps);
            return Ok(());
        }
        let mut material = self.material(deps, goal, message, earlier, cancel);
        if material.changes.is_empty() && material.commands.is_empty() && passed.is_empty() {
            self.report.findings.push(Finding {
                requirement: goal.text.trim().to_string(),
                result: Verdict::CannotTell,
                problem: "no file was changed and no command was run, so nothing shows it"
                    .to_string(),
                check: String::new(),
            });
            self.report.goal = Some(GoalStatus::CannotTell);
            return Ok(());
        }
        material.commands.splice(0..0, passed);
        let review = goal::review(deps, conversation_id, &material, cancel)?;
        self.report.goal_reviews += 1;
        self.report.review_prompt_tokens += review.prompt_tokens;
        self.report.review_completion_tokens += review.completion_tokens;
        let status = review.status();
        if status == GoalStatus::Met {
            self.met(deps);
            return Ok(());
        }
        self.report.goal = Some(status);
        self.report.findings = review.findings.unwrap_or_default();
        Ok(())
    }

    fn met(&mut self, deps: &AgentDeps<'_>) {
        self.report.goal = Some(GoalStatus::Met);
        self.met_at = self.now(deps);
    }

    /// Send the model back with what is open, or give up on the goal.
    fn send_back(&mut self, opening: String) -> Judgement {
        if self.report.goal_refusals >= MOST_GOAL_REFUSALS {
            return Judgement::Accept;
        }
        self.report.goal_refusals += 1;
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

    /// The changed files with their changes, the agent's own first and what
    /// programs wrote last.
    fn changes(
        &self,
        deps: &AgentDeps<'_>,
        now: Option<&Versions>,
        written: &[String],
        cancel: &CancellationHandle,
    ) -> Vec<(String, String)> {
        let (Some(start), Some(now)) = (&self.start, now) else {
            return Vec::new();
        };
        let mut changed = start.changed(now);
        changed.sort_by_key(|(name, _)| (!written.contains(name), is_data(name)));
        let rest = changed.split_off(changed.len().min(MOST_CHANGES));
        let mut out: Vec<(String, String)> = changed
            .into_iter()
            .map(|(name, how)| {
                let text = start.describe(&name, how, deps.workspace, cancel);
                (name, text)
            })
            .collect();
        if !rest.is_empty() {
            let names: Vec<String> = rest.into_iter().map(|(name, _)| name).collect();
            out.push(("Not shown, only named".to_string(), names.join("\n")));
        }
        out
    }

    /// The last commands with their output, or with why it is outdated.
    fn evidence(&self, now: Option<&Versions>, written: &[String]) -> Vec<(String, String)> {
        self.commands
            .iter()
            .map(|ran| {
                let newer = match (&self.start, &ran.after, now) {
                    (Some(start), Some(after), Some(now)) => start.outdating(after, now, written),
                    _ => Vec::new(),
                };
                let output = if newer.is_empty() {
                    ran.output.clone()
                } else {
                    format!(
                        "(outdated, so its output is left out: {} changed after it)",
                        newer.join(", ")
                    )
                };
                (ran.command.clone(), output)
            })
            .collect()
    }

    fn material(
        &mut self,
        deps: &AgentDeps<'_>,
        goal: &Goal,
        message: &str,
        earlier: Vec<Finding>,
        cancel: &CancellationHandle,
    ) -> Material {
        let now = self.now(deps);
        let written = self.written(deps);
        let mut documents =
            goal::named_documents(&format!("{}\n{}", goal.text, self.request), deps);
        documents.retain(|path| !self.changed.contains(path));
        documents.truncate(MOST_DOCUMENTS);
        let mut also_read = self.read.clone();
        also_read.retain(|path| !documents.contains(path));
        also_read.truncate(MOST_DOCUMENTS - documents.len());
        let texts = |paths: Vec<String>| {
            paths
                .into_iter()
                .filter_map(|path| goal::read(&path, deps).map(|text| (path, text)))
                .collect()
        };
        Material {
            goal: goal.text.clone(),
            request: self.request.to_string(),
            documents: texts(documents),
            also_read: texts(also_read),
            changes: self.changes(deps, now.as_deref(), &written, cancel),
            commands: self.evidence(now.as_deref(), &written),
            earlier,
            message: message.to_string(),
        }
    }
}

/// What the separate check of a goal says about a finished run, made again from
/// its ledger and its folders (K-069). `items` give the request, the documents
/// read, the last commands and the last message; `start` is the folder as the
/// run found it; `deps` give the folder as it left it and the model, and a
/// ledger that takes the new usage. Without `commands` their output is left
/// out: that of a run whose folder was repaired later speaks of the old state.
///
/// # Errors
/// When the ledger holds no request, is not readable, or the run is cancelled.
pub fn recheck(
    deps: &AgentDeps<'_>,
    conversation_id: &str,
    items: &[LedgerItem],
    goal: &Goal,
    start: &Workspace,
    commands: bool,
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
                        finish.observe(deps, call, &ToolResult::from_model_text(result));
                    }
                }
            }
            _ => {}
        }
    }
    if !commands {
        finish.commands.clear();
    }
    finish.start = Some(Baseline::take(start));
    let material = finish.material(deps, goal, &message, Vec::new(), cancel);
    goal::review(deps, conversation_id, &material, cancel)
}

/// How much of the output of a goal's command is shown, in tokens.
const CHECK_OUTPUT_TOKENS: u32 = 600;

/// Run a command of the goal as the harness: what it printed, or the finding
/// when it failed or did not end in time.
fn run_check(
    deps: &AgentDeps<'_>,
    command: &str,
    timeout: Duration,
    cancel: &CancellationHandle,
) -> Result<Result<String, Finding>, TurnError> {
    let timeout = timeout.min(CHECK_TIMEOUT);
    let call = ToolCall {
        id: crate::context::new_id("chk"),
        function_name: "run_command".to_string(),
        arguments: json!({ "command": command, "timeout_seconds": timeout.as_secs().max(1) }),
    };
    let ctx = ToolContext::new(deps.workspace, cancel, timeout);
    let result = deps.registry.call(&call, &ctx);
    let output = cap_text(&result.to_model_text(), CHECK_OUTPUT_TOKENS);
    let finding = |result, problem| {
        Ok(Err(Finding {
            requirement: format!("this command succeeds: {command}"),
            result,
            problem,
            check: String::new(),
        }))
    };
    match result.error_kind {
        None => Ok(Ok(output)),
        Some(ErrorKind::Cancelled) => Err(TurnError::Cancelled),
        Some(ErrorKind::Timeout) => finding(
            Verdict::CannotTell,
            format!(
                "it did not end within {} seconds\n{output}",
                timeout.as_secs()
            ),
        ),
        Some(_) => finding(Verdict::Wrong, format!("it failed with\n{output}")),
    }
}
