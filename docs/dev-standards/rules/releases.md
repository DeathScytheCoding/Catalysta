# Release workflow

## Versioning

The project uses semantic versioning: `MAJOR.MINOR.PATCH`.

Registry-publishing projects follow `docs/docker/WORKFLOW.md` for candidate and prerelease
versions: development publishes a unique prerelease version and configurable channel alias;
main promotions publish that version and latest only if SemVer increases. A same-version main
merge skips the image build, push and release; a lower/invalid version fails. Internal-only work
does not force a bump. Development may still publish its prerelease without changing the source
version. Determine the candidate from release-worthy changes since the last stable release.

From `1.0.0` on, for each sprint or delivery batch:

- Any breaking change (`!` commits) → bump MAJOR, reset the others to 0.
- Otherwise, any `feat` → bump MINOR, reset PATCH to 0.
- Otherwise, any `fix` or `perf` → bump PATCH.
- Only `docs`, `test`, `style`, `refactor`, `build` or `chore` → no bump and no release.

Before `1.0.0` (`0.y.z`): breaking changes and features bump MINOR, fixes bump PATCH.
Moving to `1.0.0` is the user's decision only.

Pre-releases (`1.0.0-rc.1`, `1.0.0-rc.2`, ...) are used only when the user asks for them. Each sprint before the
real release bumps only the last number (`-rc.2` → `-rc.3`). Dropping the suffix is the user's decision.

`CHANGELOG.md` follows the format in that file: newest version first, with `Added`, `Changed`, `Fixed`, `Removed` sections
written for a user of the project, not a developer.

## Releases and tags

For non-container projects, the user merges sprint/delivery PRs, so tags are made after the merge, in a later session.
For registry-publishing projects, use the Docker profile's post-merge reconciliation instead
of the Markdown or Jira standalone tagging check: stable Git tag, GitHub release and Jira version
(if enabled) wait for confirmed stable main merge and published image/digest. Development builds
never create a stable Git tag or release.
For non-container Jira projects follow the release planning, prep and post-merge reconciliation in
`docs/jira/WORKFLOW.md` instead of the Markdown tagging check below. Only mark a Jira version
released once the matching GitHub release is confirmed and release gates pass.

**Release tagging check** (every session start):

1. `git fetch --all --tags`, then list existing tags: `git tag --list --sort=-v:refname`.
2. Read the versions in the `## [X.Y.Z]` (or `## [X.Y.Z-rc.N]`) headings of `CHANGELOG.md` on `origin/main` (`git show origin/main:CHANGELOG.md`).
3. For each version in the changelog with no matching `vX.Y.Z` tag, find the merge commit on `main` that brought it in:
   `git log origin/main --first-parent --merges --format="%H %s"`, and confirm that commit contains that version.
4. Create an annotated tag on that merge commit: `git tag -a vX.Y.Z <commit> -m "vX.Y.Z"`, then `git push origin vX.Y.Z`.
5. Create a GitHub release for the tag with that version's changelog section as the notes
   (for example `gh release create vX.Y.Z --title "vX.Y.Z" --notes-file <file>`).
6. Set the matching sprint file `Status` to `Released`. Since nothing is committed to `main`, make this change
   on the next sprint branch, as part of its `docs: sprint NN plan` commit.
7. If you cannot push tags or create releases, give the user the exact commands to run instead.

Never create a tag that already exists, and never touch a tag that is not in `vX.Y.Z` or `vX.Y.Z-<pre-release>` form.
List any odd tags for the user instead. Mark GitHub releases of pre-release versions as pre-releases (`gh release create --prerelease`).
