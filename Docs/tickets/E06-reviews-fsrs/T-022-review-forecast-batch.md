---
id: T-022
title: Add a 7-day forecast, retention projection, and next batch
epic: E06-reviews-fsrs
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-002, T-004, T-021]
gaps: [overview-7, reviews-3, settings-1]
screens: [Overview, Reviews, Settings]
crates: [core, learning, api]
feature_flag: review_load
---

## Summary

Add the 7-day due forecast in the learner's timezone, the projected daily load at a proposed `desired_retention`, and the next review batch.

## User-visible behavior

Flag off: no new routes (404). Overview batch card, Reviews forecast, and the settings volume note stay on placeholders.

Flag on: those three use the new reads. Minutes on the batch use the same 30 seconds per card as T-021. The points multiplier is the streak bonus from `PointsConfig` when a streak is active, otherwise 1. It does not invent a new multiplier.

No AI and no credits. Local-only and signed-in users forecast the deck on the API they call.

## Current state

`GET /due-queue` returns cards already due, not future days. Settings volume copy is `BACKEND_GAP(settings-1)` in `StudyFsrsPanel.tsx`. Overview next batch is `BACKEND_GAP(overview-7)`. Reviews forecast is `reviews-3`.

`learning_timezone` is the timezone on `LearningSettings`.

## API contract

`GET /due-queue/forecast?days=7`

- Flag off: 404.
- 200:

```json
{
  "timezone": "Africa/Nairobi",
  "days": [
    {"date": "2026-11-21", "count": 12},
    {"date": "2026-11-22", "count": 4}
  ]
}
```

`days` query default 7, max 7. Dates are local dates in `LearningSettings.timezone`. Count is cards whose `due` falls on that local date, plus today's overdue pile on the first date only (cards with `due <= start of today` count on today, not on every day).

`GET /due-queue/projection?desired_retention=0.9`

- Flag off: 404.
- 200: `{ "desired_retention": 0.9, "projected_daily_cards": 28 }`.
- 400 if the value is outside 0.7..=0.99.
- Projection is the mean of the 7-day forecast counts, scaled by `current_desired_retention / requested`. If current is 0, return the unscaled mean. Round to the nearest integer. This is a linear stand-in, not a reschedule of every card. Document that in `Docs/LEARNING_ENGINE.md`.

`GET /due-queue/next-batch`

- Flag off: 404.
- 200:

```json
{
  "title": "Algorithms",
  "reason": "overdue",
  "question_ids": ["q1", "q2"],
  "estimated_minutes": 1,
  "points_multiplier": 1
}
```

The batch is the due cards of the subject with the largest overdue count, then the largest due count. Cap `question_ids` at 20. `title` is the subject name. `reason` is `overdue` if any of those cards are overdue, otherwise `due`. Empty queue: 200 with `question_ids` `[]`, `title` null, `reason` null, minutes 0, multiplier 1.

`points_multiplier` is `PointsConfig` streak bonus when `StreakInfo.current >= 1` and the config's streak bonus is the value already applied on answers. Read it from settings. Do not add a new bonus.

No pagination. No idempotency. No job.

OpenAPI: the three routes.

## Data model

No new table. Uses `card_states` and settings.

## Business logic

Timezone conversion uses the settings timezone. Invalid timezone strings already fail settings normalize. If a stored timezone fails to parse, use `UTC` for the forecast and return that string.

Projection does not write `desired_retention`.

## Local-only vs synced behavior

Read-only. After sync, forecasts follow recomputed card states.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Question ids are the caller's. No stems required on the batch payload.

## Edge cases

- All cards due next week, none today: first day 0 if none fall on today. Overdue does not get copied onto later days.
- `days=0`: 400.
- Flag off: 404 on all three.

## Acceptance criteria

1. Given the flag off, when forecast is called, then 404.
2. Given three cards due on the local tomorrow and the flag on, when forecast runs, then that date's count is 3 and today is 0.
3. Given one overdue card, when forecast runs, then it counts on today only.
4. Given two subjects and subject A has more overdue cards, when next-batch runs, then `title` is A and `reason` is `overdue`.
5. Given `desired_retention` 0.5, when projection runs, then 400.

## Test plan

API test with `FakeClock` and a fixed timezone. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-7)`, `BACKEND_GAP(settings-1)`, and the `reviews-3` comment. Overview batch card uses next-batch. Settings volume note uses `projected_daily_cards` for the retention currently selected in the form (call projection, do not save). Reviews chart uses `days`. Flag off keeps placeholders.

## Docs to update

`Docs/LEARNING_ENGINE.md`: forecast bucketing and the linear projection formula.

## Out of scope

Changing scheduler weights. Writing retention. The mastered rule.

## Definition of done

- [x] Three routes documented
- [x] Tests green
- [x] Gap comments removed
- [x] Flag `review_load` default off

## Open questions

None. Projection is the linear ratio in this ticket, not a full reschedule.
