// Fails when a tracked Markdown file links to a file that does not exist.
"use strict";

const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

// A link in running text: [text](target). Web addresses, anchors and mail links are left out.
const RELATIVE_LINK = /\]\((?!https?:|#|mailto:)([^)\s]+)\)/g;
// Prompts for test subjects show links as examples of input.
const SKIPPED = /^experiments\/.*\/prompt\.md$/;

/**
 * Finds the links of one Markdown file that lead nowhere.
 *
 * @param {string} file path of the file, relative to the repository root
 * @returns {string[]} the broken targets, as written
 */
function brokenLinks(file)
{
    const targets = Array.from(fs.readFileSync(file, "utf8").matchAll(RELATIVE_LINK), (match) => match[1]);
    return targets.filter((target) =>
    {
        const linked = decodeURIComponent(target.split("#")[0]);
        return !fs.existsSync(path.join(path.dirname(file), linked));
    });
}

const files = execFileSync("git", ["ls-files", "-z", "--", "*.md"], { encoding: "utf8" })
    .split("\0")
    .filter((file) => file && fs.existsSync(file) && !SKIPPED.test(file));
const problems = files.flatMap((file) => brokenLinks(file).map((target) => `${file}: ${target}`));

if (problems.length > 0)
{
    console.error(`Links to missing files:\n${problems.join("\n")}`);
    process.exitCode = 1;
}
else
{
    console.log(`Links checked in ${files.length} Markdown files.`);
}
