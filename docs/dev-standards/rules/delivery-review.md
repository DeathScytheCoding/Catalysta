# Delivery review

## Definition of done

This definition is shared by both backends; in Jira mode read the criteria from the issue.

An item may leave **In progress** only when all of these are true:

- Every acceptance criterion in the sprint file (Markdown) or Jira issue (Jira) is met, as far as the agent can check it.
- New or changed behaviour has tests, and a bug fix has a test that fails without the fix (where the project has tests).
- The full test suite, formatter and linter pass.
- Public functions, classes and modules you added or changed have doc comments.
- `README.md` is updated if a user would notice the change.
- `docs/SPEC.md`, `docs/DECISIONS.md` and `docs/KNOWN_ISSUES.md` are updated wherever the work changed or found something.
- There is no debug output, commented-out code, or `TODO` without a backlog ID.

For release or integration review, use the complete review in scrum.md or docs/jira/WORKFLOW.md for the active backend. Apply engineering.md, git.md, and any active Docker rules.
