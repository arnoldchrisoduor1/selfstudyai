---
id: T-033
title: Define mastered and return subject mastery counts
epic: E09-curriculum
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004]
gaps: [overview-3, subjects-1, analytics-4]
screens: [Overview, Subjects, Analytics]
crates: [core, storage, learning, api]
feature_flag: curriculum
---

## Summary

A card is mastered when its FSRS state is `review`, its stability is at least 21 days, and its latest attempt score is at least `good_below` (default 0.95). Subject and dashboard counts use that rule.

## User-visible behavior

Flag off: `Dashboard.mastery` stays `[]`. Subjects have no mastery fields. Analytics concept counts stay on the placeholder.

Flag on: Overview shows mastered count, week-over-week delta, and mean stability. Subjects show `mastery_pct`, `mastery_delta`, `mastered_count`, and `card_count`. Analytics shows mastered and total concepts using the same rule. A concept is a topic. A topic is mastered when every card on it is mastered and it has at least one card. Topics with no cards are not mastered and still count in the total.

No AI and no credits.

## Current state

`build_dashboard` sets `mastery: []`. `Subject` has no counts. `good_below` is the rating threshold 0.95 (`learning_rating_thresholds`). Card state `review` and `stability` already exist. Gap comments `overview-3`, `subjects-1`, `analytics-4`.

## API contract

Flag on, `GET /dashboard` adds:

```json
{
  "mastered_count": 12,
  "mastered_delta": 3,
  "stability_pct": 40
}
```

`stability_pct` is round(100 * mean stability of mastered cards / 21), capped at 100. No mastered cards: 0. `mastered_delta` is the count now minus the count as of 7 days ago, using `review_logs` and attempts with timestamps before that instant. Do not use `created_at` on the question.

`GET /subjects` flag on adds `mastery_pct`, `mastery_delta`, `mastered_count`, `card_count`. `mastery_pct` is round(100 * mastered_count / card_count). Zero cards: 0. `mastery_delta` is the percentage-point change versus 30 days ago.

`GET /analytics/concepts?subject_id=`

- Flag off: 404.
- 200: `{ "mastered": 342, "total": 410 }`.
- `subject_id` optional. Omitted: all topics in the tenant.

OpenAPI: the fields and the route.

## Data model

No new column. The rule is computed. Latest attempt is the newest attempt for that question. No attempt: the card is not mastered.

## Business logic

State must be the `review` variant of `CardLearningState`, not `learning` or `relearning`. Stability >= 21. Latest score >= the user `good_below`, default 0.95.

Month delta uses 30 days. Week delta uses 7 days. Both use `Store::clock()` and the settings timezone only to choose the calendar cutoff at local midnight.

## Local-only vs synced behavior

Computed from local card states and attempts. After sync, card states are recomputed from logs, and this rule runs again. Do not sync a mastered boolean.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Counts only. No stems.

## Edge cases

- Card in `review` with stability 21 and no attempt: not mastered.
- Score equal to `good_below`: mastered.
- Flag off: dashboard keys absent, concepts route 404.

## Acceptance criteria

1. Given the flag off, when the dashboard loads, then `mastered_count` is absent.
2. Given state `review`, stability 21, and latest score 0.95, when the dashboard loads, then the card counts as mastered.
3. Given stability 20, then it does not count.
4. Given state `learning`, stability 40, and score 1, then it does not count.
5. Given the concepts route and two topics where one is fully mastered, then `mastered` is 1 and `total` is 2.

## Test plan

Unit test the rule in `crates/learning`. API test for the dashboard fields. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-3)`, `subjects-1`, and `analytics-4`. Flag off keeps placeholders.

## Docs to update

`Docs/LEARNING_ENGINE.md`: the mastered rule, the 7-day and 30-day deltas, and `stability_pct`.

## Out of scope

Syllabus tree (T-034). Resume and weak topics (T-035). Knowledge score (T-037). Daily `cards_mastered` series (T-040).

## Definition of done

- [x] Rule documented in the learning doc
- [x] Unit test green
- [x] Gap comments removed
- [x] Flag `curriculum` default off

## Open questions

The mastered rule was open. This ticket implements the proposed default: `review`, stability >= 21 days, latest score >= `good_below`.
