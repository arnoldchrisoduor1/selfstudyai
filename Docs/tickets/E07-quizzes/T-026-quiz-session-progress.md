---
id: T-026
title: Return quiz progress and let a session choose question kinds
epic: E07-quizzes
priority: P0
size: M
phase: 4
status: done
blocked_by: [T-001, T-002, T-004, T-017]
gaps: [quizzes-3, quizzes-4]
screens: [Quizzes]
crates: [core, questions, storage, api]
feature_flag: quiz_sessions
---

## Summary

Open sessions include `answered_count` and the quiz length. Create accepts a kind mix so a quiz can be MCQ, written, or both. There is still one session table.

## User-visible behavior

Flag off: `StudySession` JSON stays as today. `cycle_kinds` still alternates. The in-progress banner keeps the placeholder.

Flag on: the Quizzes banner can show "6 of 10" from the session list. Create stores `kinds`. Generation uses the inference mode from T-017. Cloud charges credits. Template and local do not.

Local-only and signed-in users take quizzes on their own database. A quiz started offline syncs later only if sessions and attempts are already synced. This ticket does not add them to `SYNC_TABLES`.

## Current state

`StudySession` has `burst_size`, `started_at`, `ended_at`, and `scope`. Answered ids are on the burst response, not the list. `POST /sessions` has no kind mix. `BACKEND_GAP(quizzes-3)` and `quizzes-4` are in `QuizzesSection.tsx`.

## API contract

Flag on, session JSON adds:

```json
{"answered_count": 6, "quiz_length": 10, "kinds": {"mcq": true, "written": true}}
```

`quiz_length` is `burst_size`. `answered_count` is the number of attempts for that session.

`POST /sessions` accepts optional `kinds`. At least one of `mcq` or `written` must be true. Omitted means both true. Flag off: ignore `kinds`.

Errors: both false is 400 `invalid`.

List `GET /sessions` includes the new fields when the flag is on. It stays an array. Finished-session pagination is T-028.

No idempotency. No job on create. Generation during the burst uses the existing path.

OpenAPI: the fields.

## Data model

Store `kinds` inside the session `scope` JSON under `kinds` so no migration is required. If scope is already user-controlled JSON, nest them without breaking `source_ids` and `topic_ids`.

`answered_count` is computed, not stored.

## Business logic

Burst assembly in `crates/questions` filters to the selected kinds. If the bank has none of that kind, the burst returns what exists and does not fail the session. `quiz_length` stays the requested size.

`cycle_kinds` still orders mixed quizzes. A single kind does not alternate.

## Local-only vs synced behavior

Same create rules. Cloud mode requires a session and credits when a burst generates. Existing questions of the chosen kind do not call a model.

## AI and cost impact

Unchanged from today's generation. The kind filter does not add a call.

## Events and audit

None.

## Security and privacy

Counts are the caller's session.

## Edge cases

- Zero attempts: `answered_count` 0.
- Flag off list: keys absent.
- Both kinds false: 400, no row.

## Acceptance criteria

1. Given the flag off, when sessions are listed, then objects have no `answered_count`.
2. Given the flag on and three attempts, when the session is fetched, then `answered_count` is 3 and `quiz_length` equals `burst_size`.
3. Given `kinds` MCQ only, when a burst is built from a bank with both kinds, then every served question is MCQ.
4. Given both kinds false, then 400.

## Test plan

API test next to the questions phase-3 session tests. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(quizzes-3)` and `quizzes-4`. The banner uses `answered_count` and `quiz_length`. The type control sends `kinds`. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: session kind mix lives in scope.

## Out of scope

Weak topics, application share, duration (T-027). Recommendation and history (T-028). A second quiz table.

## Definition of done

- [x] Fields documented
- [x] Kind filter test green
- [x] Gap comments removed
- [x] Flag `quiz_sessions` default off

## Open questions

None.
