---
id: T-021
title: Add review load, subject due counts, and deck stability
epic: E06-reviews-fsrs
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-001, T-002, T-004]
gaps: [overview-2, overview-8, overview-13, subjects-2, subjects-5, reviews-2, reviews-4]
screens: [Overview, Subjects, Reviews]
crates: [core, storage, learning, api]
feature_flag: review_load
---

## Summary

One read model over `card_states` returns estimated minutes, due and overdue counts by subject, `subjects_due`, `due_count` on each subject, and mean stability for the whole deck. Due items include `subject_id`.

## User-visible behavior

Flag off: `GET /due-queue` and `GET /dashboard` stay as they are. `due_today` is a count. Due items have no `subject_id`. Placeholders remain.

Flag on: Overview, Subjects, and Reviews show minutes from the server, subject queues, and the deck's mean stability. Estimated minutes use 30 seconds per due card. That constant is `REVIEW_SECONDS_PER_CARD` in `crates/learning`.

Forecast days and the next-batch card are T-022. This ticket does not project future days.

Local-only and signed-in users read the `card_states` on the API they call. No AI and no credits.

## Current state

`DueQueueItem` is `question_id`, card state, and `overdue_days`. `GET /due-queue?subject_id=` filters in the API by joining the question. `CardStateRepository::list_all` has no HTTP route. Dashboard `due_today` is one number. `build_dashboard` does not return minutes or `subjects_due`.

Gap comments: `overview-2`, `overview-8`, `overview-13` in `OverviewSection.tsx`. `subjects-2` and `subjects-5` on the subjects section. `reviews-2` and `reviews-4` on the reviews section.

## API contract

`GET /due-queue`

Flag on, each item adds `subject_id`, `subject_name`, and `question_title`. The response object, when the flag is on, becomes:

```json
{
  "items": [],
  "estimated_review_minutes": 14,
  "mean_stability_days": 18.4,
  "subjects_due": 2
}
```

Flag off: the body stays the current JSON array. Do not switch the flag-off shape.

`estimated_review_minutes` is `ceil(due_count * 30 / 60)`. `mean_stability_days` is the mean `stability` of all card states for the tenant, not only due cards. Empty deck: 0. `subjects_due` is the count of distinct `subject_id` values among due items.

`GET /subjects` flag on adds `due_count` on each subject (due cards now, not a forecast). Flag off: key absent.

`GET /dashboard` flag on adds `estimated_review_minutes` and `subjects_due` using the same numbers. Flag off: keys absent.

`GET /due-queue/by-subject` is not added. Clients group `items` by `subject_id`.

Auth: unchanged, optional tenant. No pagination in this ticket. The due queue is the full due set. If that set can be large, cap the item array at 500 and set no `has_more` in this ticket. Document the cap. Counts (`subjects_due`, minutes, mean stability) use the full set, not the capped array. If the cap hides items, minutes still reflect the full due count.

No idempotency. No job.

OpenAPI: the flag-on object and the extra dashboard and subject fields.

## Data model

No new table. Read `card_states` joined to questions and subjects. `list_all` is the deck query for mean stability.

## Business logic

Due means `due <= now` from the scheduler clock, same as today. Overdue is the existing `overdue_days`. Grouping uses the question's subject.

Mean stability ignores cards with no `card_states` row.

`due_count` on a subject is 0 when none are due, not null, when the flag is on.

## Local-only vs synced behavior

Reads the local database. After sync, card state is still recomputed from `review_logs`, so these numbers follow that recompute. Weights are not involved.

## AI and cost impact

None.

## Events and audit

None. No IP.

## Security and privacy

Tenant filter. `question_title` is the stem truncated to 120 characters.

## Edge cases

- No card states: minutes 0, mean 0, `subjects_due` 0, items empty.
- Subject filter query `subject_id` still limits `items`. `mean_stability_days` stays the whole deck. `estimated_review_minutes` and `subjects_due` follow the filtered items when `subject_id` is set, so a subject screen shows that subject only. Dashboard calls the route with no filter.
- Flag off: array shape preserved so `api-client.ts` does not break before it branches.

## Acceptance criteria

1. Given the flag off, when `GET /due-queue` runs, then the body is a JSON array and items have no `subject_id`.
2. Given two due cards in one subject and the flag on, when the queue runs, then `subjects_due` is 1, `estimated_review_minutes` is 1, and each item has that `subject_id`.
3. Given those cards, when `GET /subjects` runs, then that subject has `due_count` 2.
4. Given card stabilities 10 and 20 and none due, when the queue runs, then `mean_stability_days` is 15 and minutes are 0.
5. Given the flag on, when `GET /dashboard` runs, then `estimated_review_minutes` matches the unfiltered queue.

## Test plan

API test with two subjects and `FakeClock`. No Playwright.

## Frontend wiring

Remove the gap comments listed above. Overview minutes and the greeting subject count use the dashboard fields. Subject sort uses `due_count`. Reviews hero minutes and mean stability use the queue object. Flag off keeps placeholders. `api-client.ts` accepts either an array or the object while the flag can be off.

## Docs to update

`docs/ARCHITECTURE.md` and `Docs/LEARNING_ENGINE.md`: 30 seconds per due card, mean stability is the whole deck.

## Out of scope

7-day forecast and retention-target projection (T-022). Next batch (T-022). Mastered definition (C22). FSRS weights (T-023).

## Definition of done

- [x] No migration
- [x] Flag-on and flag-off shapes documented
- [x] Tests green
- [x] Listed gap comments removed
- [x] Flag `review_load` default off

## Open questions

None. The seconds-per-card constant is 30.
