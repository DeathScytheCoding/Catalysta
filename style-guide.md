GitHub Repository & Development Style Guide

Document type: Development Standards
Version: 1.0.0
Status: Final
Scope: All personal and collaborative repositories

⸻

1. Core Philosophy

All repositories must follow a consistent development workflow that prioritizes:

* Clean, understandable Git history.
* Small, logically organized commits.
* Predictable versioning and releases.
* Clear documentation of changes.
* Protected primary branches.
* Reproducible development practices.
* Controlled use of AI coding agents.
* Consistent sprint-based development.

These standards apply regardless of programming language, framework, project size, or development environment.

2. Repository Structure & Branching

2.1 Primary Branch

The main branch is the primary, stable branch.

Rules:

* Never develop directly on main.
* Never commit directly to main.
* All changes must enter through a pull request.
* main should always represent a buildable, reasonably stable state.
* Releases must be created from verified commits on main.

2.2 Branch Naming

Use short-lived branches named according to their purpose.

Prefix	Purpose	Example
feature/	New functionality	feature/video-player
fix/	Bug fixes	fix/database-connection
refactor/	Internal restructuring	refactor/service-layer
docs/	Documentation changes	docs/installation-guide
test/	Testing improvements	test/file-scanner
chore/	Maintenance and tooling	chore/update-dependencies
hotfix/	Urgent production fixes	hotfix/crash-on-startup

Naming rules:

* Use lowercase.
* Separate words with hyphens.
* Keep names short and descriptive.
* Do not include version numbers in branch names.
* Avoid generic names such as updates, development, or misc.

2.3 Branch Lifecycle

1. Create a branch from the latest main.
2. Implement the assigned sprint or task.
3. Commit changes using the conventions in this guide.
4. Open a pull request against main.
5. Address review feedback and required checks.
6. Obtain approval and merge using the appropriate strategy.
7. Delete the source branch after merging.

Branches should remain short-lived. Long-running development efforts should be divided into smaller, independently reviewable changes.

3. Versioning

3.1 Version Format

All projects must use Semantic Versioning (SemVer).

Format:

MAJOR.MINOR.PATCH

Example: v1.4.12

Component	Meaning
MAJOR	Breaking changes that are incompatible with the previous public interface
MINOR	New functionality that remains backward-compatible
PATCH	Backward-compatible bug fixes and corrections

Version numbers must follow the actual changes introduced, not the number of commits, sprints, or development sessions.

3.2 Development Versioning

Projects should use 0.x.x while in initial development.

During this period:

* 0.0.x represents early development.
* 0.1.0 represents the first meaningful feature release.
* Subsequent MINOR increments introduce additional backward-compatible functionality.
* PATCH increments address bugs and corrections.

Examples:

Change	Version
Initial project release	0.0.1
Bug fix	0.0.2
Additional bug fix	0.0.3
First feature addition	0.1.0
Bug fix	0.1.1
Another feature addition	0.2.0
Further feature addition	0.3.0
Stable production release	1.0.0

Before 1.0.0, breaking changes are permitted under SemVer, but should still be documented.

3.3 Version Increment Rules

* Increment PATCH for backward-compatible bug fixes.
* Increment MINOR for backward-compatible functionality.
* Increment MAJOR for breaking changes after 1.0.0.
* Do not increment versions for every commit.
* Do not automatically increment versions after every sprint.
* Do not release incomplete or unverified functionality.

When multiple types of changes are included in a release, use the highest applicable version increment.

3.4 Pre-release Versions

Use SemVer pre-release identifiers when distributing or testing versions that are not yet stable.

Examples:

* 0.2.0-alpha.1
* 0.2.0-alpha.2
* 0.2.0-beta.1
* 1.0.0-rc.1

Pre-release versions must not be treated as stable releases.

3.5 Tags and Releases

Versions must be represented using Git tags, not branches.

Tag format:

vMAJOR.MINOR.PATCH

Examples:

* v0.0.1
* v0.1.0
* v0.2.0
* v1.0.0

Release rules:

* Create tags from verified commits on main.
* Prefer annotated tags.
* Never reuse an existing version tag.
* Provide release notes describing the changes.
* Attach compiled binaries or other distributable artifacts when appropriate.

GitHub Releases are recommended for meaningful milestones and distributed builds.

4. Commit Message Conventions

4.1 General Format

All commit messages must follow this format:

type(scope): short description

Examples:

* feat(player): add playback controls
* fix(database): prevent duplicate shot entries
* refactor(scanner): simplify file discovery
* docs(readme): update installation instructions
* test(database): add migration tests
* chore(deps): update Avalonia packages

4.2 Commit Types

Type	Purpose
feat	New functionality
fix	Bug fixes
refactor	Code restructuring without intended behavior changes
perf	Performance improvements
docs	Documentation changes
test	Test additions or modifications
build	Build system and dependency changes
ci	CI/CD configuration
chore	General maintenance
style	Formatting and non-functional style changes

4.3 Mandatory Commit Body

Every commit must include a descriptive body containing past-tense bullet points.

This requirement applies even to small commits.

Format:

type(scope): short description

* Described the first change.
* Described the second change.
* Described any additional relevant changes.

Example:

feat(transfer): add AAF export support

* Added AAF export generation for shot bins.
* Organized exported media into individual shot folders.
* Updated the transfer interface with an export format selector.
* Preserved the existing folder-copy workflow.

4.4 Commit Quality

* Use concise, descriptive titles.
* Use past-tense bullet points in every commit body.
* Describe actual changes rather than intentions.
* Avoid vague messages such as updates, fixed stuff, or working changes.
* Avoid combining unrelated changes into one commit.
* Do not claim tests passed unless they were actually executed successfully.
* Keep messages understandable without access to the original development conversation.

Commit messages should be generated from the complete staged diff. Untracked files must not be described as committed changes.

5. Pull Request Conventions

5.1 Sprint-Based Pull Requests

The default development workflow is one sprint per pull request.

A sprint PR may contain multiple features, fixes, refactors, tests, and documentation changes, provided they contribute to the sprint’s defined objectives.

The hierarchy is:

Sprint → Pull Request → Commits → Merge → Release

Rules:

* One sprint should normally correspond to one PR.
* Multiple logical commits are encouraged within a sprint PR.
* Do not create multiple PRs for the same sprint unless necessary.
* If a sprint becomes too large, divide it into multiple PRs while keeping them associated with the same sprint.
* Incomplete work must be explicitly identified.
* A completed sprint does not automatically require a release.

5.2 PR Titles

Use the same format as commit messages:

type(scope): short description

Examples:

* feat(player): implement video playback
* fix(database): resolve duplicate shot records
* refactor(scanner): improve file discovery

The PR title should summarize the overall sprint rather than an individual commit.

5.3 PR Description Template

Every PR should include the following sections:

Summary

Brief explanation of what the sprint accomplishes and its objectives.

Changes

* List the important modifications.
* Describe new functionality.
* Mention architectural or behavioral changes.

Testing

* List tests performed.
* Include build results.
* Identify tests that were not performed.

Additional Notes

* Known limitations.
* Breaking changes.
* Migration requirements.
* Screenshots or demonstrations when appropriate.

Related Issues

Reference related GitHub issues using:

* Closes #123
* Fixes #123
* Related to #123

5.4 PR Description Quality

* Summarize the entire sprint.
* Write in clear, direct language.
* Explain the result rather than narrating the development process.
* Do not claim functionality that has not been implemented.
* Include screenshots when visual changes benefit from them.
* Explicitly identify incomplete work.

6. Merging Conventions

6.1 Default Strategy: Squash and Merge

Squash-and-merge is the default strategy for ordinary feature, bug-fix, and sprint PRs.

Benefits:

* Keeps main history clean.
* Prevents development commits from cluttering the primary branch.
* Creates one meaningful commit per logical PR.
* Makes history easier to review and understand.

The squash commit should use the PR title as its commit title.

The squash commit body should summarize the PR’s important changes using past-tense bullet points.

6.2 Merge Commits

Use merge commits when preserving individual commit history is important.

Appropriate situations:

* Larger coordinated development efforts.
* Branches where individual commits have meaningful historical value.
* Work where retaining the original commit structure is beneficial.

6.3 Rebasing

Rebasing should be used to:

* Update a feature branch with changes from main.
* Maintain a linear development history.
* Clean up local commits before opening a PR when appropriate.

Avoid rebasing shared branches when doing so would disrupt other contributors.

6.4 Merge Requirements

Before merging:

* Review the PR description.
* Verify the implementation matches its stated objectives.
* Ensure all required automated checks pass.
* Resolve merge conflicts.
* Confirm no unrelated changes are included.
* Obtain explicit approval from the repository owner or authorized maintainer.

A second reviewer is not mandatory for personal repositories.

After merging:

* Delete the source branch.
* Verify changes appear on main.
* Update project tracking documentation when necessary.

7. Issue Management

Issues should represent actionable tasks, bugs, or proposals.

7.1 Issue Titles

Use descriptive titles with an appropriate prefix.

Examples:

* [Feature] Add video playback controls
* [Bug] Application crashes when loading a missing project
* [Refactor] Separate file scanning from database operations
* [Documentation] Add installation instructions

7.2 Issue Descriptions

Where appropriate, include:

* Overview
* Problem or motivation
* Expected behavior
* Proposed implementation
* Acceptance criteria
* Relevant dependencies

Bug reports should include reproduction steps, expected behavior, actual behavior, and relevant error messages.

8. Documentation & Project Tracking

Documentation should reflect the current state of the project.

General requirements:

* Update documentation when functionality or workflows change.
* Keep installation and setup instructions accurate.
* Document breaking changes.
* Maintain meaningful project milestones.
* Keep sprint documentation aligned with actual implementation.
* Keep version information consistent across relevant project files.

Do not update documentation simply to create activity. Documentation changes should serve a purpose.

9. AI Coding Agent Rules

AI coding agents must follow the same repository standards as human contributors.

9.1 Branch Isolation

* Perform development on dedicated feature or fix branches.
* Never work directly on main.
* Keep changes limited to the assigned sprint or task.
* Avoid unrelated refactoring.

9.2 Git Operation Restrictions

Agents must not automatically:

* Stage files.
* Create commits.
* Push commits.
* Merge branches.
* Delete branches.

These operations remain under explicit user control.

Agents may inspect Git history, working-tree changes, staged changes, and diffs. They may prepare commit messages and PR descriptions, but must not perform the corresponding Git operations without explicit authorization.

9.3 Commit Message Generation

When asked to prepare a commit message:

1. Inspect the complete staged diff.
2. Exclude untracked files from the description.
3. Identify the actual changes.
4. Select an appropriate commit type and scope.
5. Write a concise title.
6. Always include past-tense bullet points describing the changes.

Never infer changes from task instructions alone. Base the message on the actual diff.

9.4 Pull Request Preparation

Agents may prepare PR titles and descriptions.

PR descriptions must:

* Reflect the actual implementation.
* Identify testing performed.
* Disclose incomplete work.
* Mention relevant breaking changes.
* Summarize the sprint’s objectives and results.
* Avoid claiming successful verification without evidence.

Agents must not merge PRs without explicit authorization.

10. General Development Standards

* Prefer small, incremental changes.
* Avoid unnecessary architectural changes.
* Keep commits and PRs logically focused.
* Preserve existing functionality unless explicitly instructed otherwise.
* Do not introduce dependencies without justification.
* Prefer automated tests for critical functionality.
* Keep build and test instructions reproducible.
* Never commit secrets, credentials, API keys, or environment-specific configuration.
* Keep .gitignore appropriate for the project’s technology stack.

11. Quick Reference

Operation	Standard
Primary branch	main
Feature branch	feature/name
Bug-fix branch	fix/name
Commit title	type(scope): description
Commit body	Mandatory past-tense bullet points
PR title	type(scope): description
PR scope	One sprint by default
Default merge	Squash and merge
Alternative merge	Merge commit
Branch updates	Rebase
Versioning	Strict SemVer
Version storage	Git tags
Release source	Verified main commit
Automated checks	Required
Merge approval	Repository owner or authorized maintainer
Second reviewer	Not mandatory
Agent staging	Prohibited by default
Agent committing	Prohibited by default
Agent merging	Requires explicit authorization

⸻

Guiding principle: Git history should communicate the evolution of the project, not merely record that development happened. Every branch, commit, PR, and release should have a clear purpose and be understandable independently of the development session that created it.