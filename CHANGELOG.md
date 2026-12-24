# Changelog

All notable changes to Catalysta, newest first, written for people who use it.
This project uses [semantic versioning](https://semver.org). Version tags have no `v` (`0.7.0`).

This file was written on 2026-12-24 from the sprint reviews, tags and commits. No release so far was packaged for download.

## [0.8.0] - 2026-12-24

Sprint 9. The context fixes that the first validation experiment called for, and the preparation of its repeat.

### Added

- The `write_file` tool can append, so a large file can be written in blocks (pull request 12)
- For experiments: a check that a plan can reach its thresholds, retention facts planted in files, apps that start from a folder of notes, and counts of appended, cut-off and trimmed output

### Changed

- Compacting a long chat leaves more room, so it happens less often: it aims for 70% of the available context instead of anything that fits
- Summaries are asked for a little under their limit, and one that is slightly too long is trimmed instead of requested again

### Fixed

- Compacting no longer loses what was being worked on: every summary now names the files changed last, the last command and the latest note
- Compacting keeps repairs and decisions that a thinking model mentioned only in its reasoning
- Compacting no longer falls back to a basic summary because a large file was written, or because the summary left out one changed file
- The experiment runner no longer flags a folder whose name merely starts like the repository's (pull request 14)

## [0.7.0] - 2026-12-23

Sprint 7, pull request 11.

### Added

- Tool calls are shown in resumed chats, collapsed until you open them
- Links in replies open in your browser after you confirm the address
- Hidden or misleading Unicode characters in replies are flagged
- Context folding, which replaces finished investigations with short, checked summaries; it is off in the app until the validation experiment has been repeated
- Results of the first validation experiment (EXP-1): one round of fixes and a repeat are needed before project memory is built

### Changed

- Compacting a long chat now merges earlier summaries into the new one, so only one summary is kept

### Fixed

- Summaries with entries of more than one line no longer lose text when a chat is compacted again

## [0.6.0] - 2026-12-16

Sprint 6, pull request 8.

### Added

- Long chats keep going: old, repeated and outdated content is trimmed automatically, and a chat close to the limit is summarized and marked in the message list
- A new design with light and dark themes, a navigation rail and a context meter
- A very long pasted message keeps its start in view of the model, and the rest can be brought back when needed

### Changed

- The room kept for thinking and replies scales with the model's context window
- The event log page appears in development builds only

### Fixed

- The message box can be edited while a reply is being written
- A request the server rejects as too long is retried after making room
- Empty replies from the model are asked for again
- Many requests in a row no longer run out of network ports

## [0.5.0] - 2026-12-11

Sprint 5, pull request 6. Most of this release is groundwork that is not switched on in the app yet.

### Added

- Tools for reading, searching, editing, writing and deleting files, running commands, and reading Git status and diffs, all confined to the project folder; not available in the chat yet
- An agent loop with limits on steps and time; not available in the chat yet
- The test harness for the validation experiment

### Fixed

- Tool calls from servers that leave out or repeat call IDs are kept apart

## [0.4.0] - 2026-12-11

Sprint 4, pull request 5.

### Added

- Conversations are kept in a permanent record that nothing overwrites
- Every request is checked against the model's context window before it is sent, and refused if it would not fit
- API keys are stored in the Windows Credential Manager
- Sliders for the context safety margin and the token estimate allowance
- A thinking switch and reasoning levels on the chat page, shown when the model supports them
- A button that copies a reply as Markdown
- A setting for how long to wait for a reply to start

### Changed

- The reasoning level moved from the provider settings to the chat page

### Fixed

- Long replies are no longer cut off and lost by the request timeout
- The warning that a server may be shortening prompts no longer appears by mistake

## [0.3.0] - 2026-12-10

Sprint 3, pull request 4.

### Added

- Streaming chat with any OpenAI-compatible server, with cancel, automatic retries and a context meter
- Conversations resume after a restart, with both your messages and the replies
- Formatted replies, chat bubbles, and a collapsed "Thought" block for the model's reasoning
- Requests take turns, so two chats never use the model at the same time

### Fixed

- The message box stays in place while the message list scrolls

## [0.2.0] - 2026-11-30

Sprint 2.

### Added

- Provider profiles: add, edit, delete and pick a default model server
- Connection test and model list for OpenAI-compatible servers
- Application settings that are kept between restarts

### Fixed

- Provider settings are saved and shown correctly

## [0.1.0] - 2026-11-29

Sprint 1.

### Added

- The first Windows desktop app: a window, an event log saved to a local database and replayed after a restart, and logs that hide secrets
