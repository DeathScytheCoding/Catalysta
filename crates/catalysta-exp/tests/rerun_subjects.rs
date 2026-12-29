//! The EXP-1 re-run's subjects are complete and fit the design (B-021, B-022).
//!
//! Hidden suites and needle questions are not in this repository, so only the
//! public half is checked here.

use std::path::Path;

use catalysta_core::context::estimate::text_tokens;
use catalysta_exp::plan::{Plan, Workload};

/// `CX-9` pins this much of a user message; a longer prompt could lose its end
/// in the arms that truncate.
const PINNED_TOKENS: u32 = 2_000;

/// Both rounds of the pilot's first stage, and the harness check.
fn pilots() -> [Plan; 3] {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments/exp-1-rerun");
    ["pilot-r.json", "pilot-r2.json", "harness-check/plan.json"]
        .map(|name| Plan::load(&root.join(name)).unwrap())
}

#[test]
fn every_prompt_stays_pinned_whole() {
    let mut long = Vec::new();
    let plans = pilots();
    for (plan, subject) in plans
        .iter()
        .flat_map(|p| p.subjects.iter().map(move |s| (p, s)))
    {
        let prompt = std::fs::read_to_string(plan.path(&subject.task_file)).unwrap();
        let tokens = text_tokens(&prompt);
        println!("{} {tokens}", subject.id);
        if tokens > PINNED_TOKENS {
            long.push(format!("{} has {tokens} tokens", subject.id));
        }
    }
    assert!(long.is_empty(), "{long:?}");
}

#[test]
fn every_subject_is_complete() {
    let plans = pilots();
    for (plan, subject) in plans
        .iter()
        .flat_map(|p| p.subjects.iter().map(move |s| (p, s)))
    {
        let suite = subject.suite.as_ref().unwrap();
        let hidden = suite.dir.as_ref().unwrap().to_string_lossy().to_string();
        assert!(
            hidden.contains("Catalysta-exp1-hidden/exp-1-rerun/"),
            "{} keeps its suite outside the repository",
            subject.id
        );
        assert!(plan
            .path(subject.dry_run_script.as_ref().unwrap())
            .is_file());
        if subject.workload == Workload::W2 {
            assert!(suite.requirements >= 20 && suite.early.len() >= 4);
            let start = plan.path(subject.start.as_ref().unwrap());
            assert!(start.join("notes/project.md").is_file(), "{}", subject.id);
        }
    }
}

/// The prompt size test (PB-070) compares three texts that differ in guidance
/// only: the small one is the app's, and all state the same facts.
#[test]
fn the_prompt_size_test_sends_the_apps_small_prompt_and_equal_facts() {
    use catalysta_core::prompts::{system_prompt, ToolEnvironment};
    use catalysta_core::tools::command::Shell;
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../experiments/exp-1-rerun/prompt-size");
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let small = read("system-small.md").replace("\r\n", "\n");
    let environment = ToolEnvironment {
        workspace: "the current folder",
        shell: &Shell::powershell(),
        finish_tools: false,
    };
    let app = system_prompt(Some(environment), None);
    let app = app.replace("# Environment\n- Linux.", "# Environment\n- Windows.");
    assert_eq!(small, app);
    for name in ["system-medium.md", "system-large.md"] {
        let text = read(name).replace("\r\n", "\n");
        let facts = text.split("## Tools and environment\n").nth(1).unwrap();
        assert_eq!(facts.lines().count(), 5);
        for fact in facts.lines() {
            assert!(small.contains(fact), "{name}: {fact}");
        }
        for missing in ["attempt_final", "ask_user", "context_", "memory_"] {
            assert!(!text.contains(missing), "{name}: {missing}");
        }
    }
    for name in ["system-small.md", "system-medium.md", "system-large.md"] {
        let tokens = catalysta_core::context::estimate::text_tokens(&read(name));
        println!("{name}: {tokens} tokens");
    }
}
