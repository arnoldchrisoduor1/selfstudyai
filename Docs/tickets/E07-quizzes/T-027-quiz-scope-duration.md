---
id: T-027
title: Add per-quiz weak scope, application share, and duration
epic: E07-quizzes
priority: P0
size: M
phase: 4
status: done
blocked_by: [T-002, T-004, T-026, T-035]
gaps: [quizzes-5, quizzes-6]
screens: [Quizzes]
crates: [core, questions, api]
feature_flag: quiz_sessions
---

## Summary

A quiz can target weak topics and set an application share without writing the global `QuestionSettings` mix. It can store an estimated duration.

## User-visible behavior

Flag off: create ignores the new fields. The global cognitive mix stays the one in question settings. Placeholders remain.

Flag on: the Quizzes form sends weak topic ids and an application percent from 0 to 50. That mix applies only to this session. Duration is a label in minutes, optional, and does not start a timer. A time limit that expires a quiz is out of scope. Final tests keep their own timer.

Weak topic ids come from the client. The recommended card that fills them is T-028, using C22. This ticket accepts the ids and, when `weak_only` is true and the id list is empty, fills them from `weakest_topics` once T-035 has data. If that list is empty, the session is the whole subject.

## Current state

`SessionScope` is sources and topics. Cognitive mix is global. No duration on `StudySession`. `BACKEND_GAP(quizzes-5)` and `BACKEND_GAP(quizzes-6)` are in `QuizzesSection.tsx`.

## API contract

`POST /sessions` flag on accepts:

```json
{
  "weak_only": true,
  "topic_ids": ["top_1"],
  "application_pct": 30,
  "estimated_minutes": 12
}
```

`application_pct` is 0..=50. It is the share of questions with cognitive level `apply` or `analyze`. The rest are `recall` or `understand`. Omitted: use the global mix for this burst only, still without writing question settings.

`estimated_minutes` is 1..=180 or omitted. It is stored and returned. It does not auto-submit.

`weak_only` true with empty `topic_ids`: server sets `topic_ids` from dashboard `weakest_topics` for that subject (T-035). Flag off: ignore these keys.

400 if `application_pct` is outside 0..=50 or minutes are outside 1..=180.

Session JSON includes `application_pct`, `estimated_minutes`, and `weak_only` when the flag is on.

OpenAPI: the fields.

## Data model

Store the three values in the session scope JSON next to T-026's `kinds`. No new table.

## Business logic

Burst assembly uses the session mix instead of `QuestionSettings` when `application_pct` is present. It does not PATCH question settings.

`estimated_minutes` is not converted into `burst_size`. The client sets both. If the client omits minutes, the server may leave it null. Do not overwrite `burst_size`.

## Local-only vs synced behavior

Same rules. Generation credits follow T-017. The scope JSON is part of the session row.

## AI and cost impact

The mix changes which questions are asked. It does not add a call by itself. Generating a missing kind still uses the existing generator.

## Events and audit

None.

## Security and privacy

Topic ids must belong to the subject. Otherwise 400.

## Edge cases

- `weak_only` true and no weak topics: session scope topics stay empty and the burst uses the subject, same as today.
- Flag off: global mix unchanged.
- `application_pct` 0: no apply or analyze in the burst when the bank has recall items.

## Acceptance criteria

1. Given the flag off, when create sends `application_pct` 50, then question settings are unchanged and the session JSON has no `application_pct`.
2. Given the flag on and `application_pct` 0, when the burst is built, then no item has cognitive level `apply` or `analyze` if a recall item exists.
3. Given `application_pct` 80, then 400.
4. Given `weak_only` true and two weak topic ids from T-035, when create omits topic ids, then the stored scope contains those ids.
5. Given `estimated_minutes` 12, when the session is fetched, then the field is 12.

## Test plan

Questions crate test for the mix filter. API test that global question settings do not change. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(quizzes-5)` and `BACKEND_GAP(quizzes-6)`. The slider sends `application_pct`. The duration field sends `estimated_minutes`. Weak topics send `weak_only`. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: per-session mix does not write `QuestionSettings`.

## Out of scope

A quiz timer. Recommendation copy (T-028). Global mix editor.

## Definition of done

- [x] Fields documented
- [x] Mix test green
- [x] Gap comments removed
- [x] Flag `quiz_sessions` default off

## Open questions

None. Duration does not expire the session.
