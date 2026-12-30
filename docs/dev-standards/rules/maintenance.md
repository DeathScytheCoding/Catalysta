# Standards maintenance

Check the installed standards only when the user runs the setup prompt or explicitly requests a standards check or update. The installed standards version is the `<!-- dev-standards: vX.Y.Z -->` marker in the root `AGENTS.md`. The project's own release version is a separate value.

## Check

1. Read the marker and compare its numeric major, minor and patch components with `VERSION` from
   [dev-standards](https://github.com/DeathScytheCoding/dev-standards). Read only the version file for a check.
   Use the default branch of that repository, or an official checkout the user provides.
2. Report installed version, available version and current, outdated or ahead. Treat an invalid, duplicate or missing managed marker as needing repair. If the source is unavailable, report the available version as unknown and continue using the installed rules.
3. A check leaves the target repository unchanged. Leave upgrades to the explicit update action.

## Update

Use the Quick start prompt from the upstream README. Read the routing and `UPGRADE.md` from the same checkout as its `VERSION`. Plan the update through the active planning backend, wait for approval and preserve the installed settings and work. Use the existing integration base and approval gates.

If the update is already applied, report its status. For a same-version command layout change, use the scoped reconfiguration procedure in upstream `INSTALL.md`.
