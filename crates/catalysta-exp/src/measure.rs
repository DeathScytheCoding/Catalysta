//! Measure a repository with the app's token estimator (S5-14, spec §6.10 W1:
//! "total size ≥ 3× W by the app's token estimator").
//!
//! The measurement is taken on the same snapshot a W1 run would get: the
//! pinned commit without the excluded paths.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use catalysta_core::context::estimate::text_tokens;
use serde::Serialize;

use crate::copy::WorkingCopies;

/// Files larger than this are counted as skipped, as `read_file` refuses them.
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// A repository measurement.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Measurement {
    pub commit: String,
    pub text_files: u64,
    pub skipped_files: u64,
    pub tokens: u64,
    /// Tokens per top-level directory (files at the root are under `.`).
    pub by_top_level: BTreeMap<String, u64>,
    /// The small window W the rule is checked against.
    pub window: u32,
    /// `tokens / window`.
    pub multiple_of_window: f64,
    /// Whether `tokens ≥ 3 × window`.
    pub meets_w1_size_rule: bool,
}

/// Measure `commit` of `repo` without `exclude`, against window `window`.
pub fn measure(repo: &Path, commit: &str, exclude: &[String], window: u32) -> Result<Measurement> {
    use rand::RngCore;
    let root = std::env::temp_dir().join(format!(
        "catalysta-exp-measure-{:x}",
        rand::thread_rng().next_u64()
    ));
    let copies = WorkingCopies::new(&root)?;
    let copy = copies.create_snapshot("snapshot", repo, commit, exclude)?;
    let sha = crate::copy::resolve_commit(repo, commit)?;
    let mut m = Measurement {
        commit: sha,
        text_files: 0,
        skipped_files: 0,
        tokens: 0,
        by_top_level: BTreeMap::new(),
        window,
        multiple_of_window: 0.0,
        meets_w1_size_rule: false,
    };
    let mut stack = vec![copy.path().to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                if entry.file_name() != ".git" {
                    stack.push(path);
                }
                continue;
            }
            let rel = path.strip_prefix(copy.path()).unwrap_or(&path);
            let top = match rel.components().count() {
                1 => ".".to_string(),
                _ => rel
                    .components()
                    .next()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .unwrap_or_default(),
            };
            let bytes = if entry.metadata()?.len() > MAX_FILE_BYTES {
                None
            } else {
                std::fs::read(&path).ok()
            };
            match bytes {
                Some(bytes) if !bytes.iter().take(8192).any(|&b| b == 0) => {
                    let tokens = u64::from(text_tokens(&String::from_utf8_lossy(&bytes)));
                    m.text_files += 1;
                    m.tokens += tokens;
                    *m.by_top_level.entry(top).or_default() += tokens;
                }
                _ => m.skipped_files += 1,
            }
        }
    }
    copy.remove()?;
    let _ = std::fs::remove_dir_all(&root);
    m.multiple_of_window = m.tokens as f64 / f64::from(window.max(1));
    m.meets_w1_size_rule = m.tokens >= 3 * u64::from(window);
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copy::tests::source_repo;

    #[test]
    fn measures_the_snapshot_without_excluded_paths() {
        let repo = source_repo();
        let all = measure(&repo, "HEAD", &[], 10).unwrap();
        let fewer = measure(&repo, "HEAD", &["docs".to_string()], 10).unwrap();
        assert!(
            !all.by_top_level.contains_key("experiments"),
            "always excluded"
        );
        assert!(all.by_top_level.contains_key("docs"));
        assert!(!fewer.by_top_level.contains_key("docs"));
        assert!(fewer.tokens < all.tokens);
        assert_eq!(all.text_files, 2);
        assert_eq!(all.meets_w1_size_rule, all.tokens >= 30);
        let _ = std::fs::remove_dir_all(&repo);
    }
}
