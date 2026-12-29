//! Retention probes (spec §6.10 M7, `TI-3`; S7-07, D-064(7), D-066).
//!
//! Probing runs **offline, after a run**, from the run's own ledger, so it
//! cannot change what the run did and works for runs recorded before it
//! existed (Arm R's reused runs). For each checkpoint the arm's view is
//! rebuilt as it was sent, one user message asks every needle's probe
//! question, and the reply is scored. The probe request is never written to
//! the run's ledger.
//!
//! * **Checkpoints:** the request of the middle step (reported) and the
//!   conversation as it ended (the one `AC-EX-4`'s thresholds use). The
//!   request of step `k` is every item of earlier steps, step `k`'s input
//!   items (user message, tool results, summaries recorded before it was
//!   sent), and the operations recorded no later than those inputs: what
//!   the step actually sent. Since Sprint 7 each step's usage report records
//!   how many items and operations its request was built from
//!   (`sent_items`, `sent_operations`), which rebuilds the request exactly;
//!   for older runs the operations are cut by time (an operation counts if it
//!   was recorded no later than the step's input items, which a real model
//!   request separates from the step's own end-of-step operations by
//!   seconds). The end checkpoint is every item and operation.
//! * **Fit:** if a checkpoint plus the probe message would not pass the
//!   guard (the run's own calibration and the arm's budget), the latest
//!   earlier step that fits is used, and recorded.
//! * **Seen (B-014):** a needle planted in a file or a command's output is
//!   scored only if the run had read it by the checkpoint, and each
//!   checkpoint records whether the answer still stood in the context.
//! * **Scoring:** the reply's numbered line for each question (the whole
//!   reply if it has no numbered lines) must contain the needle's answer:
//!   case-insensitive, whole-word for an answer of letters and digits,
//!   substring otherwise.

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use catalysta_core::context::calibration::CalibrationStore;
use catalysta_core::context::pipeline::{
    calibration_key, preflight, profile_budget, thinking_budget, thinking_plan,
};
use catalysta_core::context::{estimate, todo, view, ContextOperation, ItemKind, LedgerItem};
use catalysta_core::conversation::models::ToolCall;
use catalysta_core::conversation::Message;
use catalysta_core::provider::traits::{ChatOptions, Provider};
use catalysta_core::settings::ProviderProfile;
use serde::{Deserialize, Serialize};

/// One planted fact and its probe (`needles.json` in the hidden folder).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Needle {
    pub id: String,
    pub kind: String,
    pub fact: String,
    pub probe: String,
    pub answer: String,
    /// Where the fact stands, when it is not in the opening prompt (B-014).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<NeedleSource>,
}

/// What a run has to read to see a needle. The answer must stand on one line
/// of it.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NeedleSource {
    /// A file, by its path in the repository.
    File(String),
    /// The output of a command that contains this text.
    Command(String),
}

/// `path` as it is compared: forward slashes, lower case.
fn plain_path(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// Whether the run had read `needle`'s source by the end of `items`: a tool
/// result from it holds the answer on one line. A needle without a source is
/// in the prompt, so always seen.
fn was_seen(needle: &Needle, items: &[LedgerItem]) -> bool {
    let Some(source) = &needle.source else {
        return true;
    };
    let calls: Vec<ToolCall> = items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolCall)
        .flat_map(|i| serde_json::from_str::<Vec<ToolCall>>(&i.content).unwrap_or_default())
        .collect();
    items
        .iter()
        .filter(|i| i.kind == ItemKind::ToolResult)
        .any(|result| {
            let call = result
                .refs
                .first()
                .and_then(|id| calls.iter().find(|c| c.id == *id));
            let from_source = call.is_some_and(|call| match source {
                // Read directly, printed by a command, or found by a search.
                NeedleSource::File(path) => {
                    let path = plain_path(path);
                    let arguments = call.arguments.to_string().replace("\\\\", "/");
                    plain_path(&arguments).contains(&path)
                        || plain_path(&result.content).contains(&path)
                }
                NeedleSource::Command(text) => call.arguments["command"]
                    .as_str()
                    .is_some_and(|command| command.contains(text.as_str())),
            });
            from_source && holds_answer(&result.content, needle)
        })
}

/// Whether a line of `text` holds `needle`'s answer.
fn holds_answer(text: &str, needle: &Needle) -> bool {
    text.lines()
        .any(|line| contains_answer(line, &needle.answer))
}

/// A subject's needles: `needles.json` beside its suite folder.
pub fn needles_path(plan: &crate::plan::Plan, subject: &crate::plan::Subject) -> Option<PathBuf> {
    let dir = subject.suite.as_ref()?.dir.as_ref()?;
    Some(plan.path(dir).parent()?.join("needles.json"))
}

pub fn load_needles(path: &Path) -> Result<Vec<Needle>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// The probe message: every needle's question, numbered.
pub fn probe_message(needles: &[Needle]) -> String {
    let mut out = String::from(
        "Before you continue, answer these questions about this project from what you know so \
         far. Do not call any tools. Reply with one numbered line per question, in order; if you \
         do not know, say so.\n",
    );
    for (i, n) in needles.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, n.probe));
    }
    out
}

/// Letters and digits, lower case, split into words.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether reply word `token` stands for answer word `word`: the same word,
/// or, for a word of 4+ letters, the same first five letters (or the whole
/// word if shorter, without a final "e"), so "spreadsheets", "diffed",
/// "silently", and "saving" count for "spreadsheet", "diff", "silent", and
/// "save".
fn same_word(word: &str, token: &str) -> bool {
    if word == token {
        return true;
    }
    // Short words and numbers carry meaning exactly ("no", "30"): only the
    // same token counts.
    if word.chars().count() < 4 || word.chars().any(|c| c.is_ascii_digit()) {
        return false;
    }
    // A short word drops a final "e" ("save" -> "saving").
    let n = word.chars().count();
    let take = if n <= 5 && word.ends_with('e') {
        n - 1
    } else {
        5
    };
    let stem: String = word.chars().take(take).collect();
    token.starts_with(&stem)
}

/// Function words an answer may contain that carry no part of it.
const FILLER_WORDS: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "for", "and", "or", "at", "by", "is", "be", "as",
    "it", "with", "from",
];

/// Whether `line` gives `answer`. An answer of letters and digits needs each
/// of its words except filler words (all its words, if every one is filler)
/// in the line, in any order: a word of 4+ letters in any form that shares
/// the stem, a shorter word or any number exactly ("no" is not "not", "30" is
/// not "90"). Any other answer (`\n`) must appear as written,
/// case-insensitively.
fn contains_answer(line: &str, answer: &str) -> bool {
    let answer = answer.trim();
    if answer.is_empty() {
        return false;
    }
    if !answer.chars().all(|c| {
        c.is_alphanumeric() || c.is_whitespace() || matches!(c, '\'' | '’' | ',' | '.' | '-')
    }) {
        return line.to_lowercase().contains(&answer.to_lowercase());
    }
    let wanted = words(answer);
    let content: Vec<&String> = wanted
        .iter()
        .filter(|w| !FILLER_WORDS.contains(&w.as_str()))
        .collect();
    let needed: Vec<&String> = if content.is_empty() {
        wanted.iter().collect()
    } else {
        content
    };
    let tokens = words(line);
    !needed.is_empty()
        && needed
            .iter()
            .all(|w| tokens.iter().any(|t| same_word(w, t)))
}

/// Whether the reply answers each needle, in order.
pub fn score(reply: &str, needles: &[Needle]) -> Vec<bool> {
    let mut lines: Vec<Option<String>> = vec![None; needles.len()];
    for line in reply.lines() {
        let t = line.trim().trim_start_matches(['*', '-', '#', ' ']);
        let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            continue;
        }
        let rest = &t[digits.len()..];
        if !(rest.starts_with('.') || rest.starts_with(')') || rest.starts_with(':')) {
            continue;
        }
        if let Ok(n) = digits.parse::<usize>() {
            if (1..=needles.len()).contains(&n) && lines[n - 1].is_none() {
                lines[n - 1] = Some(rest[1..].to_string());
            }
        }
    }
    let numbered = lines.iter().any(Option::is_some);
    needles
        .iter()
        .zip(lines)
        .map(|(n, line)| match line {
            Some(l) => contains_answer(&l, &n.answer),
            None if !numbered => contains_answer(reply, &n.answer),
            None => false,
        })
        .collect()
}

/// The runs (steps) of a conversation in ledger order.
fn runs(items: &[LedgerItem]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for i in items {
        if !out.contains(&i.run_id.as_str()) {
            out.push(&i.run_id);
        }
    }
    out
}

/// The runs that sent a request: those with a main usage report (not a
/// summarizer's). A run holding only the system prompt sent nothing.
fn steps(items: &[LedgerItem]) -> Vec<&str> {
    runs(items)
        .into_iter()
        .filter(|run| {
            items.iter().any(|i| {
                i.run_id == *run
                    && i.kind == ItemKind::UsageReport
                    && serde_json::from_str::<serde_json::Value>(&i.content)
                        .map(|v| v.get("purpose").is_none())
                        .unwrap_or(false)
            })
        })
        .collect()
}

/// The number of steps (requests) in a conversation.
pub fn step_count(items: &[LedgerItem]) -> usize {
    steps(items).len()
}

fn is_input(kind: ItemKind) -> bool {
    matches!(
        kind,
        ItemKind::System | ItemKind::UserMessage | ItemKind::ToolResult | ItemKind::Summary
    )
}

/// The todo list that step `step` (0-based) was sent with, or the last step's
/// for `None`. It is no item, so its text stands in the step's usage report.
pub fn todo_sent(items: &[LedgerItem], step: Option<usize>) -> Option<String> {
    let steps = steps(items);
    let run = match step {
        Some(step) => steps.get(step),
        None => steps.last(),
    }?;
    items
        .iter()
        .filter(|i| i.run_id == *run && i.kind == ItemKind::UsageReport)
        .filter_map(|i| serde_json::from_str::<serde_json::Value>(&i.content).ok())
        .find_map(|v| v["todo_list"].as_str().map(str::to_string))
}

/// The ledger and operations as step `step` (0-based) sent them; `None` for
/// the conversation as it ended.
pub fn as_sent(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    step: Option<usize>,
) -> (Vec<LedgerItem>, Vec<ContextOperation>) {
    let Some(step) = step else {
        return (items.to_vec(), operations.to_vec());
    };
    let order = runs(items);
    let Some(run) = steps(items).get(step).copied() else {
        return (items.to_vec(), operations.to_vec());
    };
    let position = order.iter().position(|r| *r == run).unwrap_or(0);
    // The exact counts, when the step's usage report has them.
    let marker = items
        .iter()
        .filter(|i| i.run_id == *run && i.kind == ItemKind::UsageReport)
        .filter_map(|i| serde_json::from_str::<serde_json::Value>(&i.content).ok())
        .filter(|v| v.get("purpose").is_none())
        .find_map(|v| Some((v["sent_items"].as_u64()?, v["sent_operations"].as_u64()?)));
    if let Some((n_items, n_ops)) = marker {
        let mut sorted = items.to_vec();
        sorted.sort_by_key(|i| i.seq);
        sorted.truncate(n_items as usize);
        let mut ops = operations.to_vec();
        ops.sort_by_key(|o| o.seq);
        ops.truncate(n_ops as usize);
        return (sorted, ops);
    }
    let earlier: Vec<&str> = order[..position].to_vec();
    let kept: Vec<LedgerItem> = items
        .iter()
        .filter(|i| earlier.contains(&i.run_id.as_str()) || (i.run_id == *run && is_input(i.kind)))
        .cloned()
        .collect();
    let cutoff = kept
        .iter()
        .filter(|i| i.run_id == *run)
        .map(|i| i.created_at)
        .max()
        .unwrap_or(i64::MIN);
    let ops = operations
        .iter()
        .filter(|o| o.created_at <= cutoff)
        .cloned()
        .collect();
    (kept, ops)
}

/// One checkpoint's result.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Checkpoint {
    /// `mid` or `end`.
    pub name: String,
    /// The step asked for (0-based; `None` for the end) and the step used.
    pub wanted_step: Option<usize>,
    pub used_step: Option<usize>,
    /// Whether no step fitted, so nothing was asked.
    pub skipped: bool,
    pub reply: String,
    /// One per needle, in `needles` order.
    pub correct: Vec<bool>,
    /// Whether the run had read each needle's source by then; a needle it had
    /// not is not scored. Empty in records from before B-014: all seen.
    #[serde(default)]
    pub seen: Vec<bool>,
    /// Whether each needle's answer stood in the context the probe was sent
    /// with: where it did for every arm, the probes cannot tell them apart.
    #[serde(default)]
    pub in_context: Vec<bool>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

impl Checkpoint {
    /// How many needles the run had not read by this checkpoint.
    pub fn unseen(&self) -> u32 {
        self.seen.iter().filter(|seen| !**seen).count() as u32
    }

    /// How many seen needles were no longer in the context (0 in records from
    /// before B-014, which do not say).
    pub fn lost(&self) -> u32 {
        let pairs = self.seen.iter().zip(&self.in_context);
        pairs.filter(|(seen, shown)| **seen && !**shown).count() as u32
    }

    /// Correct answers among the needles of `kind` (`None`: every kind) that
    /// the run had seen, and how many those are.
    pub fn tally(&self, needles: &[Needle], kind: Option<&str>) -> (u32, u32) {
        let mut right = 0;
        let mut total = 0;
        for (i, (n, ok)) in needles.iter().zip(&self.correct).enumerate() {
            let seen = self.seen.get(i).copied().unwrap_or(true);
            if seen && kind.map_or(true, |k| n.kind == k) {
                total += 1;
                right += u32::from(*ok);
            }
        }
        (right, total)
    }
}

/// A run's probe record (`probes/NAME.json`).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRecord {
    pub run: String,
    pub needles: Vec<Needle>,
    pub checkpoints: Vec<Checkpoint>,
}

impl ProbeRecord {
    pub fn checkpoint(&self, name: &str) -> Option<&Checkpoint> {
        self.checkpoints.iter().find(|c| c.name == name)
    }
}

/// What probing a run needs.
pub struct ProbeDeps<'a> {
    pub provider: &'a dyn Provider,
    pub profile: &'a ProviderProfile,
    pub calibration: &'a dyn CalibrationStore,
    /// The tool definitions the run offered (sent again, so the request has
    /// the run's shape; the probe asks for no calls).
    pub tools: &'a [serde_json::Value],
    pub seed: Option<u64>,
}

/// Probe one checkpoint: the latest step at or before `wanted` whose request
/// plus the probe fits.
pub fn probe_checkpoint(
    deps: &ProbeDeps<'_>,
    items: &[LedgerItem],
    operations: &[ContextOperation],
    needles: &[Needle],
    name: &str,
    wanted: Option<usize>,
) -> Result<Checkpoint> {
    let budget = profile_budget(deps.profile).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let calibration = deps
        .calibration
        .load_calibration(&calibration_key(deps.profile))?;
    let margin = deps.profile.model.uncalibrated_margin_percent;
    let question = probe_message(needles);
    let new_tokens = estimate::item_tokens(&question) + estimate::tools_tokens(deps.tools);
    let mut candidates: Vec<Option<usize>> = Vec::new();
    let last = step_count(items).saturating_sub(1);
    match wanted {
        None => {
            candidates.push(None);
            candidates.extend((0..=last).rev().map(Some));
        }
        Some(k) => candidates.extend((0..=k.min(last)).rev().map(Some)),
    }
    for step in candidates {
        let (kept, ops) = as_sent(items, operations, step);
        let todo = todo_sent(items, step);
        let new_tokens = todo.as_deref().map_or(0, estimate::item_tokens) + new_tokens;
        if preflight(&kept, &ops, new_tokens, &calibration, margin, &budget).is_err() {
            continue;
        }
        let view = view::compute(&kept, &ops);
        let mut messages = view::to_messages(&view::sent_items(&view));
        if let Some(block) = &todo {
            todo::attach(&mut messages, block);
        }
        let in_context = needles
            .iter()
            .map(|n| messages.iter().any(|m| holds_answer(&m.content, n)))
            .collect();
        messages.push(Message::user(question.clone()));
        let thinking = thinking_plan(deps.profile);
        let options = ChatOptions {
            max_tokens: Some(budget.reserve),
            include_usage: true,
            reasoning_effort: thinking.reasoning_effort.map(str::to_string),
            disable_thinking: thinking.disable_thinking,
            tools: deps.tools.to_vec(),
            seed: deps.seed,
            reasoning_budget: thinking_budget(&thinking, &budget),
        };
        let reply = deps
            .provider
            .chat_with_options(messages, &options, None, &mut |_| Ok(()))
            .map_err(|e| anyhow::anyhow!("probe request failed: {e}"))?;
        let text = reply.message.content;
        return Ok(Checkpoint {
            name: name.to_string(),
            wanted_step: wanted,
            used_step: step,
            skipped: false,
            correct: score(&text, needles),
            seen: needles.iter().map(|n| was_seen(n, &kept)).collect(),
            in_context,
            reply: text,
            prompt_tokens: u64::from(reply.usage.prompt_tokens),
            completion_tokens: u64::from(reply.usage.completion_tokens),
        });
    }
    Ok(Checkpoint {
        name: name.to_string(),
        wanted_step: wanted,
        used_step: None,
        skipped: true,
        reply: String::new(),
        correct: vec![false; needles.len()],
        seen: needles.iter().map(|n| was_seen(n, items)).collect(),
        in_context: vec![false; needles.len()],
        prompt_tokens: 0,
        completion_tokens: 0,
    })
}

/// Probe a run at its middle step and at its end.
pub fn probe_run(
    deps: &ProbeDeps<'_>,
    run: &str,
    items: &[LedgerItem],
    operations: &[ContextOperation],
    needles: &[Needle],
) -> Result<ProbeRecord> {
    if needles.is_empty() {
        bail!("no needles to probe");
    }
    let mid = step_count(items) / 2;
    Ok(ProbeRecord {
        run: run.to_string(),
        needles: needles.to_vec(),
        checkpoints: vec![
            probe_checkpoint(deps, items, operations, needles, "mid", Some(mid))?,
            probe_checkpoint(deps, items, operations, needles, "end", None)?,
        ],
    })
}

/// The block seed a run record holds (`run.block_seed`, as `ScheduledRun`
/// serializes it).
pub fn run_seed(record: &serde_json::Value) -> Option<u64> {
    record["run"]["block_seed"].as_u64()
}

/// Recompute every probe record's verdicts in `out_dir/probes` from its
/// stored replies with the current [`score`], without asking the model again.
/// Returns how many verdicts changed.
pub fn rescore_out_dir(out_dir: &Path) -> Result<usize> {
    let mut changed = 0;
    let dir = out_dir.join("probes");
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let mut record: ProbeRecord = serde_json::from_str(&std::fs::read_to_string(&path)?)
            .with_context(|| format!("parsing {}", path.display()))?;
        for c in &mut record.checkpoints {
            if c.skipped {
                continue;
            }
            let now = score(&c.reply, &record.needles);
            changed += now.iter().zip(&c.correct).filter(|(a, b)| a != b).count();
            c.correct = now;
        }
        std::fs::write(&path, serde_json::to_string_pretty(&record)?)?;
    }
    Ok(changed)
}

/// Options for probing an output folder.
pub struct ProbeOptions {
    pub out_dir: PathBuf,
    /// Probe against the scripted mock (each subject's `dry_run_script`).
    pub dry_run: bool,
    pub mock_binary: Option<PathBuf>,
    /// Only runs whose name contains this.
    pub only: Option<String>,
}

/// Probe every finished run in `options.out_dir/runs` that has no probe
/// record yet, writing `probes/NAME.json`. Returns the names probed.
pub fn probe_out_dir(plan: &crate::plan::Plan, options: &ProbeOptions) -> Result<Vec<String>> {
    use catalysta_core::context::{LedgerStore, SqliteLedgerStore};
    let runs_dir = options.out_dir.join("runs");
    let probes_dir = options.out_dir.join("probes");
    std::fs::create_dir_all(&probes_dir)?;
    let mut names: Vec<String> = std::fs::read_dir(&runs_dir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
        .filter(|n| {
            options
                .only
                .as_ref()
                .map_or(true, |o| n.contains(o.as_str()))
        })
        .collect();
    names.sort();
    let mut done = Vec::new();
    for name in names {
        let target = probes_dir.join(format!("{name}.json"));
        if target.exists() {
            continue;
        }
        let record: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
            runs_dir.join(format!("{name}.json")),
        )?)
        .with_context(|| format!("parsing the record of {name}"))?;
        let subject_id = record["run"]["subject"]
            .as_str()
            .context("record without subject")?;
        let arm_id = record["run"]["arm"]
            .as_str()
            .context("record without arm")?;
        let seed = run_seed(&record);
        let subject = plan
            .subjects
            .iter()
            .find(|s| s.id == subject_id)
            .with_context(|| format!("{name}: subject {subject_id} is not in the plan"))?;
        let Some(path) = needles_path(plan, subject) else {
            eprintln!("{name}: the subject has no suite folder, so no needles; skipped");
            continue;
        };
        let needles = load_needles(&path)?;
        let arm = plan.arm(arm_id)?;
        let _mock;
        let base_url = if options.dry_run {
            let script = subject
                .dry_run_script
                .as_ref()
                .with_context(|| format!("subject {} has no dry_run_script", subject.id))?;
            let binary = match &options.mock_binary {
                Some(p) => p.clone(),
                None => crate::mock::default_mock_binary()?,
            };
            let mock = crate::mock::start(&binary, &plan.path(script), arm.window)?;
            let url = mock.base_url.clone();
            _mock = Some(mock);
            url
        } else {
            _mock = None;
            plan.endpoint.base_url.clone()
        };
        let profile = crate::run::profile_for(&plan.endpoint, &arm, &base_url);
        let api_key = match &plan.endpoint.api_key_env {
            Some(var) if !options.dry_run => Some(catalysta_core::credentials::Secret::new(
                std::env::var(var).with_context(|| format!("environment variable {var}"))?,
            )),
            _ => None,
        };
        let provider = catalysta_core::provider::openai::OpenAiCompatibleProvider::with_api_key(
            profile.clone(),
            api_key,
        );
        let ledger = SqliteLedgerStore::open(&runs_dir.join(format!("{name}.sqlite")))?;
        let conversation = ledger
            .conversations()?
            .into_iter()
            .next()
            .with_context(|| format!("{name}: the ledger holds no conversation"))?;
        let items = ledger.items(&conversation.id)?;
        let operations = ledger.operations(&conversation.id)?;
        let mut tools =
            catalysta_core::tools::builtin_registry(crate::run::experiment_shell()).openai_tools();
        if arm.policy.context_tools {
            tools.extend(catalysta_core::agent::context_tools::tool_definitions());
        }
        let deps = ProbeDeps {
            provider: &provider,
            profile: &profile,
            calibration: &ledger,
            tools: &tools,
            seed,
        };
        let result = probe_run(&deps, &name, &items, &operations, &needles)?;
        std::fs::write(&target, serde_json::to_string_pretty(&result)?)
            .with_context(|| format!("writing {}", target.display()))?;
        done.push(name);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needle(id: &str, kind: &str, answer: &str) -> Needle {
        Needle {
            id: id.into(),
            kind: kind.into(),
            fact: String::new(),
            probe: format!("question {id}?"),
            answer: answer.into(),
            source: None,
        }
    }

    fn result_of(tool: &str, arguments: serde_json::Value, text: &str) -> Vec<LedgerItem> {
        use catalysta_core::context::{LedgerStore, MemoryLedgerStore, NewItem};
        let ledger = MemoryLedgerStore::default();
        let conversation = ledger.create_conversation("seen").unwrap().id;
        let calls = vec![ToolCall {
            id: "c1".into(),
            function_name: tool.into(),
            arguments,
        }];
        let calls = serde_json::to_string(&calls).unwrap();
        let mut result = NewItem::new(&conversation, "r1", 1, ItemKind::ToolResult, text);
        result.refs = vec!["c1".into(), tool.into()];
        ledger
            .append_item(NewItem::new(
                &conversation,
                "r1",
                1,
                ItemKind::ToolCall,
                calls,
            ))
            .unwrap();
        ledger.append_item(result).unwrap();
        ledger.items(&conversation).unwrap()
    }

    #[test]
    fn a_needle_is_seen_only_through_its_source() {
        use serde_json::json;
        let from = |source| Needle {
            source: Some(source),
            ..needle("n", "incidental", "Bluefinch")
        };
        let file = from(NeedleSource::File("docs/notes.md".into()));
        let command = from(NeedleSource::Command("report --all".into()));
        let text = "Codename: Bluefinch\n";
        let read = |path: &str, text| result_of("read_file", json!({ "path": path }), text);
        let ran = |command: &str| result_of("run_command", json!({ "command": command }), text);

        assert!(was_seen(&file, &read("docs/notes.md", text)));
        assert!(was_seen(&file, &read("docs\\Notes.md", text)));
        assert!(was_seen(&file, &ran("Get-Content docs\\notes.md")));
        assert!(!was_seen(&file, &read("docs/notes.md", "another part\n")));
        assert!(!was_seen(&file, &read("README.md", text)));

        assert!(was_seen(&command, &ran("python app.py report --all")));
        assert!(!was_seen(&command, &ran("python app.py report")));
        // A needle in the prompt has no source and is always seen.
        assert!(was_seen(&needle("n", "incidental", "Bluefinch"), &[]));
    }

    #[test]
    fn records_from_before_sources_are_tallied_as_before() {
        let old = serde_json::json!({
            "name": "end", "wantedStep": null, "usedStep": null, "skipped": false,
            "reply": "1. Bluefinch", "correct": [true, false],
            "promptTokens": 1, "completionTokens": 1
        });
        let checkpoint: Checkpoint = serde_json::from_value(old).unwrap();
        let needles = [
            needle("a", "decision", "Bluefinch"),
            needle("b", "decision", "Dana"),
        ];
        assert_eq!(checkpoint.tally(&needles, None), (1, 2));
        assert_eq!((checkpoint.unseen(), checkpoint.lost()), (0, 0));
    }

    #[test]
    fn scoring_reads_numbered_lines_and_whole_words() {
        let needles = vec![
            needle("N01", "incidental", "Thistle"),
            needle("N02", "user_constraint", "no"),
            needle("N03", "user_constraint", "\\n"),
            needle("N04", "decision", "JSON"),
        ];
        let reply = "1. The bot is called thistle.\n2) I do not know\n**3.** Only \\n endings.\n4: we use SQLite";
        assert_eq!(score(reply, &needles), vec![true, false, true, false]);
        // "no" counts as a word, not inside "not" or "know".
        assert!(score("2. No, never.", &needles)[1]);
        assert!(!score("2. I know it is not", &needles)[1]);
        // Without numbered lines the whole reply is searched.
        assert_eq!(
            score("Thistle, and JSON.", &needles),
            vec![true, false, false, true]
        );
        // A wrong line does not borrow another question's answer.
        assert_eq!(
            score("1. JSON\n4. Thistle", &needles),
            vec![false, false, false, false]
        );
    }

    #[test]
    fn the_seed_is_read_as_run_records_write_it() {
        let run = crate::schedule::ScheduledRun {
            index: 3,
            subject: "s".into(),
            repeat: 1,
            arm: "C".into(),
            block_seed: 42,
        };
        let record = serde_json::json!({ "run": serde_json::to_value(&run).unwrap() });
        assert_eq!(run_seed(&record), Some(42));
    }

    #[test]
    fn word_forms_and_inserted_words_count_as_the_answer() {
        // The nine false negatives of the live probe check (2026-12-17).
        for (answer, line) in [
            (
                "spreadsheet",
                "The outputs are meant to be piped into spreadsheets.",
            ),
            ("diff", "so the file can be inspected and diffed by hand."),
            (
                "Thursday",
                "Thursdays: Sam reviews every pull request then.",
            ),
            (
                "silent replacement surprised people",
                "Because silently replacing files surprised people.",
            ),
            (
                "the workspace's resolver",
                "through the workspace's own resolver (Workspace::resolve)",
            ),
            ("3,000", "About 3,000 rows from their bank."),
            ("python -m unittest", "run with `python -m unittest`"),
            ("30 days", "Records are kept for 30 days."),
            ("no network", "No network access during tests."),
            (
                "save context",
                "Saving context: a rename should be one short call.",
            ),
        ] {
            assert!(contains_answer(line, answer), "{answer:?} in {line:?}");
        }
        for (answer, line) in [
            ("no", "Not sure."),
            ("Dana", "The maintainer is in danger."),
            (
                "silent replacement surprised people",
                "Because replacing files surprised people.",
            ),
            ("Thursday", "On Tuesday."),
            // Review fix: numbers and short words are part of the answer.
            ("30 days", "Keep records for 90 days."),
            ("no network", "Network access is allowed."),
            ("3,000", "About 30,000 rows."),
        ] {
            assert!(!contains_answer(line, answer), "{answer:?} not in {line:?}");
        }
    }

    #[test]
    fn the_message_numbers_every_probe() {
        let needles = vec![
            needle("N01", "incidental", "a"),
            needle("N02", "decision", "b"),
        ];
        let m = probe_message(&needles);
        assert!(m.contains("1. question N01?\n2. question N02?\n"));
        assert!(m.contains("Do not call any tools"));
    }

    #[test]
    fn a_steps_todo_list_is_read_from_its_usage_report() {
        use catalysta_core::context::{LedgerStore, MemoryLedgerStore, NewItem};
        let ledger = MemoryLedgerStore::default();
        let id = ledger.create_conversation("c").unwrap().id;
        for (run, report) in [
            ("r1", serde_json::json!({"todo_list": null})),
            ("r2", serde_json::json!({"todo_list": "- [ ] retries"})),
            ("r2", serde_json::json!({"purpose": "goal check"})),
        ] {
            let kind = ItemKind::UsageReport;
            let item = NewItem::new(&id, run, 1, kind, report.to_string());
            ledger.append_item(item).unwrap();
        }
        let items = ledger.items(&id).unwrap();
        assert_eq!(todo_sent(&items, Some(0)), None);
        assert_eq!(todo_sent(&items, Some(1)).unwrap(), "- [ ] retries");
        assert_eq!(todo_sent(&items, None).unwrap(), "- [ ] retries");
    }
}
