# Coding standards

Read during review, not implementation. Three rules so far — all
judgement calls no lint can decide; each earned its place by a bug the
reviewer caught that CI could not.

## Typed API seams

When a wire label already has a serde enum in `leaflog-core`
(`Phase`, `FittedPhase`, …), deserialize into that enum. Never carry a
`String` across an API seam and hand-match the labels: the catch-all
arm degrades silently on label drift, with no compile error and no
test failure, and the drift resurrects exactly the bug the code fixed.
An exhaustive match gets you a compile error the day the enum grows;
the fallback gets you nothing.

Pinned by: `wire_label_matches_serde` (core) — serde names are the
wire contract, the labels must never fork from it.

## Property tests assert the named contract

A property test must verify against the named API (`starts_by_age`,
`phase_at`, …), never against a re-derived copy of the predicate
under test: a copy verifies the implementation against itself, so a
gating change passes both while the contract and the check drift
together. If the property needs a concept, name it beside the
implementation and call it from both sites.

## No equality on derived dates across fetches

A value the server derives from the wall clock (`today_day`, any grow-day
or phase day) must not be equality-compared against the same field read
from an earlier response: the two fetches can straddle the grow's
timezone midnight, and the test then flakes once a day, milliseconds
wide, uninvestigable. Assert the semantic relationship instead — a flip
may lawfully bump the count, never reset it, so `>=` pins the contract —
or read both sides from a single response.
