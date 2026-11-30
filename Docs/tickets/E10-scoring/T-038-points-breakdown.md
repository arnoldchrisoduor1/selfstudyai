---
id: T-038
title: Split points into reviews, quizzes, gold, and streak
epic: E10-scoring
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-002, T-004, T-028, T-042]
gaps: [analytics-7]
screens: [Analytics]
crates: [core, learning, storage, api]
feature_flag: points_breakdown
---

## Summary

Aggregate `points_ledger` into review, quiz, gold, and streak shares for a reporting window. Ledger reasons stay `answer` and `override_compensation`. The split is derived, not a new reason enum.

## User-visible behavior

Flag off: `GET /points-ledger` stays the current rows. No breakdown route.

Flag on: Analytics shows four shares for the window from T-042. Default window is the last 30 days when no query is set.

No AI and no credits.

## Current state

`PointsLedgerEntry` has `amount`, `reason`, `attempt_id`, `test_id`, and `multiplier_breakdown` (`gold_multiplier`, `streak_bonus`, `test_multiplier`). Reasons are `answer` and `override_compensation` (`LEDGER_REASON_ANSWER`, `LEDGER_REASON_OVERRIDE`). Quiz awards are not distinguishable until the session is marked. Gap comment `analytics-7`.

## API contract

`GET /points/breakdown?from&to`

- Flag off: 404.
- Dates are `YYYY-MM-DD` in `learning_timezone`. Omitted: the semester window from T-042 when `semester_start` is set and the preset is not passed. This route's default, when `from` and `to` are omitted, is the last 30 local days. Clients that want the semester pass `from` and `to` from T-042.
- 200:

```json
{
  "from": "2026-10-22",
  "to": "2026-11-21",
  "total": 100,
  "reviews": 40,
  "quizzes": 30,
  "gold": 20,
  "streak": 10
}
```

The four parts are integer points and sum to `total`. Rounding remainder goes to `reviews`.

Classification of an `answer` row:

- `test_id` set: exclude from this breakdown. Test points are not one of the four design buckets. They stay in the ledger and are not in `total`.
- Else if the attempt's session exists and `ended_at` is set and mode is not `review_due`: add the base points (amount with gold and streak portions removed) to `quizzes`. T-028 is what makes finished quiz sessions recognizable.
- Else: that base goes to `reviews`.
- Gold portion: `amount * (gold_multiplier - 1) / gold_multiplier` when `gold_multiplier` > 1, else 0, into `gold`.
- Streak portion: the `streak_bonus` share of `amount` into `streak`. If the breakdown JSON lacks the keys, the whole amount stays in reviews or quizzes and gold and streak are 0 for that row.

`override_compensation` rows add their amount to `reviews`.

OpenAPI: the route.

## Data model

No new column. Read the ledger and join attempts to sessions.

## Business logic

Use the stored `multiplier_breakdown`. Do not recompute points. Document the split in `Docs/LEARNING_ENGINE.md` without changing the award formula.

## Local-only vs synced behavior

The ledger already syncs by id. The breakdown is a read.

## AI and cost impact

None.

## Events and audit

None. `points.awarded` stays the T-007 event for reason `answer` only.

## Security and privacy

Totals only. Tenant filter.

## Edge cases

- Empty window: all zeros.
- Bad date: 400.
- Flag off: 404.
- Session not finished: count as reviews, not quizzes.

## Acceptance criteria

1. Given the flag off, when the route runs, then 404.
2. Given one review answer of 10 with no multipliers, then `reviews` is 10 and `total` is 10.
3. Given a finished practice session award, then the base points land in `quizzes`.
4. Given `test_id` set, then that amount is not in `total`.
5. Given the four numbers, then they sum to `total`.

## Test plan

Unit test the split with fixture ledger JSON. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(analytics-7)`. The chart uses the four fields. Flag off keeps the placeholder.

## Docs to update

`Docs/LEARNING_ENGINE.md`: how a row is split. The award formula is unchanged.

## Out of scope

New ledger reasons. Changing anti-farm or idempotency.

## Definition of done

- [x] Route documented
- [x] Split test green
- [x] Gap comment removed
- [x] Flag `points_breakdown` default off

## Open questions

None. Test awards are excluded from the four buckets.
