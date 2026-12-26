//! The summary replay (B-029): recorded compactions and folds are summarized
//! again, so two wordings of the prompts can be compared on the same history.
//!
//! [`prepare`] rebuilds the summarizer requests of finished runs with this
//! build's prompts, [`send`] sends prepared requests to the model server, and
//! [`check`] applies this build's validation to the replies. Requests for the
//! old wording are prepared and checked by a build from before the change.
//! Run records are only read. No reply is ever part of a scored run.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use catalysta_core::context::compaction::{self, CompactionSettings};
use catalysta_core::context::folding::{self, FoldSettings};
use catalysta_core::context::pipeline::{profile_budget, thinking_budget, thinking_plan};
use catalysta_core::context::{
    branch, estimate, view, ContextOperation, ItemKind, LedgerItem, LedgerStore, OperationKind,
    SqliteLedgerStore,
};
use catalysta_core::conversation::Message;
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::provider::traits::{ChatOptions, Provider};
use serde::{Deserialize, Serialize};

/// Which summary a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SummaryKind {
    Compaction,
    Fold,
}

/// One prepared summarizer request, with what validation needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayRequest {
    /// The run, the kind, and the summary's position among the run's own.
    pub id: String,
    pub kind: SummaryKind,
    pub cap_tokens: u32,
    /// Files that the replaced items changed.
    pub modified: Vec<String>,
    /// Failures that a fold never recovered from.
    pub unresolved: Vec<String>,
    pub messages: Vec<Message>,
}

/// One reply of the model server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReplayReply {
    pub id: String,
    pub text: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub seconds: f64,
}

/// What this build's validation says of a reply.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub id: String,
    /// Valid without trimming, as `AC-EX-6` counts it.
    pub valid: bool,
    /// Why not, when it is not.
    pub problem: Option<String>,
}

/// Up to `count` indexes out of `len`, evenly spread and away from the ends.
fn spread(len: usize, count: usize) -> Vec<usize> {
    if len <= count {
        return (0..len).collect();
    }
    (1..=count).map(|k| k * len / (count + 1)).collect()
}

/// A recorded summary with the operation that committed it.
struct Recorded<'a> {
    kind: SummaryKind,
    summary: &'a LedgerItem,
    operation: &'a ContextOperation,
}

fn recorded<'a>(
    items: &'a [LedgerItem],
    operations: &'a [ContextOperation],
    kind: SummaryKind,
) -> Vec<Recorded<'a>> {
    let wanted = match kind {
        SummaryKind::Compaction => OperationKind::Compact,
        SummaryKind::Fold => OperationKind::Fold,
    };
    items
        .iter()
        .filter(|item| item.kind == ItemKind::Summary)
        .filter_map(|summary| {
            let operation = operations
                .iter()
                .find(|o| o.kind == wanted && o.item_ids == summary.refs)?;
            Some(Recorded {
                kind,
                summary,
                operation,
            })
        })
        .collect()
}

/// The request for one recorded summary, rebuilt from the history as it was
/// before that summary. `None` when it cannot be one request.
fn rebuild(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    recorded: &Recorded<'_>,
    id: String,
    input_budget: u32,
) -> Option<ReplayRequest> {
    let before: Vec<LedgerItem> = items
        .iter()
        .filter(|i| i.seq < recorded.summary.seq)
        .cloned()
        .collect();
    let earlier: Vec<ContextOperation> = operations
        .iter()
        .filter(|o| o.seq < recorded.operation.seq)
        .cloned()
        .collect();
    let shown = view::compute(&before, &earlier);
    let replaced = &recorded.summary.refs;
    let fits = |messages: &[Message]| {
        let tokens = messages.iter().map(|m| estimate::item_tokens(&m.content));
        estimate::request_tokens(tokens) <= input_budget
    };
    let (cap_tokens, messages, summarized, unresolved) = match recorded.kind {
        SummaryKind::Compaction => {
            let share = CompactionSettings::default().summary_cap_percent;
            let cap = (u64::from(input_budget) * u64::from(share) / 100) as u32;
            let messages = compaction::largest_fitting(
                |item_cap| compaction::request(&before, &shown, replaced, cap, item_cap),
                fits,
            );
            let fresh = compaction::fresh_items(&before, replaced);
            (cap, messages, fresh, Vec::new())
        }
        SummaryKind::Fold => {
            let members: HashSet<String> = branch::branches(&earlier)
                .into_iter()
                .find(|b| replaced.iter().all(|id| b.items.contains(id)))?
                .items
                .into_iter()
                .collect();
            let original = before
                .iter()
                .filter(|i| members.contains(&i.id))
                .map(|i| i.token_estimate)
                .sum();
            let cap = folding::cap_tokens(&FoldSettings::default(), input_budget, original);
            let messages = compaction::largest_fitting(
                |item_cap| folding::request(&before, &shown, replaced, cap, item_cap),
                fits,
            );
            let unresolved = folding::unresolved_failures(&before, replaced);
            (cap, messages, replaced.clone(), unresolved)
        }
    };
    if summarized.is_empty() || !fits(&messages) {
        return None;
    }
    Some(ReplayRequest {
        id,
        kind: recorded.kind,
        cap_tokens,
        modified: compaction::modified_files(&before, &summarized),
        unresolved,
        messages,
    })
}

/// Rebuild up to `per_kind` compactions and as many folds from each ledger,
/// evenly spread over its run.
///
/// # Errors
/// When a ledger cannot be read.
pub fn prepare(
    ledgers: &[PathBuf],
    per_kind: usize,
    input_budget: u32,
) -> Result<Vec<ReplayRequest>> {
    let mut requests = Vec::new();
    for path in ledgers {
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .with_context(|| format!("{} has no name", path.display()))?;
        let ledger = SqliteLedgerStore::open(path)?;
        for conversation in ledger.conversations()? {
            let items = ledger.items(&conversation.id)?;
            let operations = ledger.operations(&conversation.id)?;
            for (kind, label) in [
                (SummaryKind::Compaction, "compaction"),
                (SummaryKind::Fold, "fold"),
            ] {
                let all = recorded(&items, &operations, kind);
                for at in spread(all.len(), per_kind) {
                    let id = format!("{name}-{label}-{at}");
                    requests.extend(rebuild(&items, &operations, &all[at], id, input_budget));
                }
            }
        }
    }
    Ok(requests)
}

/// Read a file of one JSON value per line.
///
/// # Errors
/// When the file cannot be read or a line does not parse.
pub fn read_lines<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Vec<T>> {
    std::fs::read_to_string(path)
        .with_context(|| format!("reading {}", path.display()))?
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).with_context(|| format!("in {}", path.display())))
        .collect()
}

/// Write one JSON value per line to a new file.
///
/// # Errors
/// When the file exists or cannot be written.
pub fn write_lines<T: Serialize>(path: &Path, values: &[T]) -> Result<()> {
    if path.exists() {
        bail!("{} already exists", path.display());
    }
    let mut text = String::new();
    for value in values {
        text.push_str(&serde_json::to_string(value)?);
        text.push('\n');
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

/// Send every request that has no reply in `out` yet, one at a time, with the
/// options a run's summarizer uses, and append each reply to `out`.
///
/// # Errors
/// When a request fails; what was answered before is kept.
pub fn send(
    profile: &catalysta_core::settings::ProviderProfile,
    requests: &[ReplayRequest],
    out: &Path,
) -> Result<usize> {
    let answered: HashSet<String> = if out.exists() {
        let replies: Vec<ReplayReply> = read_lines(out)?;
        replies.into_iter().map(|r| r.id).collect()
    } else {
        HashSet::new()
    };
    let provider = OpenAiCompatibleProvider::with_api_key(profile.clone(), None);
    let budget = profile_budget(profile)?;
    let thinking = thinking_plan(profile);
    let options = ChatOptions {
        max_tokens: Some(budget.reserve),
        include_usage: true,
        reasoning_effort: thinking.reasoning_effort.map(str::to_string),
        disable_thinking: thinking.disable_thinking,
        reasoning_budget: thinking_budget(&thinking, &budget),
        ..ChatOptions::default()
    };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .with_context(|| format!("opening {}", out.display()))?;
    let mut sent = 0;
    for request in requests.iter().filter(|r| !answered.contains(&r.id)) {
        let started = Instant::now();
        let reply = provider
            .chat_with_options(request.messages.clone(), &options, None, &mut |_| Ok(()))
            .with_context(|| format!("sending {}", request.id))?;
        let reply = ReplayReply {
            id: request.id.clone(),
            text: reply.message.content,
            prompt_tokens: reply.usage.prompt_tokens,
            completion_tokens: reply.usage.completion_tokens,
            seconds: started.elapsed().as_secs_f64(),
        };
        writeln!(file, "{}", serde_json::to_string(&reply)?)?;
        file.flush()?;
        sent += 1;
    }
    Ok(sent)
}

/// Validate each reply as a run would have.
///
/// # Errors
/// When a reply belongs to no request.
pub fn check(requests: &[ReplayRequest], replies: &[ReplayReply]) -> Result<Vec<Verdict>> {
    replies
        .iter()
        .map(|reply| {
            let request = requests
                .iter()
                .find(|r| r.id == reply.id)
                .with_context(|| format!("no request {}", reply.id))?;
            let (modified, cap) = (&request.modified, request.cap_tokens);
            let checked = match request.kind {
                SummaryKind::Compaction => compaction::validate(&reply.text, modified, cap),
                SummaryKind::Fold => {
                    folding::validate(&reply.text, modified, &request.unresolved, cap)
                }
            };
            let problem = match checked {
                Ok(checked) if checked.trimmed => Some("over its limit, trimmed".to_string()),
                Ok(_) => None,
                Err(problem) => Some(problem),
            };
            Ok(Verdict {
                id: reply.id.clone(),
                valid: problem.is_none(),
                problem,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalysta_core::context::{NewItem, NewOperation};

    #[test]
    fn picks_are_spread_and_never_repeat() {
        assert_eq!(spread(0, 2), Vec::<usize>::new());
        assert_eq!(spread(2, 2), vec![0, 1]);
        assert_eq!(spread(9, 2), vec![3, 6]);
        assert_eq!(spread(17, 2), vec![5, 11]);
    }

    #[test]
    fn a_compaction_is_rebuilt_from_the_history_before_it() {
        let dir = std::env::temp_dir().join(format!("catalysta-replay-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("run.sqlite");
        let _ = std::fs::remove_file(&path);
        {
            let ledger = SqliteLedgerStore::open(&path).unwrap();
            let id = ledger.create_conversation("run").unwrap().id;
            let add = |run: &str, kind, text: &str| {
                let item = NewItem::new(&id, run, 1, kind, text);
                ledger.append_item(item).unwrap().id
            };
            add("r0", ItemKind::UserMessage, "build it");
            let note = add("r1", ItemKind::AssistantMessage, "found the parser");
            let mut summary = NewItem::new(&id, "r2", 1, ItemKind::Summary, "[Summary]");
            summary.refs = vec![note.clone()];
            let operation = NewOperation::new(OperationKind::Compact, vec![note], "full", "test");
            ledger.append_compaction(summary, operation).unwrap();
            add("r3", ItemKind::AssistantMessage, "written later");
        }
        let requests = prepare(std::slice::from_ref(&path), 2, 20_000).unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].id, "run-compaction-0");
        let sent = &requests[0].messages[1].content;
        assert!(sent.contains("found the parser") && !sent.contains("written later"));

        let reply = ReplayReply {
            id: requests[0].id.clone(),
            text: "no digest".into(),
            prompt_tokens: 1,
            completion_tokens: 1,
            seconds: 0.1,
        };
        let verdicts = check(&requests, &[reply]).unwrap();
        assert!(!verdicts[0].valid);
        assert!(verdicts[0].problem.as_deref().unwrap().contains("JSON"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
