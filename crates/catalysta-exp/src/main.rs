//! `catalysta-exp`: run EXP-1 (spec §6.10).
//!
//! ```text
//! catalysta-exp schedule  --plan PLAN
//! catalysta-exp run       --plan PLAN --out DIR [--dry-run] [--only SUBJECT]
//!                         [--max-runs N] [--keep-copies] [--copies DIR] [--mock PATH]
//!                         [--shell powershell|cmd|sh] [--max-hours H]
//!                         [--expect-w1-mins M] [--expect-w2-mins M]
//! catalysta-exp probe     --plan PLAN --out DIR [--dry-run] [--mock PATH] [--only NAME]
//! catalysta-exp probe     --out DIR --rescore
//! catalysta-exp analyze   --out DIR
//! catalysta-exp thresholds --plan PLAN (--scores FILE | --out DIR)
//! catalysta-exp summarize --out DIR
//! catalysta-exp progress  --out DIR
//! catalysta-exp replay-prepare --plan PLAN --out FILE --ledger FILE... [--per-kind N]
//! catalysta-exp replay-send    --plan PLAN --requests FILE --out FILE
//! catalysta-exp replay-check   --requests FILE --replies FILE --out FILE
//! catalysta-exp goal-check --plan PLAN --cases FILE --out FILE [--tries N] [--window N]
//! catalysta-exp measure   --repo REPO [--commit REV] [--exclude PATH]... [--window N]
//! ```

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use catalysta_core::context::pipeline::profile_budget;
use catalysta_core::settings::ProviderProfile;
use catalysta_core::tools::command::Shell;
use catalysta_exp::goal_check;
use catalysta_exp::metrics::{read_metrics, write_outputs};
use catalysta_exp::plan::{arm, Plan};
use catalysta_exp::progress::Progress;
use catalysta_exp::replay;
use catalysta_exp::run::{profile_for, Runner, RunnerOptions};
use catalysta_exp::schedule::schedule;

const USAGE: &str = "usage:
  catalysta-exp schedule  --plan PLAN
  catalysta-exp run       --plan PLAN --out DIR [--dry-run] [--only SUBJECT] [--max-runs N]
                          [--keep-copies] [--copies DIR] [--mock PATH] [--shell powershell|cmd|sh]
                          [--max-hours H] [--expect-w1-mins M] [--expect-w2-mins M]
  catalysta-exp probe     --plan PLAN --out DIR [--dry-run] [--mock PATH] [--only NAME]
  catalysta-exp probe     --out DIR --rescore
  catalysta-exp analyze   --out DIR
  catalysta-exp thresholds --plan PLAN (--scores FILE | --out DIR)
  catalysta-exp summarize --out DIR
  catalysta-exp progress  --out DIR
  catalysta-exp replay-prepare --plan PLAN --out FILE --ledger FILE... [--per-kind N]
  catalysta-exp replay-send    --plan PLAN --requests FILE --out FILE
  catalysta-exp replay-check   --requests FILE --replies FILE --out FILE
  catalysta-exp goal-check --plan PLAN --cases FILE --out FILE [--tries N] [--window N]
  catalysta-exp measure   --repo REPO [--commit REV] [--exclude PATH]... [--window N]";

#[derive(Default)]
struct Args {
    plan: Option<PathBuf>,
    out: Option<PathBuf>,
    dry_run: bool,
    only: Option<String>,
    max_runs: Option<usize>,
    max_hours: Option<f64>,
    expect_w1_mins: Option<f64>,
    expect_w2_mins: Option<f64>,
    keep_copies: bool,
    copies: Option<PathBuf>,
    mock: Option<PathBuf>,
    shell: Option<String>,
    repo: Option<PathBuf>,
    commit: Option<String>,
    exclude: Vec<String>,
    window: Option<u32>,
    rescore: bool,
    scores: Option<PathBuf>,
    ledgers: Vec<PathBuf>,
    cases: Option<PathBuf>,
    tries: Option<u32>,
    per_kind: Option<usize>,
    requests: Option<PathBuf>,
    replies: Option<PathBuf>,
}

fn parse(mut rest: impl Iterator<Item = String>) -> Result<Args> {
    let mut args = Args::default();
    while let Some(flag) = rest.next() {
        let mut value = || rest.next().with_context(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--plan" => args.plan = Some(value()?.into()),
            "--out" => args.out = Some(value()?.into()),
            "--dry-run" => args.dry_run = true,
            "--only" => args.only = Some(value()?),
            "--max-runs" => args.max_runs = Some(value()?.parse()?),
            "--max-hours" => args.max_hours = Some(value()?.parse()?),
            "--expect-w1-mins" => args.expect_w1_mins = Some(value()?.parse()?),
            "--expect-w2-mins" => args.expect_w2_mins = Some(value()?.parse()?),
            "--keep-copies" => args.keep_copies = true,
            "--copies" => args.copies = Some(value()?.into()),
            "--mock" => args.mock = Some(value()?.into()),
            "--shell" => args.shell = Some(value()?),
            "--repo" => args.repo = Some(value()?.into()),
            "--commit" => args.commit = Some(value()?),
            "--exclude" => args.exclude.push(value()?),
            "--window" => args.window = Some(value()?.parse()?),
            "--rescore" => args.rescore = true,
            "--scores" => args.scores = Some(value()?.into()),
            "--ledger" => args.ledgers.push(value()?.into()),
            "--cases" => args.cases = Some(value()?.into()),
            "--tries" => args.tries = Some(value()?.parse()?),
            "--per-kind" => args.per_kind = Some(value()?.parse()?),
            "--requests" => args.requests = Some(value()?.into()),
            "--replies" => args.replies = Some(value()?.into()),
            other => bail!("unknown flag {other}\n{USAGE}"),
        }
    }
    Ok(args)
}

/// Compactions, and folds, that a replay takes from each run by default.
const REPLAYS_PER_KIND: usize = 2;

/// The arm whose 32k profile a replay uses.
const REPLAY_ARM: &str = "C";

fn replay_profile(plan: &Plan) -> Result<ProviderProfile> {
    let arm = arm(REPLAY_ARM)?;
    Ok(profile_for(&plan.endpoint, &arm, &plan.endpoint.base_url))
}

fn shell(name: Option<&str>) -> Result<Shell> {
    Ok(match name {
        None | Some("powershell") => catalysta_exp::run::experiment_shell(),
        Some("cmd") => Shell::cmd(),
        Some("sh") => Shell::sh(),
        Some(other) => bail!("unknown shell {other}"),
    })
}

/// Write the core's log (requests, retries, empty streams) to `path` at info
/// level, or as `RUST_LOG` says.
fn log_to(path: &std::path::Path) -> Result<()> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(std::sync::Mutex::new(file))
        .try_init()
        .map_err(|e| anyhow::anyhow!("logging: {e}"))?;
    Ok(())
}

fn main() -> Result<()> {
    let mut argv = std::env::args().skip(1);
    let Some(command) = argv.next() else {
        println!("{USAGE}");
        return Ok(());
    };
    let args = parse(argv)?;
    match command.as_str() {
        "schedule" => {
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            for run in schedule(&plan) {
                println!("{}", serde_json::to_string(&run)?);
            }
        }
        "analyze" => {
            // AC-EX-1..7 as run counts and the decision rule (§6.10), from
            // runs/ and probes/; writes analysis.json and analysis.md.
            let out = args.out.context("--out is required")?;
            let runs = catalysta_exp::analyze::read_runs(&out)?;
            let analysis = catalysta_exp::analyze::analyze(&runs);
            std::fs::write(
                out.join("analysis.json"),
                serde_json::to_string_pretty(&analysis)?,
            )?;
            let md = catalysta_exp::analyze::markdown(&analysis);
            std::fs::write(out.join("analysis.md"), &md)?;
            println!("{md}");
        }
        "thresholds" => {
            // Before a freeze: can every AC-EX-* count be reached, and does
            // every subject leave room (B-013)? The pilot's scores come from
            // a JSON list or from an output folder's run records.
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let scores = match (args.scores, args.out) {
                (Some(file), _) => catalysta_exp::thresholds::load_scores(&file)?,
                (None, Some(out)) => catalysta_exp::analyze::read_runs(&out)?
                    .iter()
                    .map(Into::into)
                    .collect(),
                (None, None) => bail!("--scores or --out is required"),
            };
            let check = catalysta_exp::thresholds::check(&plan, &scores);
            println!("{}", catalysta_exp::thresholds::markdown(&check));
            if !check.ok() {
                bail!("the plan is not ready to freeze: see the rows marked no");
            }
        }
        "probe" if args.rescore => {
            // Recompute verdicts from stored replies; no model requests.
            let out = args.out.context("--out is required")?;
            let changed = catalysta_exp::probe::rescore_out_dir(&out)?;
            eprintln!("{changed} verdict(s) changed");
            let rows = read_metrics(&out)?;
            write_outputs(&out, &rows)?;
            println!("wrote {}", out.display());
        }
        "probe" => {
            // Retention probes (M7) for every finished run without a probe
            // record; resumable. Writes out/probes/NAME.json, then refreshes
            // metrics.csv and summary.json.
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let out = args.out.context("--out is required")?;
            log_to(&out.join("probe.log"))?;
            let done = catalysta_exp::probe::probe_out_dir(
                &plan,
                &catalysta_exp::probe::ProbeOptions {
                    out_dir: out.clone(),
                    dry_run: args.dry_run,
                    mock_binary: args.mock,
                    only: args.only,
                },
            )?;
            eprintln!("probed {} run(s)", done.len());
            let rows = read_metrics(&out)?;
            write_outputs(&out, &rows)?;
            println!("wrote {}", out.display());
        }
        "run" => {
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let out = args.out.context("--out is required")?;
            let copies = args
                .copies
                .unwrap_or_else(|| std::env::temp_dir().join("catalysta-exp-copies"));
            std::fs::create_dir_all(&out)?;
            log_to(&out.join("runner.log"))?;
            let runner = Runner::new(
                &plan,
                RunnerOptions {
                    out_dir: out.clone(),
                    copies_root: copies,
                    dry_run: args.dry_run,
                    keep_copies: args.keep_copies,
                    mock_binary: args.mock,
                    shell: shell(args.shell.as_deref())?,
                },
            )?;
            let leftovers = runner.leftover_copies()?;
            if !leftovers.is_empty() {
                eprintln!(
                    "warning: the copy root already holds {} entries (kept or abandoned copies); \
                     a run's commands can read them, so delete them or pass a fresh --copies \
                     directory before scored runs (K-028):",
                    leftovers.len()
                );
                for path in &leftovers {
                    eprintln!("  {}", path.display());
                }
            }
            std::fs::write(
                out.join("schedule.json"),
                serde_json::to_string_pretty(&schedule(&plan))?,
            )?;
            let runs: Vec<_> = schedule(&plan)
                .into_iter()
                .filter(|r| args.only.as_ref().map_or(true, |only| &r.subject == only))
                .take(args.max_runs.unwrap_or(usize::MAX))
                .collect();
            // Resume (D-049): runs with a record are done; an unfinished run's
            // database is moved aside so the run can start again.
            let runs_dir = out.join("runs");
            let total = runs.len();
            let runs: Vec<_> = runs
                .into_iter()
                .filter(|run| {
                    !runs_dir
                        .join(format!("{}.json", Runner::run_name(run)))
                        .exists()
                })
                .collect();
            if runs.len() < total {
                eprintln!(
                    "{} of {total} runs already have records; resuming",
                    total - runs.len()
                );
            }
            for run in &runs {
                let db = runs_dir.join(format!("{}.sqlite", Runner::run_name(run)));
                if db.exists() {
                    let stamp = catalysta_core::event::Event::now_ms();
                    for suffix in ["", "-wal", "-shm"] {
                        let from = PathBuf::from(format!("{}{suffix}", db.display()));
                        if from.exists() {
                            let to = PathBuf::from(format!(
                                "{}.incomplete-{stamp}{suffix}",
                                db.display()
                            ));
                            std::fs::rename(&from, &to)
                                .with_context(|| format!("moving aside {}", from.display()))?;
                        }
                    }
                    eprintln!("moved aside the unfinished run's database {}", db.display());
                }
            }
            let night_budget = args
                .max_hours
                .map(|h| std::time::Duration::from_secs_f64(h * 3600.0));
            let mut expectation = catalysta_exp::night::Expectation::new(
                std::time::Duration::from_secs_f64(args.expect_w1_mins.unwrap_or(25.0) * 60.0),
                std::time::Duration::from_secs_f64(args.expect_w2_mins.unwrap_or(55.0) * 60.0),
            );
            let night_started = std::time::Instant::now();
            let block_starts: std::collections::HashMap<usize, usize> =
                catalysta_exp::night::blocks(&runs)
                    .into_iter()
                    .map(|range| (range.start, range.len()))
                    .collect();
            let planned = runs
                .iter()
                .map(|run| runner.planned(run))
                .collect::<Result<Vec<_>>>()?;
            let mut progress = Progress::new(planned);
            let _ = progress.write(&out);
            for (position, run) in runs.iter().enumerate() {
                let workload = runner.planned(run)?.workload;
                if let (Some(budget), Some(len)) = (night_budget, block_starts.get(&position)) {
                    if !catalysta_exp::night::block_fits(
                        night_started.elapsed(),
                        budget,
                        workload,
                        *len,
                        &expectation,
                    ) {
                        eprintln!(
                            "the night's budget is reached; {} runs are left for the next night \
                             (run the same command with the same --out)",
                            runs.len() - position
                        );
                        break;
                    }
                }
                let run_started = std::time::Instant::now();
                eprintln!(
                    "run {}: {} r{} arm {}",
                    run.index, run.subject, run.repeat, run.arm
                );
                progress.start_run(position);
                let _ = progress.write(&out);
                let result = runner.execute_with_progress(run, &mut |step| {
                    progress.step(step);
                    eprintln!("  {}", progress.line());
                    let _ = progress.write(&out);
                });
                progress.finish_run(result.as_ref().map_or(0, |r| r.report.steps));
                expectation.record(workload, run_started.elapsed());
                let _ = progress.write(&out);
                match result {
                    Ok(record) => {
                        eprintln!(
                            "  -> {:?}, {} steps, score {:?}",
                            record.report.stop,
                            record.report.steps,
                            record.metrics.as_ref().and_then(|m| m.m1_score)
                        );
                        for flag in &record.hidden_material_flags {
                            eprintln!(
                                "  !! step {} {} mentioned the {}: review this run (K-028)",
                                flag.step, flag.tool, flag.matched
                            );
                        }
                    }
                    // A failed run is reported and the next one starts.
                    Err(e) => eprintln!("  -> runner error: {e:#}"),
                }
                eprintln!("  {}", progress.line());
            }
            write_outputs(&out, &read_metrics(&out)?)?;
            eprintln!("wrote {}", out.display());
        }
        "progress" => {
            let out = args.out.context("--out is required")?;
            let path = out.join("progress.json");
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("reading {} (has the run started?)", path.display()))?;
            let snapshot: catalysta_exp::progress::Snapshot = serde_json::from_str(&text)?;
            let age = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs())
                .saturating_sub(snapshot.updated_at);
            println!(
                "{} (updated {} ago)",
                catalysta_exp::progress::format_line(&snapshot),
                catalysta_exp::progress::duration_text(age)
            );
        }
        "summarize" => {
            let out = args.out.context("--out is required")?;
            write_outputs(&out, &read_metrics(&out)?)?;
        }
        "replay-prepare" => {
            // The summarizer requests of finished runs, with this build's
            // wording (B-029). Reads ledgers; sends nothing.
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let budget = profile_budget(&replay_profile(&plan)?)?.input_budget;
            let per_kind = args.per_kind.unwrap_or(REPLAYS_PER_KIND);
            let requests = replay::prepare(&args.ledgers, per_kind, budget)?;
            replay::write_lines(&args.out.context("--out is required")?, &requests)?;
            eprintln!("prepared {} request(s)", requests.len());
        }
        "replay-send" => {
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let requests = replay::read_lines(&args.requests.context("--requests is required")?)?;
            let out = args.out.context("--out is required")?;
            let sent = replay::send(&replay_profile(&plan)?, &requests, &out)?;
            eprintln!("sent {sent} request(s)");
        }
        "replay-check" => {
            let requests = replay::read_lines(&args.requests.context("--requests is required")?)?;
            let replies = replay::read_lines(&args.replies.context("--replies is required")?)?;
            let verdicts = replay::check(&requests, &replies)?;
            replay::write_lines(&args.out.context("--out is required")?, &verdicts)?;
            let valid = verdicts.iter().filter(|v| v.valid).count();
            println!("{valid} of {} valid on the first reply", verdicts.len());
        }
        "goal-check" => {
            // What the goal check says about finished runs (K-069). Reads
            // ledgers and folders; asks the model server.
            let plan = Plan::load(&args.plan.context("--plan is required")?)?;
            let goal = plan.goal.clone().context("the plan has no goal")?;
            let mut arm = plan.arm("A")?;
            arm.window = args.window.unwrap_or(arm.window);
            let profile = profile_for(&plan.endpoint, &arm, &plan.endpoint.base_url);
            let cases = goal_check::load(&args.cases.context("--cases is required")?)?;
            let out = args.out.context("--out is required")?;
            let added = goal_check::run(&profile, &cases, &goal, args.tries.unwrap_or(3), &out)?;
            eprintln!("wrote {added} answer(s)");
        }
        "measure" => {
            let repo = args.repo.context("--repo is required")?;
            let m = catalysta_exp::measure::measure(
                &repo,
                args.commit.as_deref().unwrap_or("HEAD"),
                &args.exclude,
                args.window.unwrap_or(32_768),
            )?;
            println!("{}", serde_json::to_string_pretty(&m)?);
        }
        "-h" | "--help" | "help" => println!("{USAGE}"),
        other => bail!("unknown command {other}\n{USAGE}"),
    }
    Ok(())
}
