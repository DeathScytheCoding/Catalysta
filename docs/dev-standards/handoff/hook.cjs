"use strict";

// Local lifecycle adapter for the project-handoff skill. It never reads a transcript.
const { execFileSync } = require("node:child_process");
const { createHash, randomUUID } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");

const fields = ["task", "state", "checks", "pending", "next"];
const checkpointPattern = /<dev-standards-checkpoint>\s*([\s\S]*?)\s*<\/dev-standards-checkpoint>/;
const sensitiveText = /-----BEGIN .*PRIVATE KEY-----|\b(?:gh[pousr]_[a-z0-9_]{20,}|github_pat_[a-z0-9_]{20,}|sk-[a-z0-9_-]{20,}|AKIA[A-Z0-9]{16}|Bearer\s+[\w.-]{16,})|\b(?:password|api[_-]?key|token|secret)\s*[=:]\s*["']?[\w.+/-]{8,}/i;
const sessionPattern = /^[a-z0-9_-]{1,128}$/i;
const compactInstructions = [
    "Preserve the current repository work for the project-handoff skill.",
    "If there is meaningful work, add one <dev-standards-checkpoint> section to the summary.",
    "Inside it put a single JSON object with these string fields: task, state, checks, pending, next.",
    "Close the section with </dev-standards-checkpoint>.",
    "Use short verified facts and mark unknown results or approvals. Keep each field under 600 characters.",
    "Exclude secrets, transcripts, unrelated discussion, and unconfirmed claims."
].join("\n");

function git(cwd, ...args)
{
    return execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
}

function digest(value)
{
    return createHash("sha256").update(value).digest("hex");
}

function sameFile(left, right)
{
    const first = fs.statSync(left, { bigint: true });
    const second = fs.statSync(right, { bigint: true });
    return first.dev === second.dev && first.ino === second.ino;
}

function gitState(input)
{
    const root = fs.realpathSync(git(__dirname, "rev-parse", "--show-toplevel"));
    const installedPath = path.join(root, "docs", "dev-standards", "handoff", "hook.cjs");
    if (!sameFile(installedPath, __filename))
    {
        throw new Error("Run the handoff adapter installed in the target repository.");
    }
    if (input.cwd && !sameFile(git(input.cwd, "rev-parse", "--show-toplevel"), root))
    {
        throw new Error("Hook is running outside this project's worktree.");
    }
    const branch = git(root, "symbolic-ref", "--quiet", "--short", "HEAD");
    const gitDir = git(root, "rev-parse", "--absolute-git-dir");
    // An unborn branch can hydrate a handoff but has no commit to attach to a checkpoint.
    let head = null;
    try
    {
        head = git(root, "rev-parse", "--verify", "HEAD");
    }
    catch {}
    return { root, branch, head, directory: path.join(gitDir, "dev-standards-handoff") };
}

function safeRead(file, sizeLimit)
{
    try
    {
        const stat = fs.lstatSync(file);
        if (stat.isFile() && stat.size <= sizeLimit)
        {
            return fs.readFileSync(file, "utf8");
        }
    }
    catch (error)
    {
        if (error.code !== "ENOENT") throw error;
    }
    return null;
}

function readHandoff(context)
{
    const docs = path.join(context.root, "docs");
    if (!fs.existsSync(docs) || !fs.lstatSync(docs).isDirectory()) return null;
    return safeRead(path.join(docs, "HANDOFF.md"), 64 * 1024);
}

function checkpointFields(input)
{
    if (!input || !["task", "state", "next"].every((key) => typeof input[key] === "string" && input[key].trim()))
    {
        return null;
    }
    const values = {};
    for (const key of fields)
    {
        const value = input[key] ?? "";
        if (typeof value !== "string" || value.length > 600 || sensitiveText.test(value)) return null;
        values[key] = value.trim();
    }
    return values;
}

function localPath(context, kind, session)
{
    return path.join(context.directory, `${kind}-${digest(`${context.branch}\n${session}`)}.json`);
}

function readJson(file)
{
    const contents = safeRead(file, 24 * 1024);
    if (!contents) return null;
    try
    {
        return JSON.parse(contents);
    }
    catch (error)
    {
        if (!(error instanceof SyntaxError)) throw error;
        return null;
    }
}

function writeJson(file, data)
{
    fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 });
    const temporary = `${file}.${randomUUID()}.tmp`;
    try
    {
        fs.writeFileSync(temporary, JSON.stringify(data), { flag: "wx", mode: 0o600 });
        fs.renameSync(temporary, file);
    }
    finally
    {
        fs.rmSync(temporary, { force: true });
    }
}

function saveCheckpoint(context, session, values, completionPending)
{
    const file = localPath(context, "checkpoint", session);
    writeJson(file, {
        ...values,
        branch: context.branch,
        head: context.head,
        savedAt: new Date().toISOString(),
        completionPending,
        handoffDigest: digest(readHandoff(context) ?? "")
    });
}

function validCheckpoint(context, record)
{
    return record?.branch === context.branch && record.head === context.head &&
        typeof record.savedAt === "string" && checkpointFields(record);
}

function latestCheckpoint(context, session)
{
    if (!fs.existsSync(context.directory)) return null;
    if (session)
    {
        const current = readJson(localPath(context, "checkpoint", session));
        if (validCheckpoint(context, current)) return current;
    }
    return fs.readdirSync(context.directory)
        .filter((name) => /^checkpoint-[a-f0-9]{64}\.json$/.test(name))
        .map((name) => readJson(path.join(context.directory, name)))
        .filter((record) => validCheckpoint(context, record))
        .sort((left, right) => right.savedAt.localeCompare(left.savedAt))[0] ?? null;
}

function sessionContext(context, session, source)
{
    const handoff = readHandoff(context);
    const checkpoint = latestCheckpoint(context, session);
    const restored = localPath(context, "hydration", session);
    const contextKey = digest(JSON.stringify([source, context.head, handoff, checkpoint?.savedAt]));
    if (readJson(restored)?.key === contextKey) return {};
    writeJson(restored, { key: contextKey });

    const next = [
        "Apply AGENTS.md and the project-handoff skill when working on this project.",
        `Project handoff session ID: ${session}.`
    ];
    if (handoff)
    {
        next.push("If current work state is missing or stale, read docs/HANDOFF.md and reconcile it with Git and the active planning record.");
    }
    if (checkpoint)
    {
        next.push("A local checkpoint is available. Use the project-handoff restore procedure if current state is missing. Verify the branch and task before using it.");
    }
    return { hookSpecificOutput: { hookEventName: "SessionStart", additionalContext: next.join(" ") } };
}

function stop(context, session, input)
{
    const file = localPath(context, "checkpoint", session);
    const record = readJson(file);
    if (!record?.completionPending) return {};

    // Consume the request exactly once, even when another hook already resumed the turn.
    writeJson(file, { ...record, completionPending: false });
    if (input.stop_hook_active || digest(readHandoff(context) ?? "") !== record.handoffDigest) return {};
    return {
        decision: "block",
        reason: "A meaningful project checkpoint was saved but docs/HANDOFF.md was not updated. If this work turn is ending, use the project-handoff skill to refresh it. Keep the normal approval and checkpoint rules."
    };
}

function runHook(client, input)
{
    if (!["claude", "codex"].includes(client) || !sessionPattern.test(input.session_id ?? ""))
    {
        return {};
    }
    const context = gitState(input);
    const session = input.session_id;
    const event = input.hook_event_name;
    if (event === "SessionStart")
    {
        return sessionContext(context, session, input.source);
    }
    if (event === "PreCompact")
    {
        fs.rmSync(localPath(context, "hydration", session), { force: true });
        return client === "claude" ? compactInstructions : {};
    }
    if (input.permission_mode === "plan") return {};
    if (event === "PostCompact" && client === "claude")
    {
        const section = checkpointPattern.exec(input.compact_summary ?? "");
        if (section)
        {
            const values = checkpointFields(JSON.parse(section[1]));
            if (values)
            {
                const previous = readJson(localPath(context, "checkpoint", session));
                const stillPending = previous?.completionPending === true &&
                    previous.handoffDigest === digest(readHandoff(context) ?? "");
                saveCheckpoint(context, session, values, stillPending);
            }
        }
    }
    if (event === "Stop") return stop(context, session, input);
    return {};
}

function main([client, suppliedSession])
{
    if (client === "restore")
    {
        // Only validated checkpoints from this branch and HEAD can be returned.
        if (suppliedSession && !sessionPattern.test(suppliedSession)) throw new Error("Invalid handoff session ID.");
        const checkpoint = latestCheckpoint(gitState({}), suppliedSession);
        return checkpoint ? { ...checkpointFields(checkpoint), branch: checkpoint.branch, head: checkpoint.head, savedAt: checkpoint.savedAt } : {};
    }
    const source = fs.readFileSync(0, "utf8");
    const input = JSON.parse(source || "{}");
    if (client === "checkpoint")
    {
        const values = checkpointFields(input);
        if (!values || (suppliedSession && !sessionPattern.test(suppliedSession)))
        {
            throw new Error("Expected a short checkpoint with task, state and next, and no credentials.");
        }
        saveCheckpoint(gitState({}), suppliedSession ?? "manual", values, Boolean(suppliedSession));
        return { saved: true };
    }
    return runHook(client, input);
}

try
{
    const result = main(process.argv.slice(2));
    process.stdout.write(typeof result === "string" ? result : JSON.stringify(result));
}
catch (error)
{
    if (["checkpoint", "restore"].includes(process.argv[2]))
    {
        process.stderr.write(`${error.message}\n`);
        process.exitCode = 1;
    }
    else
    {
        // Hook failures must not block startup, compaction, or completion.
        process.stderr.write("Project handoff hook could not process this event. The saved handoff was kept.\n");
        if (process.argv[2] === "codex") process.stdout.write("{}");
    }
}
