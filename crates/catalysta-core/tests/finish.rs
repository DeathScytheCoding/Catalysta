//! How a run finishes (B-060 to B-062): the todo list, `attempt_final` and the
//! goal, against an in-process provider that answers from what it is sent.

use std::sync::Mutex;
use std::time::Duration;

use catalysta_core::agent::finish::{
    FinishOptions, ATTEMPT_FINAL, MOST_GOAL_REFUSALS, MOST_TODO_REFUSALS,
};
use catalysta_core::agent::goal::{Goal, GoalStatus};
use catalysta_core::agent::{
    run_loop, AgentDeps, Decision, RunConfig, RunLimits, RunReport, StopReason, ToolPolicy,
};
use catalysta_core::context::compaction::CompactionSettings;
use catalysta_core::context::folding::FoldSettings;
use catalysta_core::context::pipeline::TurnDeps;
use catalysta_core::context::policy::{ContextPolicy, SlidingWindowSettings};
use catalysta_core::context::segmentation::SegmentationSettings;
use catalysta_core::context::todo::TODO_WRITE;
use catalysta_core::context::{ItemKind, LedgerItem, LedgerStore, MemoryLedgerStore};
use catalysta_core::conversation::models::{NormalizedResponse, Role, ToolCall};
use catalysta_core::conversation::Message;
use catalysta_core::provider::capabilities::ModelCapabilities;
use catalysta_core::provider::errors::ProviderError;
use catalysta_core::provider::openai::{ModelInfo, ProviderConnectivity};
use catalysta_core::provider::traits::{ChatOptions, Provider};
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::command::Shell;
use catalysta_core::tools::{builtin_registry, ToolSpec};
use catalysta_core::workspace::Workspace;
use serde_json::{json, Value};

const MET: &str = r#"{"met": true, "findings": []}"#;

/// Plays agent steps and answers goal checks, each in order; the last of each
/// is repeated. Keeps every request.
struct Scripted {
    steps: Mutex<Vec<NormalizedResponse>>,
    reviews: Mutex<Vec<String>>,
    requests: Mutex<Vec<(Vec<Message>, usize)>>,
}

impl std::fmt::Debug for Scripted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Scripted")
    }
}

fn next<T: Clone>(queue: &Mutex<Vec<T>>) -> T {
    let mut queue = queue.lock().unwrap();
    if queue.len() > 1 {
        queue.remove(0)
    } else {
        queue[0].clone()
    }
}

impl Provider for Scripted {
    fn id(&self) -> &str {
        "scripted"
    }
    fn display_name(&self) -> &str {
        "Scripted"
    }
    fn check_connectivity(&self) -> ProviderConnectivity {
        ProviderConnectivity::Connected {
            message: "ok".into(),
        }
    }
    fn discover_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }
    fn probe_capabilities(&self) -> ModelCapabilities {
        Default::default()
    }
    fn chat(
        &self,
        _: Vec<Message>,
        _: Option<CancellationHandle>,
        _: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        unreachable!("every request carries options")
    }
    fn chat_with_options(
        &self,
        messages: Vec<Message>,
        options: &ChatOptions,
        _: Option<CancellationHandle>,
        _: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        let system = messages[0].content.clone();
        self.requests
            .lock()
            .unwrap()
            .push((messages, options.tools.len()));
        if system.starts_with("You check finished work") {
            return Ok(NormalizedResponse::text(next(&self.reviews)));
        }
        if system.starts_with("You write the handoff notes") || system.starts_with("You summarize")
        {
            let digest = json!({"decisions": [], "files_read": [], "files_modified": [],
                "commands": [], "errors": [], "open_issues": [], "facts": [], "next_steps": []});
            return Ok(NormalizedResponse::text(digest.to_string()));
        }
        Ok(next(&self.steps))
    }
}

struct AllowAll;

impl ToolPolicy for AllowAll {
    fn decide(&self, _: &ToolSpec, _: &ToolCall) -> Decision {
        Decision::Allow
    }
}

fn say(text: &str) -> NormalizedResponse {
    NormalizedResponse::text(text)
}

fn calls(list: &[(&str, Value)]) -> NormalizedResponse {
    let mut reply = NormalizedResponse::text("");
    reply.tool_calls = list
        .iter()
        .map(|(name, arguments)| ToolCall {
            id: String::new(),
            function_name: name.to_string(),
            arguments: arguments.clone(),
        })
        .collect();
    reply
}

fn write(path: &str, content: &str) -> NormalizedResponse {
    calls(&[("write_file", json!({"path": path, "content": content}))])
}

fn command(command: &str) -> NormalizedResponse {
    calls(&[("run_command", json!({ "command": command }))])
}

fn submit(message: &str) -> NormalizedResponse {
    calls(&[(ATTEMPT_FINAL, json!({ "message": message }))])
}

fn todos(entries: &[(&str, &str)]) -> Value {
    json!({"todos": entries.iter().map(|(t, s)| json!({"text": t, "status": s})).collect::<Vec<_>>()})
}

fn finding(requirement: &str, problem: &str) -> String {
    json!({"met": false, "findings": [
        {"requirement": requirement, "problem": problem, "check": "python a.py"}]})
    .to_string()
}

struct Case {
    options: FinishOptions,
    policy: ContextPolicy,
    window: u32,
    prompt: String,
    files: Vec<(&'static str, String)>,
}

impl Case {
    fn new(goal: Option<Goal>) -> Self {
        Self {
            options: FinishOptions {
                tools: true,
                nudge_after: 0,
                goal,
            },
            policy: ContextPolicy::none(),
            window: 32_768,
            prompt: "Write a.py. It follows notes/format.md.".into(),
            files: vec![(
                "notes/format.md",
                "Every line ends with a tab and the name.\n".into(),
            )],
        }
    }

    fn run(self, steps: Vec<NormalizedResponse>, reviews: &[&str]) -> Outcome {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("catalysta-finish-{}-{n}", std::process::id()));
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        for (path, text) in &self.files {
            std::fs::write(dir.join(path), text).unwrap();
        }
        let provider = Scripted {
            steps: Mutex::new(steps),
            reviews: Mutex::new(reviews.iter().map(|r| r.to_string()).collect()),
            requests: Mutex::default(),
        };
        let ledger = MemoryLedgerStore::default();
        let queue = RequestQueue::default();
        let mut profile = ProviderProfile::with_id("p");
        profile.model.context_window = Some(self.window);
        profile.model.max_output_tokens = Some(256);
        profile.model.thinking_enabled = false;
        let registry = builtin_registry(Shell::platform_default());
        let workspace = Workspace::new(&dir).unwrap();
        let conversation = ledger.create_conversation("c").unwrap().id;
        let deps = AgentDeps {
            turn: TurnDeps {
                ledger: &ledger,
                calibration: &ledger,
                queue: &queue,
                provider: &provider,
                profile: &profile,
            },
            blobs: &ledger,
            executions: &ledger,
            registry: &registry,
            policy: &AllowAll,
            workspace: &workspace,
        };
        let config = RunConfig {
            review_every: None,
            finish: self.options,
            conversation_id: &conversation,
            system_prompt: Some("agent"),
            prompt: &self.prompt,
            limits: RunLimits {
                max_steps: 40,
                max_total_tokens: 10_000_000,
                max_wall_clock: Duration::from_secs(120),
                tool_timeout: Duration::from_secs(30),
            },
            seed: None,
            policy: self.policy,
        };
        let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
        let made_a_file = dir.join("a.py").exists();
        std::fs::remove_dir_all(&dir).unwrap();
        let items = ledger.items(&conversation).unwrap();
        let requests = provider.requests.into_inner().unwrap();
        let (reviews, steps) = requests
            .into_iter()
            .partition(|(m, _)| m[0].content.starts_with("You check finished work"));
        Outcome {
            report,
            items,
            reviews,
            steps,
            made_a_file,
        }
    }
}

struct Outcome {
    report: RunReport,
    items: Vec<LedgerItem>,
    reviews: Vec<(Vec<Message>, usize)>,
    /// The agent's (and summarizer's) requests.
    steps: Vec<(Vec<Message>, usize)>,
    made_a_file: bool,
}

impl Outcome {
    fn notes(&self) -> Vec<&str> {
        self.items
            .iter()
            .filter(|i| i.kind == ItemKind::Note)
            .map(|i| i.content.as_str())
            .collect()
    }

    fn results(&self) -> Vec<&str> {
        self.items
            .iter()
            .filter(|i| i.kind == ItemKind::ToolResult)
            .map(|i| i.content.as_str())
            .collect()
    }

    /// Every call in the ledger has its result.
    fn all_answered(&self) -> bool {
        let refs = |kind| {
            self.items
                .iter()
                .filter(move |i| i.kind == kind)
                .map(|i| i.refs.clone())
        };
        let answered: Vec<String> = refs(ItemKind::ToolResult)
            .filter_map(|r| r.first().cloned())
            .collect();
        refs(ItemKind::ToolCall)
            .flatten()
            .all(|id| answered.contains(&id))
    }
}

fn goal(text: &str) -> Option<Goal> {
    Some(Goal {
        text: text.into(),
        checks: Vec::new(),
    })
}

#[test]
fn a_submission_ends_the_run_with_its_message() {
    let run = Case::new(None).run(vec![write("a.py", "x"), submit("All done.")], &[MET]);
    assert_eq!(run.report.stop, StopReason::Completed);
    assert_eq!(run.report.final_text, "All done.");
    assert_eq!(run.report.steps, 2);
    assert!(run.report.finish.submitted);
    assert_eq!(run.report.finish.goal, None);
    assert!(run.reviews.is_empty() && run.notes().is_empty());
    assert!(run.all_answered());
    assert!(run.results().last().unwrap().contains("auto"));
}

#[test]
fn a_submission_beside_another_call_runs_nothing() {
    let both = calls(&[
        ("write_file", json!({"path": "a.py", "content": "x"})),
        (ATTEMPT_FINAL, json!({"message": "Done."})),
    ]);
    let run = Case::new(None).run(vec![both, submit(" "), submit("Done.")], &[MET]);
    assert!(!run.made_a_file);
    assert_eq!(run.report.denied_tool_calls, 2);
    assert_eq!(run.report.malformed_tool_calls, 1, "the empty message");
    assert_eq!(run.report.steps, 3);
    assert!(run.all_answered());
}

#[test]
fn a_last_todo_list_may_go_with_the_submission() {
    let last = calls(&[
        (TODO_WRITE, todos(&[("a.py", "completed")])),
        (ATTEMPT_FINAL, json!({"message": "Done."})),
    ]);
    let first = calls(&[(TODO_WRITE, todos(&[("a.py", "in_progress")]))]);
    let run = Case::new(None).run(vec![first, last], &[MET]);
    assert_eq!(run.report.steps, 2);
    assert_eq!(run.report.finish.todo_updates.len(), 2);
    assert_eq!(run.report.finish.todo_refusals, 0);
    assert!(run.all_answered());
}

#[test]
fn an_unfinished_list_sends_the_model_back_a_limited_number_of_times() {
    let list = calls(&[(
        TODO_WRITE,
        todos(&[("parser", "completed"), ("the retry rule", "pending")]),
    )]);
    let run = Case::new(None).run(vec![list, submit("Done.")], &[MET]);
    assert_eq!(run.report.stop, StopReason::Completed);
    assert_eq!(run.report.finish.todo_refusals, MOST_TODO_REFUSALS);
    assert_eq!(run.report.finish.todo_open, 1);
    let notes = run.notes();
    assert_eq!(notes.len(), MOST_TODO_REFUSALS as usize);
    assert!(notes[0].contains("- the retry rule") && !notes[0].contains("parser"));
}

#[test]
fn a_goals_command_is_run_by_the_harness_until_it_succeeds() {
    let checks = vec!["git --no-pager diff --no-index --exit-code a.py b.py".to_string()];
    let mut case = Case::new(Some(Goal {
        text: String::new(),
        checks,
    }));
    case.files.push(("b.py", "right\n".into()));
    let run = case.run(
        vec![
            write("a.py", "wrong\n"),
            submit("The command succeeds."),
            calls(&[("delete_file", json!({"path": "a.py"}))]),
            write("a.py", "right\n"),
            submit("Now it does."),
        ],
        &[MET],
    );
    assert_eq!(run.report.finish.goal, Some(GoalStatus::Met));
    assert_eq!(run.report.finish.goal_refusals, 1);
    assert!(run.reviews.is_empty(), "no words, so no separate check");
    assert!(run.notes()[0].contains("wrong"), "{:?}", run.notes());
    assert_eq!(run.report.final_text, "Now it does.");
    // The goal stands in the user's message.
    let user = &run.steps[0].0[1];
    assert_eq!(user.role, Role::User);
    assert!(user.content.contains("This command succeeds: `git"));
}

#[test]
fn a_separate_check_sees_the_work_and_sends_back_what_is_missing() {
    let missing = finding(
        "Every line ends with a tab and the name",
        "a.py prints a space",
    );
    let run = Case::new(goal("Every rule of the request holds.")).run(
        vec![
            command("echo before"),
            write("a.py", "print('x n')"),
            command("echo x n"),
            say("I am done."),
            write("b.py", "print('x\\tn')"),
            submit("Fixed."),
        ],
        &[&missing, MET],
    );
    assert_eq!(run.report.finish.goal, Some(GoalStatus::Met));
    assert_eq!(run.report.finish.goal_reviews, 2);
    assert_eq!(run.report.finish.goal_refusals, 1, "a bare reply is judged");
    assert!(run.report.finish.findings.is_empty());
    assert!(run.notes()[0].contains("a.py prints a space"));
    let (first, tools) = &run.reviews[0];
    assert_eq!((first.len(), *tools), (2, 0), "a conversation of its own");
    let shown = &first[1].content;
    for part in [
        "Every rule of the request holds.",
        "It follows notes/format.md",
        "Every line ends with a tab",
        "print('x n')",
        "echo x n",
        "I am done.",
    ] {
        assert!(shown.contains(part), "{part} is missing from {shown}");
    }
    assert!(!shown.contains("echo before"), "older than the change");
    let second = &run.reviews[1].0[1].content;
    assert!(second.contains("a.py prints a space") && second.contains("print('x\\tn')"));
    assert!(run.report.finish.review_prompt_tokens > 0);
    assert!(run.report.finish.review_time > Duration::ZERO);
    assert!(run.report.prompt_tokens > run.report.finish.review_prompt_tokens);
}

#[test]
fn a_met_goal_is_submitted_without_a_second_check() {
    let run = Case::new(goal("All rules hold.")).run(
        vec![write("a.py", "x"), say("Done."), submit("For the user.")],
        &[MET],
    );
    assert!(run.report.finish.submitted);
    assert_eq!(run.report.final_text, "For the user.");
    assert_eq!((run.reviews.len(), run.report.steps), (1, 3));
    assert!(run.notes()[0].contains("The goal is met"));

    // Work after the check asks for a new one.
    let missing = finding("Every line ends with a tab and the name", "not any more");
    let run = Case::new(goal("All rules hold.")).run(
        vec![
            say("Done."),
            write("a.py", "x"),
            submit("Done."),
            write("a.py", "y"),
            submit("Done again."),
        ],
        &[MET, &missing, MET],
    );
    assert_eq!(run.reviews.len(), 3);
    assert_eq!(run.report.finish.goal, Some(GoalStatus::Met));
}

#[test]
fn a_goal_that_is_never_met_ends_as_unmet() {
    let missing = finding("Every line ends with a tab and the name", "it does not");
    let mut steps = Vec::new();
    for i in 0..=MOST_GOAL_REFUSALS {
        steps.push(command(&format!("echo {i}")));
        steps.push(submit("Done."));
    }
    let run = Case::new(goal("All rules hold.")).run(steps, &[&missing]);
    assert_eq!(run.report.stop, StopReason::Completed);
    assert_eq!(run.report.finish.goal, Some(GoalStatus::Unmet));
    assert_eq!(run.report.finish.goal_refusals, MOST_GOAL_REFUSALS);
    assert_eq!(run.report.finish.findings.len(), 1);

    // A model that does nothing in between is not asked for ever.
    let run = Case::new(goal("All rules hold.")).run(vec![submit("Done.")], &[&missing]);
    assert_eq!(run.report.finish.goal, Some(GoalStatus::Unmet));
    assert_eq!((run.report.steps, run.reviews.len()), (3, 1));
}

#[test]
fn a_check_without_a_usable_answer_leaves_the_goal_unverified() {
    let invented = finding("The code has docstrings everywhere", "none");
    for answer in ["It looks fine to me.", &invented] {
        let run = Case::new(goal("All rules hold.")).run(vec![submit("Done.")], &[answer]);
        assert_eq!(run.report.finish.goal, Some(GoalStatus::Unverified));
        assert_eq!(run.reviews.len(), 2, "one more try");
        assert_eq!(run.report.steps, 1);
    }
}

#[test]
fn a_bare_reply_is_questioned_once_and_only_after_changes() {
    let run = Case::new(None).run(vec![write("a.py", "x"), say("Now the tests.")], &[MET]);
    assert_eq!(run.report.finish.reply_questions, 1);
    assert_eq!(run.report.steps, 3);
    assert!(!run.report.finish.submitted);
    let run = Case::new(None).run(vec![say("It is a tab.")], &[MET]);
    assert_eq!((run.report.steps, run.notes().len()), (1, 0));
}

#[test]
fn without_the_tools_nothing_is_offered_or_questioned() {
    let mut case = Case::new(None);
    case.options.tools = false;
    let run = case.run(vec![write("a.py", "x"), say("Done.")], &[MET]);
    assert_eq!(run.report.steps, 2);
    let offered = |run: &Outcome| run.steps[0].1;
    let with = Case::new(None).run(vec![say("Done.")], &[MET]);
    assert_eq!(offered(&with), offered(&run) + 2);
}

/// The saved list ends every request, whatever was cut from the context.
#[test]
fn every_request_ends_with_the_saved_list() {
    let compact = ContextPolicy {
        compaction: Some(CompactionSettings::default()),
        ..ContextPolicy::none()
    };
    let slide = ContextPolicy {
        sliding_window: Some(SlidingWindowSettings::default()),
        ..ContextPolicy::none()
    };
    let fold = ContextPolicy {
        segmentation: Some(SegmentationSettings::default()),
        folding: Some(FoldSettings::default()),
        ..ContextPolicy::none()
    };
    // Folding needs no pressure, so it alone gets a window that fits.
    for (policy, window) in [
        (compact, 8_192),
        (slide, 8_192),
        (ContextPolicy::product(), 8_192),
        (fold, 65_536),
    ] {
        let mut case = Case::new(None);
        case.policy = policy;
        case.window = window;
        case.files = vec![("big.txt", "some words on a line\n".repeat(400))];
        let list = [
            ("the parser part", "completed"),
            ("the retry rule", "pending"),
        ];
        let mut steps = vec![calls(&[(TODO_WRITE, todos(&list))])];
        for i in 1..=20 {
            let read = json!({"path": "big.txt", "start_line": i, "end_line": i + 150});
            steps.push(calls(&[("read_file", read)]));
            if i % 5 == 0 {
                steps.push(command(&format!("echo {i}")));
            }
        }
        steps.push(calls(&[
            (TODO_WRITE, todos(&[("all", "completed")])),
            (ATTEMPT_FINAL, json!({"message": "Done."})),
        ]));
        let run = case.run(steps, &[MET]);
        assert_eq!(run.report.stop, StopReason::Completed, "{:?}", run.report);
        assert_eq!(
            policy.folding.is_some(),
            run.report.folds > 0,
            "{:?}",
            run.report
        );
        assert!(run.notes().is_empty(), "the list is no item");
        let agent: Vec<_> = run.steps.iter().filter(|(_, tools)| *tools > 0).collect();
        assert!(!agent[0].0.iter().any(|m| m.content.contains("todo list")));
        let mut call_was_cut = false;
        for (messages, _) in &agent[1..] {
            let last = &messages.last().unwrap().content;
            assert!(
                last.ends_with(
                    "{\"text\":\"the parser part\",\"status\":\"completed\"},\n\
                     {\"text\":\"the retry rule\",\"status\":\"pending\"}\n]}"
                ),
                "{policy:?}: {last}"
            );
            let copies = messages
                .iter()
                .filter(|m| m.content.contains("[Your todo list"))
                .count();
            assert_eq!(copies, 1, "copies do not pile up");
            call_was_cut |= !messages
                .iter()
                .flat_map(|m| &m.tool_calls)
                .any(|c| c.function_name == TODO_WRITE);
        }
        assert!(call_was_cut, "{policy:?}: the call never left the context");
    }
}

/// A recorded run is judged on the same material as the live one (K-069).
#[test]
fn a_recorded_run_is_checked_on_the_same_material() {
    use catalysta_core::agent::finish::recheck;
    let text = "Every rule of the request holds.";
    let run = Case::new(goal(text)).run(
        vec![
            calls(&[("read_file", json!({"path": "notes/format.md"}))]),
            write("a.py", "print(1)"),
            command("echo ran"),
            submit("Finished."),
        ],
        &[MET],
    );
    let live = &run.reviews[0].0;

    let dir = std::env::temp_dir().join(format!("catalysta-recheck-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    std::fs::write(dir.join("a.py"), "print(1)").unwrap();
    let rule = "Every line ends with a tab and the name.\n";
    std::fs::write(dir.join("notes/format.md"), rule).unwrap();
    let provider = Scripted {
        steps: Mutex::default(),
        reviews: Mutex::new(vec![MET.to_string()]),
        requests: Mutex::default(),
    };
    let ledger = MemoryLedgerStore::default();
    let conversation = ledger.create_conversation("again").unwrap().id;
    let queue = RequestQueue::default();
    let mut profile = ProviderProfile::with_id("p");
    profile.model.context_window = Some(32_768);
    profile.model.max_output_tokens = Some(256);
    profile.model.thinking_enabled = false;
    let registry = builtin_registry(Shell::platform_default());
    let workspace = Workspace::new(&dir).unwrap();
    let deps = AgentDeps {
        turn: TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &provider,
            profile: &profile,
        },
        blobs: &ledger,
        executions: &ledger,
        registry: &registry,
        policy: &AllowAll,
        workspace: &workspace,
    };
    let cancel = CancellationHandle::new();
    let review = recheck(
        &deps,
        &conversation,
        &run.items,
        &goal(text).unwrap(),
        &cancel,
    )
    .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(review.findings, Some(Vec::new()));
    let again = &provider.requests.lock().unwrap()[0].0;
    // Only the request differs: the recorded one has the goal in front.
    let after = |m: &[Message]| {
        m[1].content
            .split_once("# Documents")
            .unwrap()
            .1
            .to_string()
    };
    assert_eq!(after(again), after(live));
}

#[test]
fn a_list_that_lags_behind_the_changes_brings_a_line_until_it_is_updated() {
    let start = [
        ("one", "in_progress"),
        ("two", "pending"),
        ("three", "pending"),
    ];
    let done = [
        ("one", "completed"),
        ("two", "completed"),
        ("three", "completed"),
    ];
    let mut case = Case::new(None);
    case.options.nudge_after = 2;
    let run = case.run(
        vec![
            write("a.py", "0"),
            write("b.py", "0"),
            write("c.py", "0"),
            calls(&[(TODO_WRITE, todos(&start))]),
            write("d.py", "1"),
            command("echo tested"),
            write("e.py", "1"),
            command("echo tested"),
            calls(&[(TODO_WRITE, todos(&done))]),
            submit("Done."),
        ],
        &[MET],
    );
    let asked: Vec<usize> = (0..run.steps.len())
        .filter(|i| {
            let last = &run.steps[*i].0.last().unwrap().content;
            last.contains("steps have changed files since")
        })
        .collect();
    // Not before there is a list, from the second change on, and not after.
    assert_eq!(asked, [7, 8]);
    let report = &run.report.finish;
    assert_eq!(report.todo_nudges, 2);
    let last = report.todo_updates[1];
    assert_eq!((last.steps, last.changed_steps), (4, 2));
    assert_eq!((last.completed, last.asked), (3, true));
    assert!(!report.todo_updates[0].asked);
}
