//! The EXP-1 experiment runner (`TI-10`, spec §6.10, PB-043).
//!
//! * [`plan`]: the run plan (subjects, arms, endpoint, limits).
//! * [`schedule`]: paired blocks in a seeded, randomized, interleaved order.
//! * [`copy`]: disposable working copies without history or hidden files.
//! * [`hidden`]: flags tool calls that mention hidden experiment material.
//! * [`policy`]: experiment-only auto-approve, bound to one disposable copy.
//! * [`run`]: one run through the core's agent loop, recorded as JSON.
//! * [`score`]: the hidden acceptance suite on the final copy.
//! * [`metrics`]: M1–M13 per run, and the summary with Wilson intervals.
//! * [`thresholds`]: whether a plan can reach its thresholds, from a pilot.
//! * [`measure`]: a repository's size by the app's token estimator.
//! * [`mock`]: the mock endpoint for dry runs.
//! * [`night`]: whole blocks per night, resuming in the same output folder.
//! * [`progress`]: runs done, the current step, and an estimate of time left.
//!
//! This crate is experiment-only. The desktop app never links it, so its
//! auto-approve can never reach a user (D-041).

pub mod analyze;
pub mod copy;
pub mod goal_check;
pub mod hidden;
pub mod measure;
pub mod metrics;
pub mod mock;
pub mod night;
pub mod plan;
pub mod policy;
pub mod probe;
pub mod progress;
pub mod replay;
pub mod run;
pub mod schedule;
pub mod score;
pub mod thresholds;
