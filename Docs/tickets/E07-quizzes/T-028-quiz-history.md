---
id: T-028
title: List finished quizzes and recommend the next one
epic: E07-quizzes
priority: P0
size: M
phase: 4
status: done
blocked_by: [T-001, T-002, T-004, T-017, T-026, T-035]
gaps: [quizzes-7, quizzes-8]
screens: [Quizzes]
crates: [core, storage, learning, api]
feature_flag: quiz_sessions
---

## Summary

Finished sessions are listable with score, duration, and concept, with pass and retry filters and T-001 pagination. Retake creates a new session with the same scope. A recommendation payload supplies the recommended card.

## User-visible behavior

Flag off: `GET /sessions` stays the current open-session list. No recommendation route.

Flag on: Quizzes recent results use `GET /sessions?status=finished`. The recommended card uses `GET /sessions/recommendation?subject_id=`. Retake POSTs a new session. Pass is score >= 0.7. That threshold is `QUIZ_PASS_SCORE` in `crates/learning`. It is not the final-test `pass_mark`.

Cloud generation on retake follows T-017. Listing does not call a model.

## Current state

Attempts are not listed as quizzes. `GET /sessions` is open sessions per subject. No score on the session. `BACKEND_GAP(quizzes-7)` and `BACKEND_GAP(quizzes-8)` are in `QuizzesSection.tsx`.

## API contract

`GET /sessions?status=finished&pass=true&limit&offset`

- Flag off: ignore `status` and keep today's list, so existing clients do not break.
- Flag on and `status=finished`: T-001 page of

```json
{
  "id": "ses_1",
  "subject_id": "sub_1",
  "concept": "Quorum",
  "score": 0.8,
  "passed": true,
  "duration_s": 420,
  "ended_at": "2026-11-21T12:00:00Z"
}
```

`pass=true` keeps `passed` true. `pass=false` keeps failures. Omitted returns both. `concept` is the first topic title in scope, or the subject name.

`score` is the mean attempt score for the session. No attempts: `score` null, `passed` false, and `pass=true` excludes it.

`duration_s` is `ended_at - started_at` in seconds. Open sessions are not in this list.

`POST /sessions/{id}/retake`

- Flag off: 404.
- 201: a new session id with the same scope, kinds, and burst size. Does not copy attempts.

`GET /sessions/recommendation?subject_id=`

- Flag off: 404.
- 200:

```json
{
  "subject_id": "sub_1",
  "category": "computer_science",
  "due_at": "2026-11-22T00:00:00Z",
  "last_score": 0.4,
  "weak_topic_ids": ["top_1"]
}
```

`category` comes from T-015. If that flag is off or the field is null, `category` is null. `due_at` is the earliest due card in the subject, or null. `last_score` is the latest finished session score, or null. `weak_topic_ids` come from T-035, capped at 5.

Register `recommendation` and `retake` so they are not parsed as ids.

OpenAPI: the page and both routes.

## Data model

No new table. Score and duration are computed from attempts and timestamps. `ended_at` is already on `StudySession`.

Mark a session finished when `ended_at` is set. If the product never sets `ended_at` today, set it when `answered_count` reaches `burst_size`. Do that only when `quiz_sessions` is on.

## Business logic

Retake does not start generation by itself. The client requests a burst as it does for any new session.

Pass threshold 0.7 is only for this list. Final tests keep `pass_mark`.

## Local-only vs synced behavior

History is local to the database. Cloud retake that generates questions spends credits. The list does not.

## AI and cost impact

None on the list or recommendation. Retake generation uses the existing cost path.

## Events and audit

None.

## Security and privacy

Subject must be in the tenant. Recommendation does not include stems.

## Edge cases

- No finished sessions: empty page, recommendation `last_score` null.
- Retake of an open session: 201 anyway, same scope.
- `status=open` when the flag is on: today's open list, not the page envelope, so the current caller keeps an array. Document that split.

## Acceptance criteria

1. Given the flag off, when `GET /sessions` runs, then the body is the current array.
2. Given a finished session with mean score 0.8, when `status=finished&pass=true`, then the item is present with `passed` true.
3. Given mean score 0.5, when `pass=true`, then it is absent.
4. Given retake, when it returns, then the new id differs and the scope matches.
5. Given T-035 returned one weak topic, when recommendation runs, then `weak_topic_ids` contains it.

## Test plan

API test: finish a session by writing attempts, list, filter, retake. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(quizzes-7)` and `BACKEND_GAP(quizzes-8)`. Recent results use the page. Retake calls the route. The recommended card uses the recommendation payload. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: quiz pass is 0.7 for the history filter only.

## Out of scope

Readiness and exam countdown (T-030). Points on the answer payload. Skip and report.

## Definition of done

- [x] Routes documented
- [x] Filter and retake tests green
- [x] Gap comments removed
- [x] Flag `quiz_sessions` default off

## Open questions

None. Pass threshold is 0.7 for this list.
