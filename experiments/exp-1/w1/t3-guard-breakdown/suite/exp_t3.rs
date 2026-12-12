//! EXP-1 W1 task t3 hidden test: a guard refusal names the largest items.

use catalysta_core::agent::{run_loop, AgentDeps, ReadOnlyPolicy, RunConfig, RunLimits, StopReason};
use catalysta_core::context::pipeline::{run_turn, TurnDeps, TurnError};
use catalysta_core::context::view::largest_items;
use catalysta_core::context::{ItemCost, ItemKind, LedgerItem, LedgerStore, MemoryLedgerStore, NewItem};
use catalysta_core::conversation::{Message, NormalizedResponse};
use catalysta_core::provider::capabilities::ModelCapabilities;
use catalysta_core::provider::errors::ProviderError;
use catalysta_core::provider::openai::{ModelInfo, ProviderConnectivity};
use catalysta_core::provider::Provider;
use catalysta_core::request_queue::{CancellationHandle, Priority, RequestQueue};
use catalysta_core::settings::ProviderProfile;

#[derive(Debug)]
struct NeverCalled;

impl Provider for NeverCalled {
    fn id(&self) -> &str {
        "never"
    }
    fn display_name(&self) -> &str {
        "Never"
    }
    fn check_connectivity(&self) -> ProviderConnectivity {
        ProviderConnectivity::Connected {
            message: String::new(),
        }
    }
    fn discover_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }
    fn probe_capabilities(&self) -> ModelCapabilities {
        ModelCapabilities::unknown()
    }
    fn chat(
        &self,
        _messages: Vec<Message>,
        _cancel: Option<CancellationHandle>,
        _on_event: &mut dyn FnMut(NormalizedResponse) -> Result<(), ProviderError>,
    ) -> Result<NormalizedResponse, ProviderError> {
        panic!("a refused request must never be sent");
    }
}

fn profile() -> ProviderProfile {
    let mut profile = ProviderProfile::with_id("t3");
    profile.model.context_window = Some(2_048);
    profile.model.max_output_tokens = Some(256);
    profile.model.thinking_enabled = false;
    profile
}

fn seeded(ledger: &MemoryLedgerStore) -> (String, Vec<LedgerItem>) {
    let conv = ledger.create_conversation("t3").unwrap();
    for (kind, text) in [
        (ItemKind::System, "Be brief and careful with every answer."),
        (ItemKind::UserMessage, "hi"),
        (ItemKind::AssistantMessage, "Hello! How can I help you today with your code?"),
    ] {
        ledger.append_item(NewItem::new(&conv.id, "r", 1, kind, text)).unwrap();
    }
    let items = ledger.items(&conv.id).unwrap();
    (conv.id, items)
}

#[test]
fn largest_items_are_sorted_with_ties_in_ledger_order() {
    let ledger = MemoryLedgerStore::default();
    let conv = ledger.create_conversation("x").unwrap();
    for text in ["aaaa bbbb", "one", "aaaa cccc", "a much longer item with many more words in it"] {
        ledger
            .append_item(NewItem::new(&conv.id, "r", 1, ItemKind::UserMessage, text))
            .unwrap();
    }
    let items = ledger.items(&conv.id).unwrap();
    let refs: Vec<&LedgerItem> = items.iter().collect();
    let top = largest_items(&refs, 3);
    assert_eq!(top.len(), 3);
    assert_eq!(top[0].item_id.as_deref(), Some(items[3].id.as_str()));
    assert_eq!(top[1].item_id.as_deref(), Some(items[0].id.as_str()), "tie: earlier first");
    assert_eq!(top[2].item_id.as_deref(), Some(items[2].id.as_str()));
    assert_eq!(top[0].tokens, items[3].token_estimate);
    assert_eq!(top[0].kind, ItemKind::UserMessage);
    assert!(largest_items(&refs, 10).len() == 4);
}

#[test]
fn a_refusal_lists_the_largest_items_including_the_new_input() {
    let ledger = MemoryLedgerStore::default();
    let (conv, items) = seeded(&ledger);
    let queue = RequestQueue::default();
    let profile = profile();
    let deps = TurnDeps {
        ledger: &ledger,
        calibration: &ledger,
        queue: &queue,
        provider: &NeverCalled,
        profile: &profile,
    };
    let huge = "word ".repeat(4_000);
    let huge_tokens = NewItem::new(&conv, "r", 2, ItemKind::UserMessage, huge.as_str()).token_estimate;
    let (entry, _) = queue.enqueue(Priority::Foreground, "t").unwrap();
    let refused = run_turn(&deps, &conv, &huge, entry.id, entry.cancel, &mut |_| {});
    let Err(TurnError::Guard(refusal)) = refused else {
        panic!("expected a guard refusal, got {refused:?}");
    };
    let expected = vec![
        ItemCost {
            kind: ItemKind::UserMessage,
            tokens: huge_tokens,
            item_id: None,
        },
        ItemCost {
            kind: ItemKind::AssistantMessage,
            tokens: items[2].token_estimate,
            item_id: Some(items[2].id.clone()),
        },
        ItemCost {
            kind: ItemKind::System,
            tokens: items[0].token_estimate,
            item_id: Some(items[0].id.clone()),
        },
    ];
    assert_eq!(refusal.largest, expected);
    let text = refusal.to_string();
    let tail = format!(
        " Largest items: user_message {huge_tokens}, assistant_message {}, system {}.",
        items[2].token_estimate, items[0].token_estimate
    );
    assert!(text.ends_with(&tail), "{text}");
    let json = serde_json::to_value(&refusal).unwrap();
    assert_eq!(json["largest"][0]["kind"], "user_message");
    assert!(json["largest"][0]["itemId"].is_null());
    assert_eq!(ledger.items(&conv).unwrap().len(), 3, "nothing recorded");
}

#[test]
fn an_agent_run_reports_the_refusal_summary() {
    let ledger = MemoryLedgerStore::default();
    let (conv, _) = seeded(&ledger);
    let queue = RequestQueue::default();
    let profile = profile();
    let registry = catalysta_core::tools::builtin_registry(
        catalysta_core::tools::command::Shell::platform_default(),
    );
    let dir = std::env::temp_dir().join(format!("exp-t3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let workspace = catalysta_core::workspace::Workspace::new(&dir).unwrap();
    let deps = AgentDeps {
        turn: TurnDeps {
            ledger: &ledger,
            calibration: &ledger,
            queue: &queue,
            provider: &NeverCalled,
            profile: &profile,
        },
        blobs: &ledger,
        executions: &ledger,
        registry: &registry,
        policy: &ReadOnlyPolicy,
        workspace: &workspace,
    };
    let prompt = "word ".repeat(4_000);
    let config = RunConfig {
        conversation_id: &conv,
        system_prompt: None,
        prompt: &prompt,
        limits: RunLimits::default(),
    };
    let report = run_loop(&deps, &config, &CancellationHandle::new(), &mut |_| {});
    assert!(matches!(report.stop, StopReason::BudgetRefused { .. }), "{report:?}");
    let summary = report.refusal_summary.expect("a refusal summary");
    assert!(summary.contains(" Largest items: user_message "), "{summary}");
}
