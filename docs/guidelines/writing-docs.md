# Writing docs — guidelines

_Drafted: 2026-11-17. Conventions for everything under `docs/`, ported from berlin's
(`~/workplace/berlin/docs/guidelines/writing-docs.md`), which ported them from k23's and hlk's. Quiet has no
original game to match, so it has no `reference/` folder and no evidence tags; research lives outside the
repository ([research](../how-to/research.md))._

Code style lives separately in [`coding.md`](coding.md).

## Layout

| Folder | Holds | Lifecycle |
|---|---|---|
| `docs/specs/` | **Living documents.** Current truth about *our* code: what it is now | Updated in place |
| `docs/adr/` | **Architecture Decision Records.** One decision each, numbered | **Written once, never edited** (except the one status flip on supersession) |
| `docs/plans/` | Milestones (status), the roadmap (order of work), the game's design target, the harvest list | Updated as plans change |
| `docs/design/` | Explorations, alternatives, parked ideas (created with its first doc) | Edited freely; no authority |
| `docs/how-to/` | Procedures the code can't express | Updated as procedures change |
| `docs/guidelines/` | How to write code and docs | Updated as conventions settle |

The load-bearing split:

- **A spec says what our code does now.** No history, no plans. When a decision changes it, rewrite the
  spec. A system that stops short of the obvious next thing says so in its spec's **What is not built**.
- **A plan says what we will build and in what order.** [`game-design.md`](../plans/game-design.md) is the
  target the game is built toward; when a part of it is built, its spec says what is true and the plan
  links there.
- **An ADR says what was decided, when, and why**, including what was believed at the time and later
  proved wrong. It is the only place decision archaeology belongs.
- **A design doc says what we were thinking about.** A spec, plan or ADR outranks it.

### Living documents: update these as work lands

Everything in `docs/specs/` and `docs/plans/`, plus `CLAUDE.md` and `README.md` when the repository's shape
changes. **On drift, the code wins over any doc, and a spec wins over `CLAUDE.md`.** Fix a doc that
contradicts the code in the same change, and say so.

What can drift mechanically is checked: `python -I tools/docs/check.py` (versions, names, paths, links,
ADRs linked; [verify](../how-to/verify.md#every-change)), and Claude Code's project hooks refuse a commit
while it fails and remind a session that changed code without a spec. To keep a spec checkable, state each
file format's and the protocol's current version in the phrase the check reads (`format N`, `now N`,
`= N`), add its row to `VERSIONS` in `tools/docs/check.py` the day the constant is written, and give our
code's names in backticks as the code spells them. **A name in backticks in a spec must exist in the
code**: write a planned thing's name in plain text until it does.

## ADRs

One decision per file, `docs/adr/NNNN-kebab-title.md`, numbered one higher than the highest existing file,
from [`0000-template.md`](../adr/0000-template.md). Title it with the decision itself ("The server owns the
world"), not the topic ("networking").

**Write an ADR when** a decision has real trade-offs, closes off an alternative, or would leave someone
asking "why is it like this?" Not for routine choices the code already explains.

**ADRs are never edited after they land.** To change a decision, write a new ADR and mark its header:

- `**Supersedes:** ADR NNNN`: fully replaced. Set the old one's status to `Superseded by ADR NNNN`.
- `**Revises:** ADR NNNN (which parts)`: partly replaced; the rest stands.

Once a decision has an ADR, the spec states the outcome and links to it. A decision Claude made for the
user to confirm says so in **Deciders**; when the user confirms or changes it, that is a new ADR or a
status flip, not an edit.

## Diagrams: Mermaid, not ASCII art

Fenced `mermaid` blocks: `flowchart` for architecture and data flow, `sequenceDiagram` for exchanges (a
client's input and the server's snapshot), `stateDiagram-v2` for state machines (a guard's alert). Quote
labels with punctuation; one node or edge per line.

## Every doc lists its references

End every doc with a `## Sources` section. Cite our code by `path` plus the item name (an ADR, never
edited, may give a line as of its date). Cite research by its path under `/home2/quiet-research/` and its
date; cite a measurement by the command that produced it and the date.

## House style

- Open with `_Drafted: YYYY-MM-DD. <one-line purpose>._`. Append `_Updated: YYYY-MM-DD. <what changed>._`
  (not in ADRs).
- Lead with a TL;DR or verdict for anything decision-oriented.
- Tables for comparisons; bold the actionable conclusion.
- Absolute dates. The user's own direction is quoted and dated: (the user, 2026-11-17).

## Sources

- `~/workplace/berlin/docs/guidelines/writing-docs.md`, `~/workplace/hlk/CLAUDE.md`: the rules ported
- [Mermaid documentation](https://mermaid.js.org/)
