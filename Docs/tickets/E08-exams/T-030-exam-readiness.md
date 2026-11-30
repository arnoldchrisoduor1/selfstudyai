---
id: T-030
title: Return the next exam date and a readiness percent
epic: E08-exams
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-029, T-033]
gaps: [overview-9, quizzes-2, final-tests-2]
screens: [Overview, Quizzes, Final tests]
crates: [core, learning, api]
feature_flag: exam_plan
---

## Summary

`GET /tests/upcoming` returns the next exam date, a countdown in days, readiness percent, band, monthly delta, and the target. The same payload feeds Overview, the Quizzes chip, and Final tests.

## User-visible behavior

Flag off: the route is 404. Those three placeholders stay.

Flag on: the screens show one readiness number computed from recent attempts and the mastered ratio from T-033. It is not a submitted test score. Target is the subject `desired_retention` times 100, rounded.

Local-only and signed-in users see readiness for their own rows. No AI and no credits.

## Current state

`recent_tests` are past attempts. `Goal` has no route. Dashboard does not have readiness. Gap comments `overview-9`, `quizzes-2`, `final-tests-2`.

## API contract

`GET /tests/upcoming?subject_id=`

- `subject_id` optional. Omitted: the subject with the soonest `exam_on` that is today or later. If none, the soonest date even if it is past. If no subject has a date, 200 with nulls.
- Flag off: 404.
- 200:

```json
{
  "subject_id": "sub_1",
  "exam_on": "2026-11-29",
  "days_until": 8,
  "readiness": 88,
  "readiness_delta": 2,
  "band": "strong",
  "target": 90
}
```

`days_until` is local-date difference in `learning_timezone`. Past dates are negative.

`readiness` is an integer 0..=100. Formula, default, documented in `Docs/LEARNING_ENGINE.md`:

- `attempt_pct` = mean attempt score in the last 30 days for that subject, times 100. No attempts: omit this term.
- `mastery_pct` = T-033 mastered count divided by card count, times 100. No cards: omit this term.
- If both exist, `readiness` = round(0.5 * attempt_pct + 0.5 * mastery_pct).
- If one exists, use that one.
- If neither exists, `readiness` is 0.

`readiness_delta` is `readiness` minus the same formula computed as of 30 days ago (attempts with `created_at` before that instant, mastery from review logs and attempts before that instant using the T-033 rule). No history: delta 0.

`band`: `building` if readiness < 60, `stable` if < 80, `strong` if >= 80.

`target` is round(`desired_retention` * 100).

No pagination. No job.

OpenAPI: the route.

## Data model

No new table. Reads `subjects.exam_on`, attempts, and the T-033 counts.

## Business logic

Do not use `FinalTest.score`. A high submitted test does not raise readiness except through the attempts that test already wrote.

## Local-only vs synced behavior

Computed on read. After sync, merged attempts change the number.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Tenant subject only. No per-question text.

## Edge cases

- No `exam_on`: 200, `exam_on` null, `days_until` null, readiness still computed when `subject_id` is set. Without `subject_id` and without any date: `subject_id` null and readiness 0.
- Flag off: 404.

## Acceptance criteria

1. Given the flag off, when the route runs, then 404.
2. Given `exam_on` eight days ahead and the fake clock, when the route runs, then `days_until` is 8.
3. Given attempt mean 0.8 and mastery 0.96 over the last 30 days, when the route runs, then `readiness` is 88.
4. Given no attempts and no cards, then `readiness` is 0 and `band` is `building`.
5. Given a submitted test score of 1 and no attempts in 30 days and no cards, then `readiness` is 0.

## Test plan

API test with `FakeClock`, one subject, and scripted attempts. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-9)`, `quizzes-2`, and `final-tests-2`. All three call this route. Flag off keeps placeholders.

## Docs to update

`Docs/LEARNING_ENGINE.md`: the readiness formula and the bands.

## Out of scope

Changing `pass_mark`. Syllabus coverage counts (T-034). Test list columns (T-031).

## Definition of done

- [x] Route documented
- [x] Formula test green
- [x] Gap comments removed
- [x] Flag `exam_plan` default off

## Open questions

None. The 50/50 split above is the formula to implement.
