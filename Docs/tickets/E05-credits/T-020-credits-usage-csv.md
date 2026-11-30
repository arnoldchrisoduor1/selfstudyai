---
id: T-020
title: Name credit usage tasks and add a CSV download
epic: E05-credits
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-002, T-004, T-019]
gaps: [settings-7]
screens: [Settings]
crates: [core, storage, api]
feature_flag: credits_plan
---

## Summary

Ledger rows gain a task title and a detail string taken from the `usage_events` row the charge already references. `GET /credits/ledger.csv` downloads those columns. The settings label "Audit log of cloud processing" is this table, not the IP audit log.

## User-visible behavior

Flag off: `GET /credits/ledger` stays `kind`, `reference`, `amount`, `created_at`. The CSV route is 404. The placeholder table remains.

Flag on, signed in: each usage row has `title` and `detail`. Top-up rows use title `Top-up` and a null detail. CSV returns the same columns. Signed out: 401.

Local and byok calls still write no credit row, so they do not appear.

## Current state

`credits_ledger` columns are id, user_id, amount, kind (`topup`, `usage`, `refund`, `adjustment`), reference, created_at. `usage_events` exist for generation, grading, and embedding. `BACKEND_GAP(settings-7)` is in `AiModelsPanel.tsx`.

## API contract

`GET /credits/ledger`

Flag on, each item adds:

```json
{"title": "Chapter practice generation", "detail": "Consensus"}
```

Flag off: keys absent.

`GET /credits/ledger.csv`

- Auth: required. Flag off: 404. Signed out: 401.
- 200 `text/csv`.
- Header row: `created_at,kind,amount,title,detail,reference`.
- No pagination. Cap at 5000 newest rows. If more exist, still 200 with the newest 5000. Document the cap.
- No idempotency. Not a job.

Title mapping from `usage_events.kind`:

| usage kind | title |
|---|---|
| generation | `Chapter practice generation` |
| grading | `Answer grading` |
| embedding | `Embedding` |
| other | `Usage` |

`detail` is the subject name or source title already stored on the usage event if a column or JSON field holds it. If the event has only an id, resolve the subject or source name. If that row is gone, `detail` is null. Do not invent a chapter name that is not stored.

Top-up, refund, and adjustment: titles `Top-up`, `Refund`, `Adjustment`. `detail` null.

OpenAPI: the fields and the CSV content type.

## Data model

No new ledger column required if title and detail are computed at read time from `reference` joined to `usage_events`. Prefer computed reads so old rows gain titles without backfill.

If `usage_events` has no human label, add nothing. Join on the reference the charge already writes. Confirm the column in `crates/storage` usage event entity and use that name in the query. Do not add a parallel string column that can drift.

## Business logic

CSV cells: escape quotes. UTF-8. No IP column. Order matches the JSON ledger (newest first).

## Local-only vs synced behavior

401 when signed out, including local-only. Signed-in users export their rows only.

## AI and cost impact

None. Read path.

## Events and audit

When `audit_log` is on, a CSV download writes action `export` the same way `GET /export` does in T-006. JSON ledger reads do not. No IP in the file.

## Security and privacy

Tenant filter on user id. CSV contains titles and amounts only.

## Edge cases

- Usage row whose event was deleted: title `Usage`, detail null.
- Empty ledger: CSV is the header only.
- Flag off: JSON unchanged, CSV 404.

## Acceptance criteria

1. Given the flag off, when CSV is requested, then 404.
2. Given a generation charge with a subject name, when the ledger is read with the flag on, then `title` is `Chapter practice generation` and `detail` is that subject name.
3. Given a top-up, when the ledger is read, then `title` is `Top-up` and `detail` is null.
4. Given no session, when CSV is requested, then 401.
5. Given the flag on, when CSV is downloaded, then the first line is the header and the body has no `ip` column.

## Test plan

API test in `auth_phase5.rs` next to the balance test. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(settings-7)`. The table uses `title` and `detail`. Export calls the CSV route and downloads the body. Flag off keeps the placeholder. Do not label this table with the IP audit log.

## Docs to update

`docs/ARCHITECTURE.md`: ledger titles are derived from `usage_events`. CSV cap 5000.

## Out of scope

Changing reserve and settle. A second audit log. PDF invoices.

## Definition of done

- [x] CSV documented
- [x] Tests green
- [x] `settings-7` gap comment removed
- [x] Flag `credits_plan` default off

## Open questions

None. Titles use the table in this ticket.
