---
id: T-044
title: Download the review deck as JSON
epic: E12-exports
priority: P2
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-006]
gaps: [reviews-5]
screens: [Reviews, Syllabus]
crates: [core, storage, api]
feature_flag: deck_export
---

## Summary

`GET /exports/deck` downloads question, card state, due, and stability for the caller's cards. Format is JSON. Anki is not a requirement.

## User-visible behavior

Flag off: the route is 404. Reviews "Export deck" and syllabus "Export cards" stay placeholders. `GET /export` still returns subjects, settings, and profiles.

Flag on: both buttons download the same JSON file. Local-only and signed-in users download the rows on the API they called.

No AI and no credits.

## Current state

`GET /export` in `crates/api/src/routes/export.rs` returns subjects, settings, and profiles. Gap comment `reviews-5`.

## API contract

`GET /exports/deck?subject_id=`

- Flag off: 404.
- Auth: optional, same as `GET /export`.
- 200 `application/json` attachment `deck.json`.

```json
{
  "exported_at": "2026-11-21T12:00:00Z",
  "subject_id": null,
  "cards": [
    {
      "question_id": "q1",
      "stem": "What is a quorum?",
      "state": "review",
      "due": "2026-11-22T00:00:00Z",
      "stability": 21.0
    }
  ]
}
```

`subject_id` query limits the cards. Omitted: all cards in the tenant. Questions with no card state are included with `state` null, `due` null, and `stability` null.

Do not include `model_answer`, `correct_option`, API keys, or IP.

When `audit_log` is on, write action `export` the same way `GET /export` does. Flag off for audit: skip the row, still return the file.

OpenAPI: the route. Leave `GET /export` as it is.

## Data model

No new table.

## Business logic

`exported_at` is `Store::now()`. Order cards by `question_id`.

## Local-only vs synced behavior

The file matches the database being read. It is not pushed back through sync.

## AI and cost impact

None.

## Events and audit

Audit action `export` when that flag is on. No IP in the file or the audit response path. The audit row may store IP server-side per T-006.

## Security and privacy

Tenant filter. Stems are the user's questions. Omit answers.

## Edge cases

- No cards: `cards` empty, still 200.
- Unknown subject: 404.
- Flag off: 404, and `GET /export` unchanged.

## Acceptance criteria

1. Given the flag off, when the deck route runs, then 404.
2. Given one card state, when the deck route runs, then that question id, state, due, and stability are in the file.
3. Given the file, then it has no `correct_option` and no `ip` key.
4. Given `subject_id` for an empty subject, then `cards` is empty.
5. Given `GET /export`, then its body is still subjects, settings, and profiles.

## Test plan

API test next to the export test in `crates/api/tests/crud.rs`. No Playwright.

## Frontend wiring

Remove the `reviews-5` gap comment. Reviews and syllabus call this route and save the blob. Flag off keeps the placeholder buttons.

## Docs to update

`docs/ARCHITECTURE.md`: deck JSON shape. Anki is not produced.

## Out of scope

Anki packages, media, `GET /export` changes, and the analytics report (T-045).

## Definition of done

- [x] Route documented
- [x] Test green
- [x] Gap comment removed
- [x] Flag `deck_export` default off

## Open questions

None. The file is JSON.
