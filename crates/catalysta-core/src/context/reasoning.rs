//! Which reasoning stays in the working context (`PR-7`, `CX-5` (e), D-099).
//!
//! While a turn is being worked on, its reasoning is sent back with the tool
//! calls it led to. A model that sees only its calls, never its thinking,
//! copies that and stops thinking (K-063). Once the turn is complete, or the
//! user writes again, its reasoning is dropped; the ledger keeps it.
//!
//! Kept reasoning may take [`SHARE_PERCENT`] of the input budget, whatever
//! else a conversation runs. Above that, [`plan`] keeps the newest thoughts
//! whole up to half of the share, shortens older ones to their last
//! [`TAIL_TOKENS`] tokens (where a thought says what it decided), and drops
//! the oldest that still do not fit. Going down to about half means that the
//! prefix changes once in many steps, not at every one (`CX-10`).
//!
//! A kept thought can also be copied: the model opens the next one with the
//! same words and goes over the same ground, at worst word for word (K-068).
//! [`unrepeat`] takes the shared opening out of the context when that happens.

use super::store::NewOperation;
use super::view::{self, ItemState};
use super::{estimate, ContextOperation, ItemKind, LedgerItem, OperationKind};

/// The share of the input budget that kept reasoning may take.
pub const SHARE_PERCENT: u32 = 15;

/// What is left of a shortened thought, in tokens.
pub const TAIL_TOKENS: u32 = 120;

/// Two thoughts that agree in this many characters from the start, white space
/// aside, are the same thought started again. In 23 recorded runs only the
/// three that went over the same ground again reached it.
pub const SAME_OPENING: usize = 80;

/// Who decided these operations, as recorded.
pub const DECIDER: &str = "harness:PR-7";

/// The end of `text`, at most about `tokens` tokens, from the start of a line
/// or sentence where there is one.
pub fn tail(text: &str, tokens: u32) -> &str {
    let text = text.trim();
    if estimate::text_tokens(text) <= tokens {
        return text;
    }
    let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let at = starts.partition_point(|&i| estimate::text_tokens(&text[i..]) > tokens);
    let end = &text[starts.get(at).copied().unwrap_or(text.len())..];
    let boundary = [". ", "\n"]
        .iter()
        .filter_map(|mark| end.find(mark).map(|i| i + mark.len()))
        .min()
        .filter(|&i| i <= end.len() * 3 / 4);
    end[boundary.unwrap_or(0)..].trim_start()
}

/// Whether `a` starts over what `b` said ([`SAME_OPENING`]).
pub fn same_opening(a: &str, b: &str) -> bool {
    let letters = |text| str::chars(text).filter(|c| !c.is_whitespace());
    let shared = letters(a)
        .zip(letters(b))
        .take_while(|(x, y)| x == y)
        .take(SAME_OPENING)
        .count();
    shared == SAME_OPENING
}

/// When the newest thought of the turn starts over an earlier one, what to
/// change so that the opening is not there to be copied again: long thoughts
/// are shortened to their end, and of short ones only the newest stays.
pub fn unrepeat(items: &[LedgerItem], operations: &[ContextOperation]) -> Vec<NewOperation> {
    let mut thoughts = items.iter().filter(|i| i.kind == ItemKind::Reasoning).rev();
    let Some(newest) = thoughts.next() else {
        return Vec::new();
    };
    let earlier: Vec<&LedgerItem> = thoughts
        .filter(|i| i.turn == newest.turn && same_opening(&i.content, &newest.content))
        .collect();
    if earlier.is_empty() {
        return Vec::new();
    }
    let current = view::compute(items, operations);
    let state = |item: &LedgerItem| {
        current
            .iter()
            .find(|v| v.item.id == item.id)
            .map(|v| v.state)
    };
    let long =
        |item: &LedgerItem| tail(&item.content, TAIL_TOKENS).len() < item.content.trim().len();
    let ids = |chosen: Vec<&LedgerItem>| chosen.iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    let shorten = ids(std::iter::once(newest)
        .chain(earlier.iter().copied())
        .filter(|i| long(i) && state(i) == Some(ItemState::Live))
        .collect());
    let drop = ids(earlier
        .iter()
        .copied()
        .filter(|i| !long(i) && state(i) == Some(ItemState::Live))
        .collect());
    [
        (
            OperationKind::Truncate,
            shorten,
            "reasoning that starts over an earlier thought, shortened to its end",
        ),
        (
            OperationKind::Drop,
            drop,
            "reasoning that a later thought repeats",
        ),
    ]
    .into_iter()
    .filter(|(_, ids, _)| !ids.is_empty())
    .map(|(kind, ids, reason)| NewOperation::new(kind, ids, reason, DECIDER))
    .collect()
}

/// Drops every reasoning item that is still shown: the turn is over.
pub fn end_turn(items: &[LedgerItem], operations: &[ContextOperation]) -> Option<NewOperation> {
    let ids: Vec<String> = view::compute(items, operations)
        .into_iter()
        .filter(|v| v.item.kind == ItemKind::Reasoning)
        .filter(|v| matches!(v.state, ItemState::Live | ItemState::Truncated))
        .map(|v| v.item.id)
        .collect();
    (!ids.is_empty()).then(|| {
        NewOperation::new(
            OperationKind::Drop,
            ids,
            "reasoning is excluded from the working context once its turn completes",
            DECIDER,
        )
    })
}

/// What to shorten and drop so that the kept reasoning fits its share of
/// `input_budget`. Empty while it does. The newest thought is never touched.
pub fn plan(
    items: &[LedgerItem],
    operations: &[ContextOperation],
    input_budget: u32,
) -> Vec<NewOperation> {
    let share = (u64::from(input_budget) * u64::from(SHARE_PERCENT) / 100) as u32;
    let current = view::compute(items, operations);
    let sent = view::sent_items(&current);
    let kept: Vec<_> = sent
        .iter()
        .filter(|s| s.kind == ItemKind::Reasoning)
        .collect();
    if kept.iter().map(|s| s.token_estimate).sum::<u32>() <= share {
        return Vec::new();
    }
    let (mut whole, mut short) = (0u32, 0u32);
    let (mut shorten, mut drop) = (Vec::new(), Vec::new());
    let mut full = true;
    for (age, thought) in kept.iter().rev().enumerate() {
        full &= age == 0 || whole + thought.token_estimate <= share / 2;
        if full {
            whole += thought.token_estimate;
            continue;
        }
        let tokens = estimate::item_tokens(tail(&thought.item.content, TAIL_TOKENS));
        if short + tokens > share / 2 {
            drop.push(thought.item.id.clone());
            continue;
        }
        short += tokens;
        if tokens < thought.token_estimate {
            shorten.push(thought.item.id.clone());
        }
    }
    [
        (
            OperationKind::Truncate,
            shorten,
            "older reasoning shortened to its end",
        ),
        (
            OperationKind::Drop,
            drop,
            "oldest reasoning dropped: over its share of the context",
        ),
    ]
    .into_iter()
    .filter(|(_, ids, _)| !ids.is_empty())
    .map(|(kind, mut ids, reason)| {
        ids.reverse();
        NewOperation::new(kind, ids, reason, DECIDER)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{content_hash, new_id, Provenance};

    fn item(seq: u64, run: &str, kind: ItemKind, content: &str) -> LedgerItem {
        LedgerItem {
            id: new_id("itm"),
            seq,
            conversation_id: "c".into(),
            run_id: run.into(),
            turn: 1,
            kind,
            content: content.into(),
            token_estimate: estimate::item_tokens(content),
            provenance: Provenance::Trusted,
            refs: vec![],
            branch_id: None,
            content_hash: content_hash(kind, content),
            created_at: 0,
        }
    }

    /// `count` steps, each with a thought of about `words` words.
    fn steps(count: u64, words: usize) -> Vec<LedgerItem> {
        (0..count)
            .flat_map(|n| {
                let run = format!("r{n}");
                let thought = format!("{}\nSo step {n} edits.", "word ".repeat(words));
                [
                    item(n * 2 + 1, &run, ItemKind::Reasoning, &thought),
                    item(n * 2 + 2, &run, ItemKind::AssistantMessage, "ok"),
                ]
            })
            .collect()
    }

    fn apply(plan: Vec<NewOperation>) -> Vec<ContextOperation> {
        plan.into_iter()
            .map(|op| ContextOperation {
                id: new_id("op"),
                seq: 0,
                conversation_id: "c".into(),
                kind: op.kind,
                item_ids: op.item_ids,
                reason: op.reason,
                decided_by: op.decided_by,
                branch_id: None,
                created_at: 0,
            })
            .collect()
    }

    fn sent_reasoning(items: &[LedgerItem], ops: &[ContextOperation]) -> Vec<(String, u32)> {
        let current = view::compute(items, ops);
        view::sent_items(&current)
            .iter()
            .filter(|s| s.kind == ItemKind::Reasoning)
            .map(|s| (s.content.to_string(), s.token_estimate))
            .collect()
    }

    #[test]
    fn reasoning_within_its_share_is_left_alone() {
        assert!(plan(&steps(5, 50), &[], 22_000).is_empty());
    }

    #[test]
    fn above_the_share_older_thoughts_keep_their_end_and_the_newest_stays_whole() {
        let items = steps(12, 400);
        let budget = 22_000;
        let ops = apply(plan(&items, &[], budget));
        let sent = sent_reasoning(&items, &ops);
        let total: u32 = sent.iter().map(|(_, t)| t).sum();
        assert!(total <= budget * SHARE_PERCENT / 100, "{total}");
        assert_eq!(sent.last().unwrap().0, items[22].content);
        assert!(sent.iter().all(|(text, _)| text.contains("So step")));
        assert!(sent.iter().any(|(text, _)| text.len() < 800), "{sent:?}");
        assert!(plan(&items, &ops, budget).is_empty(), "settled");
    }

    #[test]
    fn a_newest_thought_larger_than_the_share_is_kept() {
        let items = steps(2, 6_000);
        let ops = apply(plan(&items, &[], 22_000));
        let sent = sent_reasoning(&items, &ops);
        assert_eq!(sent.last().unwrap().0, items[2].content);
        assert!(sent[0].1 <= TAIL_TOKENS + 20, "{}", sent[0].1);
    }

    #[test]
    fn many_short_thoughts_lose_the_oldest() {
        let items = steps(200, 20);
        let ops = apply(plan(&items, &[], 8_000));
        let sent = sent_reasoning(&items, &ops);
        assert!(!sent.is_empty() && sent.len() < 200);
        assert!(sent.last().unwrap().0.contains("step 199"));
        assert!(!sent.iter().any(|(text, _)| text.contains("step 0 ")));
    }

    /// Steps whose thoughts are `texts`.
    fn thinking(texts: &[String]) -> Vec<LedgerItem> {
        let mut items = Vec::new();
        for (n, text) in texts.iter().enumerate() {
            let run = format!("r{n}");
            let seq = items.len() as u64;
            items.push(item(seq + 1, &run, ItemKind::Reasoning, text));
            items.push(item(seq + 2, &run, ItemKind::AssistantMessage, "ok"));
        }
        items
    }

    #[test]
    fn a_long_thought_started_again_leaves_only_the_ends() {
        let opening = "Wait, I need to check the list of functions in the notes. ".repeat(3);
        let long = |end: &str| format!("{opening}{}\n{end}", "And so on. ".repeat(200));
        let other = format!("Something else first. {}", long("Other."));
        let items = thinking(&[long("Use a table."), other.clone(), long("Write it now.")]);
        let ops = apply(unrepeat(&items, &[]));
        let sent = sent_reasoning(&items, &ops);
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[1].0, other, "a different thought is left alone");
        for (n, end) in [(0, "Use a table."), (2, "Write it now.")] {
            assert!(!sent[n].0.contains("list of functions"));
            assert!(sent[n].0.ends_with(end));
        }
        assert!(unrepeat(&items, &ops).is_empty(), "nothing left to do");
    }

    #[test]
    fn of_short_repeated_thoughts_only_the_newest_stays() {
        let opening = "The test expects the old order, so I will change the expected order in it: ";
        let texts: Vec<String> = (0..3).map(|n| format!("{opening}{opening}{n}")).collect();
        let items = thinking(&texts);
        let sent = sent_reasoning(&items, &apply(unrepeat(&items, &[])));
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, texts[2]);
    }

    #[test]
    fn openings_count_from_the_start_and_white_space_does_not() {
        let text = "Let me look at the parser again, because the second test still fails there, \
                    and then go on with the commands.";
        assert!(same_opening(text, &text.replace(' ', "\n  ")));
        assert!(!same_opening(text, &format!("Now {text}")));
        assert!(
            !same_opening("Let me check.", "Let me check."),
            "too short to tell"
        );
    }

    #[test]
    fn the_end_of_a_turn_drops_what_is_left() {
        let items = steps(3, 10);
        let ops = apply(end_turn(&items, &[]).into_iter().collect());
        assert!(sent_reasoning(&items, &ops).is_empty());
        assert!(end_turn(&items, &ops).is_none());
    }

    #[test]
    fn a_tail_starts_at_a_sentence_and_handles_any_text() {
        let text = format!("{}. The fix is to escape the plus.", "a b c ".repeat(300));
        assert_eq!(tail(&text, 30), "The fix is to escape the plus.");
        assert_eq!(tail("short", 30), "short");
        let odd = "é✓".repeat(500);
        assert!(odd.ends_with(tail(&odd, 20)) && estimate::text_tokens(tail(&odd, 20)) <= 20);
    }
}
