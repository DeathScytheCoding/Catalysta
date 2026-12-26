# Preventing search smuggling — 2026-12-24

**Status:** Research for a possible web search feature. Nothing is scheduled or approved, and nothing was built or
measured in Catalysta. The MVP has no web tools (`PI-5`); the spec lists "research/web tools" under Later (§8.3).

## The problem

Search smuggling is when a model guesses an answer first, then searches for pages that agree with it. The name comes
from [Dan Shapiro's article of December 2026](https://www.danshapiro.com/blog/2026/12/search-smuggling/). Asked for the
95th percentile of therapist rates in Seattle, an agent searched for "$250" OR "$300" and duly found $250.
The sources are real, so checking the citations does not reveal the problem. The search queries do.

What we want instead: research the question itself, and leave the answer open until there is enough information for a
reasonable estimate. If there never is, say so.

## What the evidence says

| Source | Finding | Limits |
| --- | --- | --- |
| [Shapiro](https://www.danshapiro.com/blog/2026/12/search-smuggling/) | 11 models, 1,075 runs, 13,248 searches. More than half of the runs put a guessed price in a search: 32% at low thinking, 79% at extra high. The share per search stayed at 13–15%; more thinking meant more searches. Having the model read the article first took smuggled queries from 42 of 131 to 0 of 190. | One author, not peer reviewed, mainly one question. The fix was tried on 3 models and 2 questions, and counted queries, not better answers. |
| [Cognitive Bias Signatures](https://arxiv.org/pdf/2611.05720) | A wrong starting guess cut accuracy by up to 43.5 points. Depending on the model, the harm came from what it searched for, what it opened, or how it read it. "Look for evidence against" helped some models (+23 and +30 points) and hurt another (−10.5). | Synthetic documents; the fixes were exploratory. |
| [Failing to Falsify](https://arxiv.org/abs/2604.02485) | Prompting models to consider counterexamples raised rule discovery from 42% to 56% across 11 models. | A puzzle, not web search. Abstract only. |
| [FALCA](https://arxiv.org/pdf/2610.28361) | A separate checker with its own context, told to refute candidate answers, raised a 4B model's average score from 51.8 to 55.5 without training. Training took it to 64.7. | The authors' own harness and judge. |
| [DRNoise](https://arxiv.org/pdf/2607.17291) | One page stating a false answer cut accuracy by 66 to 88 points in four strong models, often after they had found the true records. A general "verify" prompt only raised GPT-5.4 from 12% to 28%. | Synthetic documents, 100 tasks. |
| [Research Agents Feed Doubts, Not Beliefs](https://aclanthology.org/2026.realm-1.45/) | When the user voiced doubt, conclusions moved towards rejection. About three quarters of the shift came from how results were read, not which were found. | 48 health claims, four agents. |
| [Over-Searching](https://arxiv.org/abs/2601.05503) | Search helps on answerable questions but makes models worse at admitting a question is unanswerable, more so in reasoning models. | Abstract only. |

The papers were read through a page-reading tool that summarises, so check a figure at its source before relying on it.

**Conclusions**

1. Instructions help, but no single instruction works for every model. Catalysta supports many models, so the harness
   should enforce what it can and prompts should cover the rest.
2. More thinking or more searching is not a fix.
3. Clean queries are not enough. Bias also enters when choosing pages, reading them and writing the answer.

## Suggested design

These are our proposals, drawn from the evidence above. None has been tested.

1. **Question before answer.** Before the first search, the model records what is being asked, what data would answer it,
   and what counts as enough. It does not record a guess.
2. **Query check in the Rust core.** Before a search is sent, compare its figures, names and quoted phrases with the
   user's messages and the results retrieved so far. A specific that appears in neither came from the model, so return the
   query to be rewritten neutrally. The ledger already holds what this needs (`CX-1`).
3. **Labelled checks.** Testing a candidate answer is legitimate once a source has raised it. The model marks the search
   as a check, and must also search for evidence against the candidate.
4. **Gather, then conclude.** The model notes findings with their sources first and answers from those notes. Notes that
   disagree with each other are kept, including when context is folded or compacted.
5. **Three honest endings.** An answer with sources, an estimate with a range and its working, or "not enough
   information" with what is missing. Running out of searches leads to one of the last two, never to a confident answer.
6. **Visible queries.** The chat lists every search, because the queries are where a person can spot smuggling.
7. **Optional second look.** A fresh context tries to refute the draft answer. It costs extra tokens on a local model, so
   add it only if tests show a gain.

**What the query check cannot catch:** guesses worded without a specific ("expensive therapist Seattle"), a guess that
happens to appear in an earlier result, and biased reading. It will also flag useful background knowledge, such as an
official product name, so it should ask for a rewrite or a reason instead of blocking outright.

**Related but separate:** web pages can also carry false claims or injected instructions. Results must stay untrusted
data (§4.8), and adding any web tool means changing `PI-5` through a decision.

## How to test it

- Use questions whose answer must be worked out from data, with a known answer, plus some that cannot be answered.
- Serve fixed search results from a mock search service, so runs can be repeated; include pages that support a
  tempting wrong answer.
- Compare no safeguards, prompt only, and prompt plus query check, on the local reference models.
- Measure smuggled queries per search **and** per run, answer accuracy, correct "not enough information" replies, wrongly
  flagged queries, and tokens. Fewer smuggled queries alone is not success if the answers do not improve.

## Open questions for when this is planned

- Which search provider, given that Catalysta is local-first and queries leave the machine?
- Does every search ask for permission?
- Is this a quick lookup tool, a longer research mode, or both? Simple lookups need fewer of these steps.
