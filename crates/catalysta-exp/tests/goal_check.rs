//! The goal check on a recorded run, against the mock (K-069).

use std::path::PathBuf;

use catalysta_core::agent::goal::Goal;
use catalysta_core::context::{ItemKind, LedgerStore, NewItem, SqliteLedgerStore};
use catalysta_exp::goal_check::{load, run, Answer};
use catalysta_exp::plan::{arm, Endpoint};
use catalysta_exp::replay::read_lines;
use catalysta_exp::run::profile_for;

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("catalysta-goal-check-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("work")).unwrap();
    std::fs::create_dir_all(folder.join("start")).unwrap();
    folder
}

fn mock_binary() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target =
        std::env::var("CARGO_TARGET_DIR").map_or_else(|_| root.join("target"), PathBuf::from);
    let name = format!("catalysta-mock{}", std::env::consts::EXE_SUFFIX);
    target.join("debug").join(name)
}

#[test]
fn a_recorded_run_is_checked_and_left_as_it_was() {
    let folder = folder();
    let database = folder.join("run.sqlite");
    {
        let store = SqliteLedgerStore::open(&database).unwrap();
        let id = store.create_conversation("run").unwrap().id;
        let add = |run: &str, kind, text: &str, refs: &[&str]| {
            let mut item = NewItem::new(&id, run, 1, kind, text);
            item.refs = refs.iter().map(|r| r.to_string()).collect();
            store.append_item(item).unwrap();
        };
        add("r1", ItemKind::UserMessage, "Write a.py.", &[]);
        let call = r#"[{"id":"c1","function_name":"write_file","arguments":{"path":"a.py","content":"x = 1"}}]"#;
        add("r1", ItemKind::ToolCall, call, &["c1"]);
        add(
            "r2",
            ItemKind::ToolResult,
            "wrote a.py",
            &["c1", "write_file"],
        );
        add("r2", ItemKind::AssistantMessage, "Done.", &[]);
    }
    std::fs::write(folder.join("work/a.py"), "x = 1").unwrap();
    std::fs::write(folder.join("script.json"), r#"{"steps": []}"#).unwrap();
    let list = folder.join("cases.json");
    let one = r#"[{"id": "a", "ledger": "run.sqlite", "folder": "work", "start": "start"}]"#;
    std::fs::write(&list, one).unwrap();
    let before = std::fs::read(&database).unwrap();

    let binary = mock_binary();
    let mock = catalysta_exp::mock::start(&binary, &folder.join("script.json"), 65_536).unwrap();
    let endpoint: Endpoint =
        serde_json::from_value(serde_json::json!({"base_url": "", "model": "m"})).unwrap();
    let profile = profile_for(&endpoint, &arm("A").unwrap(), &mock.base_url);
    let goal = Goal {
        text: "It holds.".into(),
        checks: vec![],
    };
    let out = folder.join("answers.jsonl");
    let cases = load(&list).unwrap();
    assert_eq!(run(&profile, &cases, &goal, 2, &out).unwrap(), 2);
    assert_eq!(run(&profile, &cases, &goal, 3, &out).unwrap(), 1, "resumes");
    let answers: Vec<Answer> = read_lines(&out).unwrap();
    assert_eq!(answers.len(), 3);
    assert!(answers
        .iter()
        .all(|a| a.verdict == "met" && a.prompt_tokens > 0));
    assert_eq!(std::fs::read(&database).unwrap(), before);

    std::fs::create_dir(folder.join("work/.exp-suite")).unwrap();
    assert!(load(&list)
        .unwrap_err()
        .to_string()
        .contains("hidden suite"));
    let _ = std::fs::remove_dir_all(&folder);
}
