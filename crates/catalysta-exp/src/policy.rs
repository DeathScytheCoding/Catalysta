//! The experiment-only auto-approve policy (spec §6.10, D-041).
//!
//! EXP-1 runs unattended, so every tool call is approved. That is safe only
//! inside a throwaway copy, so [`AutoApprove`] can be built only from a
//! [`DisposableCopy`] this process created, and only for a workspace rooted
//! exactly at that copy whose marker file still holds the copy's token. It is
//! not a product feature and lives only in this crate, which the desktop app
//! never links.

use anyhow::{bail, Result};
use catalysta_core::agent::{Decision, ToolPolicy};
use catalysta_core::conversation::models::ToolCall;
use catalysta_core::tools::ToolSpec;
use catalysta_core::workspace::Workspace;

use crate::copy::{DisposableCopy, WorkingCopies};

/// Approves every call, for one disposable copy.
#[derive(Debug)]
pub struct AutoApprove {
    _private: (),
}

impl AutoApprove {
    /// Auto-approval for `workspace`, which must be rooted at `copy`, a copy
    /// made by `copies`.
    pub fn for_copy(
        copies: &WorkingCopies,
        copy: &DisposableCopy,
        workspace: &Workspace,
    ) -> Result<Self> {
        let path = std::fs::canonicalize(copy.path())?;
        if workspace.root() != path {
            bail!(
                "refusing auto-approve: the workspace {} is not the disposable copy {}",
                workspace.root().display(),
                path.display()
            );
        }
        if path.parent() != Some(copies.root()) {
            bail!(
                "refusing auto-approve: {} is not under the runner's copy root",
                path.display()
            );
        }
        match std::fs::read_to_string(copy.marker()) {
            Ok(token) if token == copy.token() => Ok(Self { _private: () }),
            _ => bail!(
                "refusing auto-approve: the disposable marker for {} is missing or changed",
                path.display()
            ),
        }
    }
}

impl ToolPolicy for AutoApprove {
    fn decide(&self, _spec: &ToolSpec, _call: &ToolCall) -> Decision {
        Decision::Allow
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::copy::tests::temp;

    #[test]
    fn auto_approve_needs_the_copy_it_was_made_for() {
        let copies = WorkingCopies::new(temp("policy")).unwrap();
        let copy = copies.create_empty("a").unwrap();
        let other = copies.create_empty("b").unwrap();
        let ws = Workspace::new(copy.path()).unwrap();
        assert!(AutoApprove::for_copy(&copies, &copy, &ws).is_ok());

        let wrong = Workspace::new(other.path()).unwrap();
        assert!(AutoApprove::for_copy(&copies, &copy, &wrong).is_err());

        let elsewhere = Workspace::new(std::env::temp_dir()).unwrap();
        assert!(AutoApprove::for_copy(&copies, &copy, &elsewhere).is_err());

        std::fs::write(copy.marker(), "tampered").unwrap();
        assert!(AutoApprove::for_copy(&copies, &copy, &ws).is_err());

        let other_root = WorkingCopies::new(temp("policy-other")).unwrap();
        let foreign = other_root.create_empty("c").unwrap();
        let foreign_ws = Workspace::new(foreign.path()).unwrap();
        assert!(AutoApprove::for_copy(&copies, &foreign, &foreign_ws).is_err());
    }
}
