---
id: T-041
title: Split study time by subject, modality, and hour
epic: E11-analytics
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-002, T-004]
gaps: [analytics-6]
screens: [Analytics]
crates: [core, learning, storage, api]
feature_flag: study_time
---

## Summary

Break `minutes_studied` into subject, modality, and hour of day in `learning_timezone`, and return the peak window. The daily total stays on `daily_activity`.

## User-visible behavior

Flag off: the route is 404. Analytics keeps the cognitive-load placeholder. Daily totals are unchanged.

Flag on: the screen shows hours per subject, the mix of review, quiz, test, and ingest, and the peak two-hour window.

No AI and no credits. This does not wait on the quiz-history ticket. Modalities come from review logs, sessions, tests, and sources that already exist.

## Current state

`DailyActivity.minutes_studied` is one number per day. Nothing groups it. Gap comment `analytics-6`.

## API contract

`GET /analytics/study-time?from&to`

- Flag off: 404.
- Default range: last 30 local days. `from` and `to` are `YYYY-MM-DD`.
- 200:

```json
{
  "total_minutes": 180,
  "by_subject": [{"subject_id": "sub_1", "name": "Algorithms", "minutes": 120}],
  "by_modality": {"review": 80, "quiz": 40, "test": 30, "ingest": 30},
  "by_hour": [0, 0, 0],
  "peak": {"start_hour": 20, "end_hour": 22, "minutes": 60}
}
```

`by_hour` has length 24, index 0 is 00:00–01:00 local. `peak` is the consecutive pair of hours with the largest sum. Ties take the earlier start.

Minutes are not a new timer. Attribute existing signals:

- Each review log: 0.5 minutes (the same 30 seconds as T-021).
- Each finished session that is not `review_due`: its `duration_s / 60`, or 0.5 minutes per attempt if `ended_at` is null and the session has attempts. Prefer `duration_s` when `ended_at` is set.
- Each submitted test: `time_taken_s / 60` when that column exists, else 0.
- Each source that reached `ready`: 0 minutes. Ingest minutes are not measured. `ingest` is the count of sources created in the window times 1 minute, as a stand-in, and the doc says so. Do not invent a timer in the parser.

The four modality numbers are rounded to integers and may not equal `total_minutes` after rounding. `total_minutes` is the sum of the unrounded modality minutes, then rounded. Document the ingest stand-in.

OpenAPI: the route.

## Data model

No new table. No per-event stopwatch is added.

## Business logic

Hour comes from the event timestamp converted to `learning_timezone`. Subject comes from the question, session, test, or source.

## Local-only vs synced behavior

Read-only on the local database.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Aggregates and subject names the user owns.

## Edge cases

- Empty range: zeros and `peak` null.
- Bad dates: 400.
- Flag off: 404.

## Acceptance criteria

1. Given the flag off, when the route runs, then 404.
2. Given two review logs, when the route runs, then `by_modality.review` is 1.
3. Given those logs at 20:30 local, then `by_hour[20]` is 1 and `peak.start_hour` is 20 or 19 depending on the pair. With only hour 20 populated, the best pair is 19–21 or 20–22. The pair that includes 20 and has the max sum wins. The earlier start wins ties, so 19–21 and 20–22 both sum to 1. Earlier start is 19. Assert `start_hour` 19.
4. Given a source created in the window, then `ingest` minutes increase by 1.

## Test plan

API test with `FakeClock` and a fixed timezone. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(analytics-6)`. Charts use `by_subject`, `by_modality`, and `peak`. Flag off keeps the placeholder.

## Docs to update

`Docs/LEARNING_ENGINE.md`: 30 seconds per review, ingest is 1 minute per ready-bound source created in the window, not a measured parse time.

## Out of scope

A real ingest timer. Changing `minutes_studied` on the daily row. The points breakdown.

## Definition of done

- [x] Route documented
- [x] Hour-bucket test green
- [x] Gap comment removed
- [x] Flag `study_time` default off

## Open questions

None. Ingest time is the 1-minute stand-in.
