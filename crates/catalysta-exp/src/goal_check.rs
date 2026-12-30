//! The goal check on recorded runs (K-069): what it says about finished work
//! whose score is known.
//!
//! [`run`] makes the separate check of a goal again for each case, from the
//! run's ledger and its rebuilt folder, exactly as the agent loop makes it. It
//! runs no command, writes nothing into a folder, and reads a copy of the
//! ledger. A folder that holds the hidden suite is refused.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use catalysta_core::agent::finish;
use catalysta_core::agent::goal::{Finding, Goal, GoalStatus};
use catalysta_core::agent::{AgentDeps, ReadOnlyPolicy};
use catalysta_core::context::pipeline::TurnDeps;
use catalysta_core::context::{LedgerItem, LedgerStore, MemoryLedgerStore, SqliteLedgerStore};
use catalysta_core::provider::openai::OpenAiCompatibleProvider;
use catalysta_core::request_queue::{CancellationHandle, RequestQueue};
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::ToolRegistry;
use catalysta_core::workspace::Workspace;
use serde::{Deserialize, Serialize};

/// The folder that a scored working copy holds the hidden suite in.
const SUITE_FOLDER: &str = ".exp-suite";

/// A finished run to check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    /// The run's database.
    pub ledger: PathBuf,
    /// The run's folder as it was at the end.
    pub folder: PathBuf,
    /// The folder as the run found it.
    pub start: PathBuf,
    /// Leave out what the run's commands printed: for a folder that was
    /// repaired after the run, whose old output speaks against it.
    #[serde(default)]
    pub without_commands: bool,
}

/// One answer of the check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub id: String,
    /// Which of the case's tries this is, from 1.
    pub attempt: u32,
    /// `met`, `unmet`, `cannot_tell`, or `unverified` when no answer was
    /// usable or its material was cut to size.
    pub verdict: String,
    /// The parts of the material that were cut to size.
    #[serde(default)]
    pub cut: Vec<String>,
    pub findings: Vec<Finding>,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub seconds: f64,
}

/// Read a JSON list of cases. Paths are relative to the list's folder.
///
/// # Errors
/// When the file cannot be read, a path is missing, two cases share an id, or
/// a folder holds the hidden suite.
pub fn load(path: &Path) -> Result<Vec<Case>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut cases: Vec<Case> =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let base = path.parent().unwrap_or(Path::new("."));
    let mut ids = HashSet::new();
    for case in &mut cases {
        if !ids.insert(case.id.clone()) {
            bail!("the case {} appears twice", case.id);
        }
        case.ledger = base.join(&case.ledger);
        case.folder = base.join(&case.folder);
        case.start = base.join(&case.start);
        if !case.ledger.is_file() || !case.folder.is_dir() || !case.start.is_dir() {
            bail!("{}: the ledger or a folder does not exist", case.id);
        }
        for folder in [&case.folder, &case.start] {
            if folder.join(SUITE_FOLDER).exists() {
                bail!("{}: a folder holds the hidden suite", case.id);
            }
        }
    }
    Ok(cases)
}

/// The items of the run in the database at `path`, read from a copy: opening a
/// database can bring its tables up to date, and records stay as they are.
fn items_of(path: &Path) -> Result<Vec<LedgerItem>> {
    let folder = std::env::temp_dir().join(catalysta_core::context::new_id("goal-check"));
    std::fs::create_dir_all(&folder)?;
    let read = || -> Result<Vec<LedgerItem>> {
        let copy = folder.join("run.sqlite");
        std::fs::copy(path, &copy).with_context(|| format!("copying {}", path.display()))?;
        // Changes that are not in the main file yet lie beside it.
        let beside = |file: &Path| PathBuf::from(format!("{}-wal", file.display()));
        if beside(path).exists() {
            std::fs::copy(beside(path), beside(&copy))?;
        }
        let store = SqliteLedgerStore::open(&copy)?;
        let conversations = store.conversations()?;
        let run = conversations
            .first()
            .with_context(|| format!("{} holds no conversation", path.display()))?;
        store.items(&run.id)
    };
    let items = read();
    let _ = std::fs::remove_dir_all(&folder);
    items
}

/// Check every case `tries` times and append each answer to `out` as a line of
/// JSON. Answers that `out` already holds are not asked for again. Returns how
/// many were added.
///
/// # Errors
/// When a case cannot be read or the model server does not answer.
pub fn run(
    profile: &ProviderProfile,
    cases: &[Case],
    goal: &Goal,
    tries: u32,
    out: &Path,
) -> Result<usize> {
    let answered: HashSet<(String, u32)> = if out.exists() {
        crate::replay::read_lines::<Answer>(out)?
            .into_iter()
            .map(|a| (a.id, a.attempt))
            .collect()
    } else {
        HashSet::new()
    };
    let provider = OpenAiCompatibleProvider::with_api_key(profile.clone(), None);
    let queue = RequestQueue::default();
    let registry = ToolRegistry::new();
    let cancel = CancellationHandle::new();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out)
        .with_context(|| format!("opening {}", out.display()))?;
    let mut added = 0;
    for case in cases {
        let items = items_of(&case.ledger)?;
        let workspace = Workspace::new(&case.folder)?;
        let start = Workspace::new(&case.start)?;
        for attempt in 1..=tries {
            if answered.contains(&(case.id.clone(), attempt)) {
                continue;
            }
            // A fresh ledger each time, so no try learns from another.
            let ledger = MemoryLedgerStore::default();
            let conversation = ledger.create_conversation(&case.id)?;
            let deps = AgentDeps {
                turn: TurnDeps {
                    ledger: &ledger,
                    calibration: &ledger,
                    queue: &queue,
                    provider: &provider,
                    profile,
                },
                blobs: &ledger,
                executions: &ledger,
                registry: &registry,
                policy: &ReadOnlyPolicy,
                workspace: &workspace,
            };
            let started = Instant::now();
            let review = finish::recheck(
                &deps,
                &conversation.id,
                &items,
                goal,
                &start,
                !case.without_commands,
                &cancel,
            )
            .map_err(|e| anyhow::anyhow!("{}: {e}", case.id))?;
            if review.prompt_tokens == 0 {
                bail!("{}: the model server gave no answer", case.id);
            }
            let verdict = match review.status() {
                GoalStatus::Met | GoalStatus::CommandsPassed => "met",
                GoalStatus::Unmet => "unmet",
                GoalStatus::CannotTell => "cannot_tell",
                GoalStatus::Unverified | GoalStatus::NotChecked => "unverified",
            };
            let answer = Answer {
                id: case.id.clone(),
                attempt,
                verdict: verdict.to_string(),
                cut: review.cut,
                findings: review.findings.unwrap_or_default(),
                prompt_tokens: review.prompt_tokens,
                completion_tokens: review.completion_tokens,
                seconds: started.elapsed().as_secs_f64(),
            };
            writeln!(file, "{}", serde_json::to_string(&answer)?)?;
            file.flush()?;
            eprintln!("{} try {attempt}: {verdict}", case.id);
            added += 1;
        }
    }
    Ok(added)
}
