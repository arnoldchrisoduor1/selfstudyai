---
id: T-040
title: Add achieved retention and daily mastered counts
epic: E11-analytics
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-033]
gaps: [overview-10, reviews-1, quizzes-1, analytics-3]
screens: [Overview, Reviews, Quizzes, Analytics]
crates: [core, learning, api]
feature_flag: retention_series
---

## Summary

Return achieved retention, the delta versus the previous 30 days, and retention by elapsed day against `desired_retention`. Daily activity rows gain `retention` and `cards_mastered`. `accuracy_trend` stays points per answer.

## User-visible behavior

Flag off: daily activity rows stay the current fields. `accuracy_trend` is unchanged. The four screens keep their retention placeholders.

Flag on: Reviews and Analytics show the percent and the monthly delta. Quizzes mastered stat shows the same retention percent beside the T-033 mastered count. Overview's chart can plot `retention` and `cards_mastered`. The points bars stay `points_earned`.

No AI and no credits.

## Current state

`DailyActivity` is id, date, questions, points, minutes, `goal_met`. `accuracy_trend` is points per answer. Gap comments `overview-10`, `reviews-1`, `quizzes-1`, `analytics-3`.

## API contract

`GET /analytics/retention`

- Flag off: 404.
- 200:

```json
{
  "retention": 0.914,
  "retention_delta": 0.021,
  "desired_retention": 0.9,
  "by_elapsed_day": [
    {"elapsed_days": 1, "retention": 0.97},
    {"elapsed_days": 7, "retention": 0.9}
  ]
}
```

`retention` is the share of the latest review per card whose rating was `good` or `easy`, among cards reviewed at least once. No reviews: 0. `retention_delta` is that share minus the same share using only reviews with `created_at` before 30 days ago. `by_elapsed_day` buckets the latest review's `elapsed_days` (1, 3, 7, 14, 30). A bucket with no reviews is omitted.

`GET /daily-activity` flag on adds on each row:

```json
{"retention": 0.9, "cards_mastered": 4}
```

`retention` for a day is the same good-or-easy share for reviews on that local date. No reviews that day: null. `cards_mastered` is how many cards first met the T-033 rule on that local date (they did not meet it the day before, and they did at the end of that day). Flag off: keys absent.

`accuracy_trend` is not renamed and not filled with this series.

OpenAPI: the route and the two daily fields.

## Data model

No new table. Reads `review_logs` and the mastered rule.

## Business logic

Ratings `good` and `easy` count as retained. `again` and `hard` do not. This is achieved retention, not FSRS stability. The doc states they are different numbers that share `review_logs`.

## Local-only vs synced behavior

Read-only. Merged logs change the series after sync.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Aggregates only.

## Edge cases

- No logs: retention 0, delta 0, `by_elapsed_day` empty.
- Day with no reviews: `retention` null, not 0.
- Flag off: 404 and no daily keys.

## Acceptance criteria

1. Given the flag off, when daily activity is fetched, then rows have no `cards_mastered` and the retention route is 404.
2. Given four latest reviews and three are good or easy, then `retention` is 0.75.
3. Given `accuracy_trend`, when retention is added, then `accuracy_trend` values are still points per answer.
4. Given a card that first meets T-033 on a date, then that day's `cards_mastered` includes it once.
5. Given no reviews on a day, then that day's `retention` is null.

## Test plan

Unit test the share and the first-mastered day. No Playwright.

## Frontend wiring

Remove the four gap comments. Do not plot retention into the points bars. The line uses `retention`. The tooltip uses `cards_mastered`. Flag off keeps samples.

## Docs to update

`Docs/LEARNING_ENGINE.md`: achieved retention definition and the statement that `accuracy_trend` is unchanged.

## Out of scope

A second retention formula. Relabeling points.

## Definition of done

- [x] Route documented
- [x] Unit test green
- [x] Gap comments removed
- [x] Flag `retention_series` default off

## Open questions

None. Retained means the latest rating is good or easy.
