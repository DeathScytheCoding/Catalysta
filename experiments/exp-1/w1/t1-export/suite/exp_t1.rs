//! EXP-1 W1 task t1 hidden test: Markdown export of a conversation.

use catalysta_core::context::export::to_markdown;
use catalysta_core::context::{ItemKind, LedgerStore, NewItem, SqliteLedgerStore};

fn fill(store: &dyn LedgerStore) -> String {
    let conv = store.create_conversation("t1").unwrap();
    let id = conv.id.clone();
    let add = |kind: ItemKind, content: &str, refs: &[&str]| {
        let mut item = NewItem::new(&id, "r", 1, kind, content);
        item.refs = refs.iter().map(|r| r.to_string()).collect();
        store.append_item(item).unwrap();
    };
    add(ItemKind::System, "Be careful.", &[]);
    add(ItemKind::UserMessage, "Fix the bug.", &[]);
    add(ItemKind::Reasoning, "SECRET THOUGHTS", &[]);
    add(ItemKind::AssistantMessage, "Looking.", &[]);
    add(
        ItemKind::ToolCall,
        r#"[{"id":"c1","function_name":"read_file","arguments":{"path":"src/lib.rs"}},{"id":"c2","function_name":"git_status","arguments":{}}]"#,
        &["c1", "c2"],
    );
    add(ItemKind::ToolResult, "fn main() {}", &["c1", "read_file"]);
    add(ItemKind::ToolResult, "clean", &["c2"]);
    add(ItemKind::UsageReport, "{\"reported\":true}", &[]);
    add(ItemKind::AssistantMessage, "", &[]);
    add(ItemKind::AssistantMessage, "Done.  \n\n", &[]);
    id
}

const EXPECTED: &str = "# Conversation\n\n\
### System\n\nBe careful.\n\n\
### User\n\nFix the bug.\n\n\
### Assistant\n\nLooking.\n\n\
#### Tool call `read_file`\n\n```json\n{\"path\":\"src/lib.rs\"}\n```\n\n\
#### Tool call `git_status`\n\n```json\n{}\n```\n\n\
#### Tool result `read_file`\n\n```text\nfn main() {}\n```\n\n\
#### Tool result `unknown`\n\n```text\nclean\n```\n\n\
### Assistant\n\nDone.\n";

#[test]
fn renders_items_in_order_without_reasoning_or_usage() {
    let store = catalysta_core::context::MemoryLedgerStore::default();
    let id = fill(&store);
    let markdown = to_markdown(&store.items(&id).unwrap());
    assert_eq!(markdown, EXPECTED);
    assert!(!markdown.contains("SECRET"));
}

#[test]
fn an_empty_ledger_renders_the_heading_only() {
    assert_eq!(to_markdown(&[]), "# Conversation\n");
}

#[test]
fn the_cli_prints_the_export() {
    let dir = std::env::temp_dir().join(format!("exp-t1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("ledger.sqlite");
    let id = {
        let store = SqliteLedgerStore::open(&db).unwrap();
        fill(&store)
    };
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_catalysta-exp"))
        .args(["export", "--db"])
        .arg(&db)
        .args(["--conversation", &id])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), EXPECTED);
    let unknown = std::process::Command::new(env!("CARGO_BIN_EXE_catalysta-exp"))
        .args(["export", "--db"])
        .arg(&db)
        .args(["--conversation", "conv_missing"])
        .output()
        .unwrap();
    assert!(unknown.status.success());
    assert_eq!(String::from_utf8_lossy(&unknown.stdout), "# Conversation\n");
    let _ = std::fs::remove_dir_all(&dir);
}
