---
id: T-015
title: Add subject category, level, and archived
epic: E02-documents-ingestion
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-002, T-004]
gaps: [subjects-4]
screens: [Subjects]
crates: [core, storage, api]
feature_flag: subject_taxonomy
---

## Summary

`Subject` gains `category`, `level`, and `archived` so the Subjects tabs can filter without a placeholder.

## User-visible behavior

Flag off: `GET /subjects`, create, and patch stay `id`, `name`, `description`, timestamps.

Flag on: create and patch accept the three fields. List returns them. Archived subjects are omitted unless `include_archived=true`. Tab counts can be computed from the list.

Overview "Continue studying" does not get a chapter here. It only gets `category` on the subject. C22 fills the rest.

Local-only and signed-in users edit subjects the same way. No AI and no credits.

## Current state

`Subject` and `NewSubject` in `crates/core/src/lib.rs` are name and description only. No patch-category path. `BACKEND_GAP(subjects-4)` is on the subjects section.

## API contract

Flag on, subject JSON adds:

```json
{
  "category": "computer_science",
  "level": "intermediate",
  "archived": false
}
```

`POST /subjects` and `PATCH /subjects/{id}` accept those fields. `category` and `level` are trimmed strings, 1..=64 characters, or null. `archived` is a boolean, default false.

`GET /subjects?include_archived=true` includes archived rows. Default is false when the flag is on. Flag off: the query is ignored and archived does not exist.

Errors: empty `category` when the key is present is 400 `invalid`. Unknown subject 404.

No pagination change. No idempotency. No job.

OpenAPI: fields and the query.

## Data model

New migration on `subjects`:

| column | notes |
|---|---|
| category | text, null |
| level | text, null |
| archived | integer 0/1, not null default 0 |

Backfill null, 0. Down drops the columns. No new index required. A filter by category can scan the user's subjects; counts are small.

Sync: include the columns on the subject payload when the flag is on so another device sees them after pull. Flag off: sync payload stays as today.

## Business logic

Archive does not delete and does not tombstone. Sessions, sources, and tests for an archived subject remain. `GET /subjects` default hides them.

`normalized` on `NewSubject` accepts the new fields. Existing callers that omit them get null, null, false.

## Local-only vs synced behavior

Same fields in both modes. Paid cloud AI: no effect.

## AI and cost impact

None.

## Events and audit

No event. No IP.

## Security and privacy

Category and level are user-entered labels, not an enum, so the client can show the design's disciplines without a server whitelist. Trim and length-check only. Do not interpret them as authorization.

## Edge cases

- Patch archived true then `GET /subjects`: row hidden.
- Patch category to null: clears it.
- Flag off create: columns stay default even if a client sends the keys. Ignore unknown fields or accept and drop them. Prefer ignore so flag-off JSON shape of the response is unchanged.

## Acceptance criteria

1. Given the flag off, when `GET /subjects` runs, then objects have no `category`, `level`, or `archived`.
2. Given the flag on, when a subject is created with `category` `math` and `level` `intro`, then the list returns those values and `archived` false.
3. Given `archived` true, when `GET /subjects` runs without the query, then the id is absent.
4. Given `include_archived=true`, when the list runs, then the archived id is present.
5. Given `category` is 65 characters, when create runs, then 400.

## Test plan

Extend `crates/api/tests/crud.rs` subject create. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(subjects-4)`. Tabs filter on `category`. Archived subjects hide unless the user asks. Flag off keeps the placeholder tags.

## Docs to update

`docs/ARCHITECTURE.md` subject fields.

## Out of scope

Mastery, syllabus, and resume (C22). Exam date (T-029). A fixed list of disciplines.

## Definition of done

- [x] Migration reversible
- [x] Create, patch, and list documented
- [x] CRUD tests green
- [x] `subjects-4` gap comment removed
- [x] Flag `subject_taxonomy` default off

## Open questions

None. `category` and `level` are free text with a length cap, not a closed enum.
