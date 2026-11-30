---
id: T-035
title: Return subject progress, a resume target, and weak topics
epic: E09-curriculum
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-015, T-033, T-034]
gaps: [overview-5, overview-6, overview-12]
screens: [Overview]
crates: [core, learning, api]
feature_flag: curriculum
---

## Summary

Dashboard `weakest_topics` is filled, so Practice has a topic id. A subject progress payload supplies the Continue card. Resume returns the session scope for the current chapter.

## User-visible behavior

Flag off: `weakest_topics` stays `[]`. Continue and Resume stay on placeholders. `POST /sessions` already accepts `topic_ids`. This ticket gives the client an id to send.

Flag on: Continue shows category, chapter title, completion, card ratio, note count, and `last_studied_at`. Resume returns `{ "subject_id", "topic_ids" }` for that chapter. Practice on a weak row uses that row's id.

No AI and no credits.

## Current state

`build_dashboard` in `crates/api/src/learning_services.rs` sets `weakest_topics: []`. `MasteryRow` already has `label`, `kind`, `recent_accuracy`, and `due_count`. `overview-12` is still open because the array is empty, even though `POST /sessions` can take `topic_ids`. Gap comments `overview-5`, `overview-6`, `overview-12`.

## API contract

Flag on, `GET /dashboard` fills `weakest_topics` with up to five `MasteryRow` values. `id` is the topic id. `kind` is `topic`. `label` is the title. `recent_accuracy` is the mean attempt score on that topic in 30 days, or 0. `due_count` is due cards on that topic. Order by `recent_accuracy` ascending, then `due_count` descending. Topics with no cards are omitted.

`GET /subjects/{id}/progress`

- Flag off: 404.
- 200:

```json
{
  "subject_id": "sub_1",
  "category": "computer_science",
  "chapter_id": "top_1",
  "chapter_title": "Quorum",
  "completion_pct": 40,
  "mastered_count": 4,
  "card_count": 10,
  "note_count": 3,
  "last_studied_at": "2026-11-21T12:00:00Z"
}
```

`chapter_id` is the first topic in syllabus order whose `mastery_pct` is under 80. If every topic is at least 80, use the last topic. `completion_pct` is the subject `mastery_pct` from T-033. `note_count` is sources that are not tombstoned. `last_studied_at` is the latest attempt or review log time in the subject, or null. `category` is null when T-015's field is null.

`GET /subjects/{id}/resume`

- Flag off: 404.
- 200: `{ "subject_id": "sub_1", "topic_ids": ["top_1"] }` using the same chapter. The client POSTs `POST /sessions` with those topic ids. This ticket does not create the session.

OpenAPI: the two routes and the dashboard change.

## Data model

No new table.

## Business logic

`weakest_topics` replaces the hard-coded empty vector only when the flag is on. Flag off keeps `[]`.

## Local-only vs synced behavior

Read-only. After sync, the chapter can move because mastery was recomputed.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Tenant subject. Titles are the user's.

## Edge cases

- No topics: progress `chapter_id` null, resume `topic_ids` empty.
- No attempts: `last_studied_at` null, weak topics still return if cards exist, with `recent_accuracy` 0.
- Flag off: routes 404, `weakest_topics` [].

## Acceptance criteria

1. Given the flag off, when the dashboard loads, then `weakest_topics` is `[]` and progress is 404.
2. Given two topics and the first is below 80% mastered, when progress runs, then `chapter_id` is the first.
3. Given resume, when it returns, then `topic_ids` equals that chapter id.
4. Given a topic with accuracy 0.2 and another with 0.9, when the dashboard loads, then the first weak row is the 0.2 topic.
5. Given that id, when `POST /sessions` is called with it, then the scope contains it. This proves the existing create path, not a new one.

## Test plan

API test that dashboard weak rows are ordered and resume matches progress. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-5)`, `overview-6`, and `overview-12`. Continue reads progress. Resume navigates into a session created with the resume topic ids. Practice sends the weak row id. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: progress, resume, and the weak-topic sort.

## Out of scope

Creating the session inside resume. Add-chapter. Knowledge score.

## Definition of done

- [x] Routes documented
- [x] Dashboard no longer hard-codes an empty list when the flag is on
- [x] Gap comments removed
- [x] Flag `curriculum` default off

## Open questions

None. The current chapter is the first module under 80% mastery.
