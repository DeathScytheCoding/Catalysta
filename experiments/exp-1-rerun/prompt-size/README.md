# Prompt size test: the three system prompts

An early version of PB-070 (D-096, changed by the user on 2026-12-26): the same subjects with the small, medium and large system prompt, all at the full 128k window (Arm R).

| File | From | Tokens (Catalysta's own count) |
| --- | --- | ---: |
| `system-small.md` | the app's prompt, `crates/catalysta-core/prompts/agent-small.md`, filled in (a test keeps them equal) | 591 |
| `system-medium.md` | [`v3-original/medium-code.md`](../../../docs/system%20prompts/v3-original/medium-code.md) | 3,211 |
| `system-large.md` | [`v3-original/large-code.md`](../../../docs/system%20prompts/v3-original/large-code.md) | 5,935 |

Medium and Large keep V3's wording and order. Changed in both, because a tool is missing or the text contradicts the tools:

- **Left out:** the section "Context operations in practice", the paragraph on context controls in "Keep a small working set", and the three paragraphs on project memory. The headings "Tool and memory discipline"
  and "Memory and continuity" are now "Tool discipline" and "Continuity"; project memory is no longer named as a source of data.
- **`ask_user`:** "ask one specific question in your reply".
- **`attempt_final`:** the answer is submitted as a reply without tool calls, which ends the turn.
- **Two half sentences:** "the required final call" is "the final reply", and "in available context controls" is gone.
- **Added at the end:** "Tools and environment", five lines that also stand in Small: output limit and append mode, commands, system, workspace, shell.

Only in Large: "recall only its supporting evidence" is "read again only", and "use the submission" is "use the final reply".

**What the test can and cannot show:** Medium and Large lack the parts about tools that do not exist yet, so this is not a final verdict on them. The full test stays in PB-070 for when those tools exist.
Small is not only shorter: it is also a different text, so a difference shows which prompt does better, not that length alone is the reason.
