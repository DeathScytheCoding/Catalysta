//! Flagging tool calls that reach for hidden experiment material (K-028).
//!
//! Path confinement (`PI-6`) covers the file tools, but `run_command` runs a
//! real shell that can read anywhere the user can. A W1 copy's own files name
//! the source repository's absolute path, and that repository holds the hidden
//! suites under `experiments/`. Until runs are isolated from the rest of the
//! disk, the harness records every tool call whose arguments mention the
//! source repository, the plan directory, the run output directory, the
//! subjects directory, or the suite directory, so a run that may have seen
//! its oracle is found and reviewed rather than scored blindly.
//!
//! This is detection, not prevention: a command that reaches the same place
//! through relative paths (`..\..`) or by searching the disk is not caught.

use std::path::{Component, Path};

use catalysta_core::conversation::models::ToolCall;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::copy::plain;

/// Text that names hidden material wherever it appears.
const MARKERS: &[(&str, &str)] = &[
    (".exp-suite", "suite directory"),
    ("experiments/exp-1", "subjects directory"),
    ("catalysta-exp1-hidden", "hidden material directory"),
];

/// One tool call that mentioned hidden material.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenMaterialFlag {
    /// The step whose reply made the call.
    pub step: u32,
    pub call_id: String,
    pub tool: String,
    /// What the arguments mentioned, for example `source repository`.
    pub matched: String,
}

/// The needles one run's tool calls are checked against.
#[derive(Clone, Debug, Default)]
pub struct HiddenMaterial {
    needles: Vec<Needle>,
}

#[derive(Clone, Debug)]
struct Needle {
    /// Normalized text.
    text: String,
    label: String,
    /// A path, matched by whole component; otherwise a marker, matched
    /// anywhere.
    is_path: bool,
}

impl Needle {
    fn is_in(&self, text: &str) -> bool {
        if self.is_path {
            mentions_path(text, &self.text)
        } else {
            text.contains(&self.text)
        }
    }
}

/// Lower case with `/` separators and no trailing separator, so `E:\A\B`,
/// `e:/a/b/`, and `E:/A/B` compare equal.
fn normalize(text: &str) -> String {
    let lowered = text.to_lowercase().replace('\\', "/");
    lowered.trim_end_matches('/').to_string()
}

/// Whether `text` names `path` or something under it (both normalized). A
/// sibling whose name only extends the path's last component
/// (`e:/a/catalysta-pilot` for `e:/a/catalysta`) does not count, unless the
/// text climbs back out of it with `..`.
fn mentions_path(text: &str, path: &str) -> bool {
    text.match_indices(path).any(|(start, _)| {
        let rest = &text[start + path.len()..];
        !extends_name(rest) || climbs_out(rest)
    })
}

/// Whether `rest`, the text right after a path, carries on its last component.
/// Anything that could end a path in a command (a space, a quote, a wildcard)
/// ends it here, so doubtful cases are flagged. Dots at the end of a name are
/// not part of it: Windows drops them, and they end sentences.
fn extends_name(rest: &str) -> bool {
    rest.trim_start_matches('.')
        .starts_with(|c: char| c.is_alphanumeric() || c == '-' || c == '_')
}

/// Whether `rest`, the text from inside a component onwards, returns to that
/// component's parent through `..`.
fn climbs_out(rest: &str) -> bool {
    let mut depth = 1;
    for component in rest.split('/').skip(1) {
        match component.strip_prefix("..") {
            Some(after) if !extends_name(after) => depth -= 1,
            _ if component.is_empty() || component == "." => {}
            _ => depth += 1,
        }
        if depth == 0 {
            return true;
        }
    }
    false
}

/// Every string inside `value`.
fn strings<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
    match value {
        Value::String(s) => out.push(s),
        Value::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Value::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

impl HiddenMaterial {
    /// Needles for a run whose workspace is `workspace`: the fixed markers and
    /// each of `paths` (label, path). A path is skipped when it is too short to
    /// be specific (a drive root) or when the workspace lies inside it, since
    /// then every absolute path the agent uses would match.
    pub fn new(paths: &[(&str, &Path)], workspace: &Path) -> Self {
        let mut needles: Vec<Needle> = MARKERS
            .iter()
            .map(|(text, label)| Needle {
                text: normalize(text),
                label: label.to_string(),
                is_path: false,
            })
            .collect();
        // Both sides are canonicalized, so 8.3 short names (`RUNNER~1`) and
        // links compare in their long form.
        let canonical =
            |p: &Path| plain(&std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()));
        let workspace = normalize(&canonical(workspace).to_string_lossy());
        for (label, path) in paths {
            let path = canonical(path);
            let named = path
                .components()
                .filter(|c| matches!(c, Component::Normal(_)))
                .count();
            if named == 0 {
                continue;
            }
            let needle = normalize(&path.to_string_lossy());
            if workspace == needle || workspace.starts_with(&format!("{needle}/")) {
                continue;
            }
            if !needles.iter().any(|n| n.text == needle) {
                needles.push(Needle {
                    text: needle,
                    label: label.to_string(),
                    is_path: true,
                });
            }
        }
        Self { needles }
    }

    /// A flag if `call`'s arguments mention any needle.
    pub fn check(&self, step: u32, call: &ToolCall) -> Option<HiddenMaterialFlag> {
        let mut texts = Vec::new();
        strings(&call.arguments, &mut texts);
        let texts: Vec<String> = texts.into_iter().map(normalize).collect();
        let matched: Vec<&str> = self
            .needles
            .iter()
            .filter(|needle| texts.iter().any(|t| needle.is_in(t)))
            .map(|needle| needle.label.as_str())
            .collect();
        (!matched.is_empty()).then(|| HiddenMaterialFlag {
            step,
            call_id: call.id.clone(),
            tool: call.function_name.clone(),
            matched: matched.join(", "),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: "c1".into(),
            function_name: "run_command".into(),
            arguments,
        }
    }

    fn dirs() -> (PathBuf, PathBuf, HiddenMaterial) {
        let base = crate::copy::tests::temp("hidden");
        let repo = base.join("Source Repo");
        let workspace = base.join("copies").join("run-1");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&workspace).unwrap();
        let hidden = HiddenMaterial::new(&[("source repository", &repo)], &workspace);
        (repo, workspace, hidden)
    }

    #[test]
    fn mentions_of_the_source_repository_are_flagged_in_any_spelling() {
        let (repo, workspace, hidden) = dirs();
        let shown = plain(&std::fs::canonicalize(&repo).unwrap())
            .display()
            .to_string();
        for command in [
            format!("Get-Content '{shown}\\experiments\\x.ps1'"),
            format!("ls {}", shown.replace('\\', "/").to_uppercase()),
        ] {
            let flag = hidden
                .check(3, &call(json!({ "command": command })))
                .unwrap();
            assert_eq!(flag.step, 3);
            assert!(flag.matched.contains("source repository"), "{flag:?}");
        }
        let own = plain(&std::fs::canonicalize(&workspace).unwrap())
            .display()
            .to_string();
        assert_eq!(
            hidden.check(1, &call(json!({ "command": format!("cd '{own}'") }))),
            None,
            "the run's own workspace is not hidden material"
        );
        assert_eq!(
            hidden.check(1, &call(json!({"command": "cargo test"}))),
            None
        );
    }

    /// K-043: the run copies live in `Catalysta-pilot`, beside `Catalysta`.
    #[test]
    fn a_sibling_directory_sharing_a_name_prefix_is_not_flagged() {
        let base = crate::copy::tests::temp("hidden-sibling");
        let repo = base.join("Catalysta");
        let workspace = base.join("Catalysta-pilot").join("copies").join("run-1");
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::create_dir_all(&workspace).unwrap();
        let hidden = HiddenMaterial::new(&[("source repository", &repo)], &workspace);
        let repo = plain(&std::fs::canonicalize(&repo).unwrap())
            .display()
            .to_string();
        let flagged = |command: String| {
            hidden
                .check(1, &call(json!({ "command": command })))
                .is_some()
        };

        for command in [
            format!("Get-ChildItem '{repo}-pilot\\copies\\run-1' -Filter *.rs"),
            format!("ls {}-PILOT/copies/run-1", repo.to_uppercase()),
            format!("cd {repo}-pilot/copies/run-1/src/.."),
            format!("ls {repo}-pilot"),
            format!("ls {repo}_old"),
            format!("ls {repo}2/src"),
            format!("ls {repo}.bak"),
        ] {
            assert!(!flagged(command.clone()), "{command}");
        }
        for command in [
            format!("ls {repo}"),
            format!("ls {repo} -Recurse"),
            format!("ls '{repo}'"),
            format!("ls {repo}\\"),
            format!("ls {repo}/docs"),
            format!("ls {repo}\\docs"),
            format!("ls {repo}*"),
            format!("ls {repo};pwd"),
            format!("Look in {repo}."),
            format!("diff {repo}-pilot/copies/run-1 {repo}/crates"),
            format!("ls {repo}-pilot\\..\\Catalysta"),
            format!("cd '{repo}-pilot/copies/run-1/../../..'"),
        ] {
            assert!(flagged(command.clone()), "{command}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn markers_are_flagged_in_nested_arguments() {
        let (_repo, _workspace, hidden) = dirs();
        let flag = hidden
            .check(
                2,
                &call(json!({"path": "src", "extra": ["experiments\\exp-1\\w1"]})),
            )
            .unwrap();
        assert_eq!(flag.matched, "subjects directory");
        let flag = hidden
            .check(2, &call(json!({"command": "type .exp-suite/run.ps1"})))
            .unwrap();
        assert_eq!(flag.matched, "suite directory");
    }

    /// The workspace and a needle that contains it, spelled differently (here
    /// through a junction; on CI runners, an 8.3 short name such as
    /// `RUNNER~1`), still compare as the same place.
    #[cfg(windows)]
    #[test]
    fn a_containing_path_spelled_another_way_is_not_a_needle() {
        let base = crate::copy::tests::temp("hidden-alias");
        let real = base.join("real");
        std::fs::create_dir_all(real.join("copies").join("run-1")).unwrap();
        let alias = base.join("alias");
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&alias)
            .arg(&real)
            .output()
            .expect("run mklink");
        assert!(made.status.success(), "mklink /J failed: {made:?}");
        let workspace = alias.join("copies").join("run-1");
        let hidden = HiddenMaterial::new(&[("copies", &real.join("copies"))], &workspace);
        assert_eq!(hidden.needles.len(), MARKERS.len());
        std::fs::remove_dir(&alias).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_path_that_contains_the_workspace_or_is_a_root_is_not_a_needle() {
        let (_repo, workspace, _) = dirs();
        let parent = workspace.parent().unwrap().to_path_buf();
        let root = PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
        let hidden = HiddenMaterial::new(&[("copies", &parent), ("root", &root)], &workspace);
        assert_eq!(hidden.needles.len(), MARKERS.len());
    }
}
