---
id: T-037
title: Add a 0 to 1000 knowledge score on the dashboard
epic: E10-scoring
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-033, T-036]
gaps: [overview-1, analytics-5]
screens: [Overview, Analytics]
crates: [core, learning, api]
feature_flag: knowledge_score
---

## Summary

`GET /dashboard` gains a score clamped to 0–1000, a week-over-week delta, and a band. `total_points` and `level` stay on the existing curve.

## User-visible behavior

Flag off: dashboard has no knowledge score. Overview and Analytics keep the placeholders. Points and level still render.

Flag on: both screens show the same number. No AI and no credits.

## Current state

`Dashboard` has `total_points`, `level`, and `level_progress`. `level_from_points` is `n * 100` in `crates/learning/src/points.rs`. Gap comments `overview-1` and `analytics-5`. The formula was open. This ticket locks the default below.

## API contract

Flag on, dashboard adds:

```json
{
  "knowledge_score": 884,
  "knowledge_score_delta": 12,
  "knowledge_band": "strong"
}
```

Formula, written into `Docs/LEARNING_ENGINE.md` before the code is considered done:

- `accuracy` = mean attempt score in the last 30 days. Missing: drop the term.
- `mastery` = T-033 `mastered_count / card_count`. Missing or zero cards: drop the term.
- `gold` = T-036 `gold_accuracy`. Null: drop the term.
- Weights when all three exist: 0.4, 0.4, 0.2.
- When one is missing, renormalize the remaining weights so they sum to 1. If all are missing, score is 0.
- `knowledge_score` = round(1000 * weighted sum), clamped to 0..=1000.
- `knowledge_score_delta` = score now minus the same formula as of 7 days ago.
- `knowledge_band`: `building` under 600, `steady` under 800, `strong` from 800.

`total_points` and `level` are not inputs.

OpenAPI: the three fields.

## Data model

No new table. Computed on read.

## Business logic

Use `Store::clock()` for the 30-day and 7-day cutoffs. Gold accuracy as of 7 days ago counts only attempts before that instant on questions whose `gold_at` was already set.

## Local-only vs synced behavior

Computed from local rows. Sync changes it only by merging attempts and questions.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Three numbers. No per-question detail.

## Edge cases

- No activity: score 0, delta 0, band `building`.
- Gold accuracy 1 and no other terms: score 1000.
- Flag off: keys absent.

## Acceptance criteria

1. Given the flag off, when the dashboard loads, then `knowledge_score` is absent and `total_points` is unchanged.
2. Given accuracy 1, mastery 1, and gold accuracy 1, then the score is 1000 and the band is `strong`.
3. Given only mastery 0.5, then the score is 500.
4. Given no inputs, then the score is 0.
5. Given the score rose by 12 versus 7 days ago, then `knowledge_score_delta` is 12.

## Test plan

Unit test the formula in `crates/learning` with fixed inputs, including the renormalize case. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-1)` and `analytics-5`. Both read the dashboard fields. Flag off keeps placeholders. Do not relabel `total_points` as the knowledge score.

## Docs to update

`Docs/LEARNING_ENGINE.md`: the weights, the clamp, and the statement that level stays `n * 100`.

## Out of scope

Changing the points formula or the level curve.

## Definition of done

- [x] Formula in the learning doc
- [x] Unit test green
- [x] Gap comments removed
- [x] Flag `knowledge_score` default off

## Open questions

The formula was open. Implement the weights in this ticket (0.4 accuracy, 0.4 mastery, 0.2 gold accuracy) unless a later note replaces them before coding.
