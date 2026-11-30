---
id: T-025
title: Preview Again Hard Good Easy intervals and bury a card
epic: E06-reviews-fsrs
priority: P0
size: M
phase: 3
status: done
blocked_by: [T-002, T-004]
gaps: [hint-flashcard-ratings, reviews-8]
screens: [Review session, Reviews]
crates: [core, storage, learning, questions, api]
feature_flag: flashcard_ratings
---

## Summary

Before the learner rates, return the four next intervals. Accept Again, Hard, Good, or Easy as the rating. Bury hides the card until the next local day. Session scope gains `question_ids` so one card can be practiced alone.

## User-visible behavior

Flag off: answer payloads stay `attempt`, `question`, `low_confidence`. Rating still comes from `score_to_rating`. No bury. `question_ids` on create are ignored. Practice on a weak card still starts a topic or subject session.

Flag on: the review session shows four buttons with day counts from the scheduler. The chosen rating is what `schedule()` receives. Bury removes the card from the due queue until tomorrow in `learning_timezone`. Edit card keeps `PATCH /questions/{id}`.

Interval preview uses `FsrsScheduler` as it exists. If T-023 has shipped, that includes stored weights. This ticket does not wait on T-023.

No cloud call and no credits.

## Current state

`ReviewRating` is `again|hard|good|easy`. `score_to_rating` maps the attempt score through `learning_rating_thresholds`. `AnswerResponse` has no intervals and no points. `SessionScope` is `source_ids` and `topic_ids` only. No bury column. `reviews-8` asks for `question_ids`. The hint is the flashcard screen. `PATCH /questions/{id}` already edits.

## API contract

`POST /sessions/{id}/preview`

- Flag off: 404.
- Body: `{ "question_id": "q1" }`.
- 200:

```json
{
  "question_id": "q1",
  "intervals": {"again": 0, "hard": 1, "good": 3, "easy": 7}
}
```

Values are `scheduled_days` rounded to the nearest integer, minimum 0. They are a preview. They do not write `card_states`.

`POST /sessions/{id}/answer` gains optional `rating` (`again|hard|good|easy`) when the flag is on. When present, `schedule()` uses it instead of `score_to_rating`. When absent, today's mapping stays. Flag off: ignore `rating`.

`POST /cards/{question_id}/bury`

- Flag off: 404.
- 200: `{ "question_id": "q1", "buried_until": "2026-11-22T00:00:00Z" }`.
- 404 if the question is not in the tenant.

`POST /sessions` scope accepts `question_ids`. When non-empty, the session draws only those questions. Flag off: the field is ignored and the session uses sources and topics only.

OpenAPI: preview, rating, bury, and scope.

## Data model

New column `card_states.buried_until` text null. Down drops it. Due queue excludes rows where `buried_until` is not null and `buried_until > now`.

`question_ids` live in the session `scope` JSON. No new session column.

## Business logic

Preview calls `Scheduler::schedule` four times from the current card state and discards the writes. Use `Store::clock()`.

Bury sets `buried_until` to the next local midnight in `LearningSettings.timezone`, stored as UTC RFC3339. Timezone parse failure: next UTC midnight.

Answering a buried card is allowed if the client has the id. Bury does not delete the card.

`question_ids` that are not in the subject: 400 `invalid`.

## Local-only vs synced behavior

Bury is a column on `card_states`. Card states are not authoritative in sync. They are recomputed from `review_logs`. Bury would be lost on recompute. Persist bury on a small table `card_buries` (`user_id`, `question_id`, `buried_until`) that is not derived from logs, and have the due query honor it. Do not put bury only on `card_states`. Primary key `(user_id, question_id)`. Local-only uses `user_id` null with a sentinel `""` if the column is not null. Match the tenant helper already used for user-scoped rows. Down drops `card_buries`.

`question_ids` on a session sync with the session row if sessions are synced. If they are not in `SYNC_TABLES`, they stay on the device that created the session. Do not add sessions to the sync list in this ticket.

## AI and cost impact

None.

## Events and audit

No new event. Answer still emits `question.answered` only under the T-007 rules.

## Security and privacy

Preview and bury check the tenant. Intervals are numbers.

## Edge cases

- Preview for a question outside the session: 404.
- Bury twice: 200, timestamp moves to the next midnight from now.
- Flag off answer with `rating`: ignored, score mapping used.
- Empty `question_ids`: treat as absent.

## Acceptance criteria

1. Given the flag off, when preview or bury is called, then 404 and a session create with `question_ids` still includes the whole topic.
2. Given the flag on, when preview runs, then the four keys are present and `card_states.due` is unchanged.
3. Given `rating` `again`, when answer runs, then the stored review rating is again even if the score would have mapped to good.
4. Given bury, when the due queue runs before `buried_until`, then the question is absent.
5. Given one `question_id`, when the session bursts, then only that question is served.

## Test plan

API test with `FakeClock`. Assert the due queue skips the buried id and includes it after the clock passes `buried_until`. No Playwright.

## Frontend wiring

Flashcard session shows the four intervals from preview before enabling the buttons, then posts `rating`. Bury calls the bury route. Edit stays `PATCH /questions/{id}`. Reviews Practice on one card sends `question_ids`. Remove the `reviews-8` gap comment. The hint has no `BACKEND_GAP` comment. Flag off keeps the current answer buttons.

## Docs to update

`Docs/LEARNING_ENGINE.md`: explicit rating overrides `score_to_rating`, bury table, preview does not write.

## Out of scope

Points on `AnswerResponse`. Changing the points formula. A new editor.

## Definition of done

- [x] `card_buries` migration reversible
- [x] Routes documented
- [x] Bury and single-card tests green
- [x] `reviews-8` gap comment removed
- [x] Flag `flashcard_ratings` default off

## Open questions

None.
