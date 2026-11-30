---
id: T-011
title: List file imports including tombstoned sources
epic: E02-documents-ingestion
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-001, T-002, T-004]
gaps: [subjects-6]
screens: [Subjects]
crates: [core, storage, api]
feature_flag: import_history
---

## Summary

`GET /sources/imports` is the import history the Subjects screen asks for: file name, subject, status, and time, including deleted files.

## User-visible behavior

Flag off: no route (404). Subjects import history stays on the placeholder.

Flag on: the history lists every source the caller owns, newest `created_at` first, including rows with `deleted_at` set. A deleted file shows status `deleted` and does not reappear in `GET /sources`.

Local-only and signed-in users see only their own rows. Paid cloud AI does not add rows.

## Current state

Sources have `created_at`, `status` (`pending`, `processing`, `ready`, `failed`), `file_name`, and `subject_id`. Tombstones use `deleted_at` from the sync columns. `GET /sources` hides tombstones. There is no import feed. `BACKEND_GAP` for `subjects-6` is on the subjects UI that renders history from the placeholder.

## API contract

`GET /sources/imports?limit&offset`

- Auth: optional, same tenant rule as `GET /sources`.
- Flag off: 404.
- Flag on, 200, T-001 page envelope:

```json
{
  "items": [
    {
      "id": "src_1",
      "file_name": "notes.md",
      "subject_id": "sub_1",
      "subject_name": "Algorithms",
      "status": "ready",
      "created_at": "2026-11-21T12:00:00Z",
      "deleted_at": null
    }
  ],
  "limit": 50,
  "offset": 0,
  "has_more": false
}
```

`status` is the source status, except `deleted` when `deleted_at` is set. `limit` default 50, max 100.

Errors: bad limit 400 `invalid`. No 401.

Idempotency: none. Sync versus job: read only.

Register the path before the `GET /sources/{id}` param route so `imports` is not parsed as an id.

OpenAPI: document the page and the item. Regenerate `api-types.ts`.

## Data model

No new table. Read `sources` left-joined to `subjects` for `subject_name`. Include rows with `deleted_at` not null. No backfill.

If T-010 has added `bytes`, this list does not require them and does not return them.

## Business logic

Order by `created_at` descending, then `id` ascending. Tenant filter matches `GET /sources`. A source that failed ingest stays `failed`, not `deleted`.

## Local-only vs synced behavior

Local-only: `user_id` null. Signed-in: that user. A tombstone created on another device appears after sync pull has applied it. This route does not push.

Paid cloud AI: no charge.

## AI and cost impact

None.

## Events and audit

No event. No IP in the items.

## Security and privacy

Do not return `content_hash`, file path, or another user's subject name.

## Edge cases

- Subject renamed: `subject_name` is the current name.
- Subject tombstoned too: still return the import; `subject_name` may be the last name or `"Deleted subject"` if the subject row is gone. Prefer the join, and if the subject row is missing use `"Deleted subject"`.
- Empty history: `items` empty, `has_more` false.

## Acceptance criteria

1. Given the flag off, when `GET /sources/imports` runs, then the status is 404.
2. Given the flag on and a ready source, when the list runs, then the item has that `file_name`, `subject_name`, and `status` `ready`.
3. Given a source was deleted, when the list runs, then one item has `status` `deleted` and `GET /sources` does not include that id.
4. Given 60 imports, when `limit` is 50, then `has_more` is true.

## Test plan

API integration test: create, delete, list. Assert the page shape. No Playwright.

## Frontend wiring

Subjects import history reads `GET /sources/imports` when `import_history` is on. Remove the `subjects-6` gap comment. Flag off keeps the placeholder.

## Docs to update

`docs/ARCHITECTURE.md`: import history includes tombstones and is not `GET /sources`.

## Out of scope

Bytes, pages, author (T-010). URL imports (T-012). Stage names (T-013).

## Definition of done

- [x] No new table; route documented
- [x] Tests cover tombstoned and paged results
- [x] `subjects-6` gap comment removed
- [x] Flag `import_history` default off

## Open questions

None.
