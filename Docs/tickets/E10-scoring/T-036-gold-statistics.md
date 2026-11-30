---
id: T-036
title: Record when a question became gold and return gold accuracy
epic: E10-scoring
priority: P2
size: M
phase: 3
status: done
blocked_by: [T-002, T-004]
gaps: [overview-4, subjects-3]
screens: [Overview, Subjects]
crates: [core, storage, learning, api]
feature_flag: gold_stats
---

## Summary

Store `gold_at` when a question becomes gold. Dashboard returns `gold_count`, `gold_delta`, and `gold_accuracy`. `created_at` is not `gold_at`.

## User-visible behavior

Flag off: dashboard omits the three fields. The client may still count `GET /questions?gold=true`.

Flag on: Overview shows the count and the weekly delta. Subjects show gold accuracy beside the count. Accuracy is the mean score of attempts on questions with `is_gold`. No such attempts: null.

Local-only and signed-in users see their own questions. No AI and no credits. Confirming gold stays the existing propose, confirm, and reject flow.

## Current state

`Question` has `is_gold` and `gold_status` (`none|proposed|confirmed|rejected`). No timestamp for the transition. Gap comments `overview-4` and `subjects-3`.

## API contract

Flag on, `GET /dashboard` adds:

```json
{"gold_count": 10, "gold_delta": 2, "gold_accuracy": 0.982}
```

`gold_count` is questions with `is_gold` true. `gold_delta` is that count minus how many had `gold_at` before 7 days ago and are still gold. A question gold then rejected does not count. `gold_accuracy` is null when there are no attempts on gold questions.

`GET /subjects` flag on adds `gold_accuracy` for that subject's gold questions. Null when none.

Flag off: keys absent.

OpenAPI: the fields. No new route.

## Data model

Column `questions.gold_at` text null. Set to `Store::now()` when `is_gold` changes from false to true. Clear to null when `is_gold` becomes false. Do not change it when the row stays gold. Down drops the column.

Backfill: existing `is_gold` true rows get `gold_at` = `created_at` so they count as already gold. Document that the backfill is a lower bound, not the real confirmation time. Delta for the first week after migration can be low. Do not leave them null or the count and the delta disagree.

## Business logic

Confirm is the transition that sets `is_gold`. Use the existing confirm handler. Any other write that sets `is_gold` true must set `gold_at` in the same place. One repository method, not two writers.

## Local-only vs synced behavior

`gold_at` is on the question row. Include it in the question sync payload when the flag is on. Accuracy is computed on read.

## AI and cost impact

None.

## Events and audit

`question.gold_changed` from T-007 still fires on a real transition. This ticket does not add a second event. Payload stays ids only. `gold_at` is not required in the event.

## Security and privacy

Counts and a mean. No stems on the dashboard fields.

## Edge cases

- Proposed but not confirmed: `is_gold` false, `gold_at` null, not counted.
- Same-value confirm: do not move `gold_at`.
- Flag off: column may be written if the repository always sets it. Still omit JSON keys. Prefer writing `gold_at` only when the flag is on so flag-off behavior does not add a hidden timestamp. Backfill runs in the migration regardless.

## Acceptance criteria

1. Given the flag off, when the dashboard loads, then `gold_count` is absent.
2. Given confirm sets `is_gold`, when the row is read, then `gold_at` equals the fake clock.
3. Given reject, then `gold_at` is null and `gold_count` drops by one.
4. Given two gold questions and attempts 1.0 and 0.5, then `gold_accuracy` is 0.75.
5. Given no gold attempts, then `gold_accuracy` is null and `gold_count` is still the question count.

## Test plan

Extend `gold_propose_confirm_reject` in `crates/api/tests/questions_phase3.rs`. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-4)` and `subjects-3`. Flag off keeps the client-side count. Flag on uses the dashboard fields.

## Docs to update

`Docs/LEARNING_ENGINE.md`: `gold_at` is the confirm time, backfill uses `created_at`.

## Out of scope

Changing the gold workflow. The knowledge score formula (T-037).

## Definition of done

- [x] Migration reversible
- [x] Confirm test checks `gold_at`
- [x] Gap comments removed
- [x] Flag `gold_stats` default off

## Open questions

None. Backfill uses `created_at` for rows that are already gold.
