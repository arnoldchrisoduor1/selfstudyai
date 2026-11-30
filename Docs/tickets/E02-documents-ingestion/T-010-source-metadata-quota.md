---
id: T-010
title: Store source size, pages, author, and workspace quota
epic: E02-documents-ingestion
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-001, T-002, T-004]
gaps: [library-1, library-5]
screens: [Library]
crates: [core, storage, ingest, api]
feature_flag: source_metadata
---

## Summary

A source row gains `bytes`, `page_count`, and `author`. A library summary returns `storage_used` and `storage_quota`. The Library card stops using the "1.8 GB" sample when the flag is on.

## User-visible behavior

Flag off: `GET /sources` and `GET /sources/{id}` stay the current `Source` JSON. The storage stat and the type-and-size lines keep `libraryPlaceholder`.

Flag on: each source includes `bytes`, `page_count`, and `author`. `author` and `page_count` are null when the parser did not find them. `GET /library/summary` returns bytes used and the quota. Local-only and signed-in users both get a summary for the database they are using.

Paid cloud AI does not change these fields.

## Current state

`Source` in `crates/core/src/lib.rs` is `id`, `subject_id`, `title`, `kind`, `file_name`, `content_hash`, `status`, `error`, `progress`, `needs_reembed`, timestamps. No byte size, page count, or author.

`stored_files.size_bytes` exists only in migration 005. No entity and no repository. The Library reads sources, not that table. Do not make the UI depend on `stored_files`.

`apps/web/src/sections/SourcesSection.tsx` marks `BACKEND_GAP(library-1)` on the storage stat and `BACKEND_GAP(library-5)` on file size.

## API contract

`GET /sources` and `GET /sources/{id}`

- Auth: unchanged.
- Flag on, each source adds:

```json
{
  "bytes": 1048576,
  "page_count": 12,
  "author": "Ada Lovelace"
}
```

Flag off: those keys are absent. Existing keys stay.

`GET /library/summary`

- Auth: optional. Local-only reads rows with `user_id` null. Signed-in reads that user.
- Flag off: 404 `not_found`.
- Flag on, 200:

```json
{
  "storage_used": 1048576,
  "storage_quota": 524288000,
  "source_count": 3
}
```

`storage_used` is the sum of `sources.bytes` for sources that are not tombstoned. `storage_quota` is `Config.max_upload_bytes` times 10 for this ticket (default `MAX_UPLOAD_BYTES` is 50 MiB, so the default quota is 500 MiB). This is a budget for the summary, not a second upload limit. The upload limit stays `max_upload_bytes` on a single file.

Errors: unknown id on `GET /sources/{id}` stays 404. Summary has no 401.

Pagination: source list stays the current array. This ticket does not wrap it in the T-001 page envelope.

Idempotency: none. No job.

OpenAPI: add the three fields and `GET /library/summary` to the document from T-004. Regenerate `apps/web/src/lib/api-types.ts`.

## Data model

New migration. Do not edit 001–006.

`sources`

| column | notes |
|---|---|
| bytes | integer, not null, default 0. Backfill from the file length in `FILES_DIR` when the file is still there, else 0 |
| page_count | integer, null |
| author | text, null |

Index not required for the sum; `subject_id` indexes already exist. Down drops the three columns.

`page_count`: PDF page count from the existing PDF parser when it can report one. EPUB: spine item count. txt and md: null. Do not invent a page count from chunk `page_ref`.

`author`: PDF metadata author, or EPUB creator, or null. Never a placeholder name.

Quota is not a column. It is computed from `Config`.

## Business logic

On upload, set `bytes` to the stored file length before ingest starts. Parser fills `page_count` and `author` when the flag is on. Flag off: leave the new columns at default and null, and do not add them to JSON.

Re-upload of the same hash stays the current conflict. This ticket does not change that.

Deleting a source (tombstone) removes its bytes from `storage_used`.

## Local-only vs synced behavior

Both modes upload and read the same fields. Quota for local-only is the local process `Config`. Quota for a signed-in user is the server `Config` of the API that holds `FILES_DIR`. Sync does not add a second quota. `bytes`, `page_count`, and `author` ride the existing source sync row once sync includes those columns in the payload. Until a sync ticket extends the payload, pull may omit them; this ticket still stores them on the server that received the upload.

Paid cloud AI: no charge for storing metadata.

## AI and cost impact

None.

## Events and audit

No new event. No IP.

## Security and privacy

`author` is file metadata, returned only to the owner. Summary does not list other users' bytes. Paths inside `FILES_DIR` stay off the JSON.

## Edge cases

- Missing file during backfill: `bytes` 0, source stays `ready` or whatever status it had.
- Parser throws while reading page count: source still becomes `ready` if text extraction succeeded; `page_count` stays null.
- Flag on and `storage_used` already above quota: summary still returns the numbers. Upload rejection when a single file exceeds `max_upload_bytes` is unchanged. This ticket does not reject an upload for crossing the workspace quota.

## Acceptance criteria

1. Given the flag off, when `GET /sources` runs, then objects have no `bytes`, `page_count`, or `author`, and `GET /library/summary` is 404.
2. Given the flag on, when a PDF upload finishes, then the source `bytes` equals the file length.
3. Given the flag on and three sources, when summary runs, then `storage_used` equals the sum of their `bytes`.
4. Given a txt upload, when it is ready, then `page_count` and `author` are null.
5. Given a tombstoned source, when summary runs, then its bytes are not in `storage_used`.

## Test plan

Integration test beside `crates/api/tests/ingest_search.rs` using `crates/ingest/tests/fixtures`. Assert summary math and flag-off 404. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(library-1)` and `BACKEND_GAP(library-5)`. When the flag is on, the storage stat shows `storage_used` and the row shows `bytes`. When `page_count` or `author` is null, omit that fragment. Flag off keeps `libraryPlaceholder.storage` and the size sample.

`library-2` URL copy stays a placeholder until T-012.

## Docs to update

`docs/ARCHITECTURE.md` source field list and `GET /library/summary`. Note the single-file limit remains `MAX_UPLOAD_BYTES` (default 50 MiB). Designs that say 75 MB or 250 MB are not a second server limit.

## Out of scope

Import history (`subjects-6`, T-011). URL import (T-012). Quota enforcement that blocks uploads. `stored_files` repository. DOCX and OCR (T-014).

## Definition of done

- [x] Migration applies and down drops the three columns
- [x] `GET /library/summary` documented
- [x] Ingest tests green
- [x] `BACKEND_GAP(library-1)` and `BACKEND_GAP(library-5)` removed
- [x] Flag `source_metadata` default off

## Open questions

None. Workspace quota is `max_upload_bytes * 10` and is display-only.
