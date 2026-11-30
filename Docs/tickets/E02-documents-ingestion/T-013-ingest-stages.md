---
id: T-013
title: Report ingest stages with cancel and retry
epic: E02-documents-ingestion
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-002, T-004, T-005]
gaps: [hint-ingest-stages]
screens: [Add Material, Library]
crates: [core, storage, ingest, api]
feature_flag: ingest_stages
---

## Summary

Each source gets named stages (upload, read, sections, index, questions), a cancel, and a retry from the failed stage. Failed imports stay visible. Generate-on-ingest is optional and off by default.

DOCX and OCR parsers are T-014. This ticket closes the hint because the queue, cancel, retry, and the generate toggle are the behavior the hint adds on top of today's status string. T-014 must land before a DOCX or OCR control claims success.

## User-visible behavior

Flag off: `Source.status` and `progress` behave as today (`pending`, `processing`, `ready`, `failed`, progress 5/20/50). No stage list. `POST /sources/{id}/cancel` and `POST /sources/{id}/retry` are 404. Upload body ignores `generate_questions`.

Flag on: Add Material shows the five stage names and their status. Cancel stops the job. Retry reruns the failed stage. A failed source remains in the library list. "Generate questions automatically" runs one generation after index only when the client set it.

The server file limit stays `MAX_UPLOAD_BYTES` (default 50 MiB). This ticket does not adopt the 75 MB or 250 MB design copy.

## Current state

`spawn_ingest` in `crates/api/src/jobs.rs` writes progress 5, 20, 50, then `ready` or `failed`. `POST /sources/{id}/reembed` retries embeddings only. Parsers: txt, md, pdf, epub. `parser_for("file.docx")` is `None`. No cancel flag. T-005 adds a job row with status `queued|running|succeeded|failed` and says cancelled waits for this ticket.

## API contract

`GET /sources/{id}`

Flag on, add:

```json
{
  "stages": [
    {"name": "upload", "status": "succeeded", "error": null},
    {"name": "read", "status": "running", "error": null},
    {"name": "sections", "status": "queued", "error": null},
    {"name": "index", "status": "queued", "error": null},
    {"name": "questions", "status": "skipped", "error": null}
  ]
}
```

Stage status is `queued`, `running`, `succeeded`, `failed`, or `skipped`. Flag off: key absent. Existing `status` and `progress` still update so current clients keep working.

`POST /sources` multipart gains an optional field `generate_questions` (`true` or `false`, default false). Flag off: ignore it.

`POST /sources/{id}/cancel`

- Flag off: 404.
- Flag on: 200 `{ "id": "...", "status": "failed" }`. Marks the job `cancelled` and the source `failed` with `error` `cancelled`.
- 404 if the source is not in the tenant.
- 409 if the source is already `ready`.

`POST /sources/{id}/retry`

- Flag off: 404.
- Flag on: 200 the source, stages from the failed one reset to `queued`. 409 if no stage is `failed`. 404 if missing.

`questions` is `skipped` when `generate_questions` is false. It becomes `succeeded` or `failed` when generation was requested.

Job: requires the T-005 `jobs` table. Kind stays `ingest`. This ticket adds status `cancelled`. `GET /jobs/{id}` returns it. The `jobs` flag still gates whether a job row is written. Stage rows are written when `ingest_stages` is on, even if `jobs` is off, and the work still uses `spawn_ingest`.

OpenAPI: stages, cancel, retry, and the multipart field.

## Data model

New migration.

`source_stages`

| column | notes |
|---|---|
| source_id | text, not null |
| name | text, not null |
| status | text, not null |
| error | text, null |
| position | integer, not null |
| updated_at | RFC3339 |

Primary key `(source_id, name)`. Index `(source_id, position)`. Down drops the table.

No change to `sources.status`. Cancel sets that column to `failed`.

## Business logic

Order is fixed: upload, read, sections, index, questions.

Map today's pipeline onto the first four names: file stored = upload succeeded; parse = read; chunk and topics = sections; embeddings = index. Progress integers 5, 20, 50 still write so flag-off clients that only read `progress` keep moving if they share a server that has the flag on.

The task checks a cancel bit between stages. After cancel, later stages stay `queued` and the source is `failed`.

Retry does not re-upload if the file is still in `FILES_DIR`. It starts at the first `failed` stage. `POST /sources/{id}/reembed` stays the embedding-only path.

Generate-on-ingest calls the existing question generator once, with the current provider. It does not wait for T-017. If generation returns an error, stage `questions` is `failed` and the source is `failed`. Chunks and embeddings already written stay.

## Local-only vs synced behavior

Stages are rows on the API that ingested the file. They are not in the sync table list. Another device sees `status` after sync, not the stage list, until a later sync ticket adds them. Do not add `source_stages` to `SYNC_TABLES` in this ticket.

Credits: generation spends credits only when the existing cloud path already does. Template and local calls do not.

## AI and cost impact

One generation when `generate_questions` is true. No extra call for the other stages. Embeddings stay on the current embedding path.

## Events and audit

Failed ingest still does not emit `source.ingested` (T-007). Success still emits only when the outbox flag is on. No IP.

## Security and privacy

Cancel and retry check the tenant. Stage `error` may contain the parser message already stored on `sources.error`. Do not add file paths or IP.

## Edge cases

- Retry when the file was removed from `FILES_DIR`: stage `read` fails with the existing missing-file error.
- Double cancel: second call 409 if status is already `failed` and error is `cancelled`. Treat that as 200 with the same body so a double click is safe. Prefer 200.
- `generate_questions=true` and no provider: `questions` fails, source `failed`, earlier stages stay `succeeded`.
- DOCX upload: still no parser. Source fails at `read` with the current unsupported-type error. T-014 adds the parser.

## Acceptance criteria

1. Given the flag off, when a file is uploaded, then the source JSON has no `stages` and cancel returns 404.
2. Given the flag on, when ingest is in progress, then `stages` lists the five names in order.
3. Given the flag on, when cancel runs during `read`, then the source becomes `failed`, error `cancelled`, and later stages do not become `succeeded`.
4. Given a failed `index` stage, when retry runs, then `index` runs again and `upload` stays `succeeded`.
5. Given `generate_questions` is false, when ingest succeeds, then `questions` is `skipped` and the source is `ready`.
6. Given a failed source, when `GET /sources` runs, then that source is still listed.

## Test plan

Extend `crates/api/tests/ingest_search.rs`. Use the sample markdown fixture. One test cancels by setting the bit before read (a test hook on the pipeline is acceptable if the HTTP race is too tight). Assert retry does not create a second source. No Playwright.

## Frontend wiring

Add Material queue reads `stages` when the flag is on. Wire cancel and retry to the new routes. The generate toggle sends `generate_questions`. Remove the hint's placeholder only for those controls. Leave DOCX and OCR controls disabled with the existing copy until T-014. Library "Failed: retry" calls `POST /sources/{id}/retry`.

The hint is not a `BACKEND_GAP(...)` comment in `apps/web`. Do not invent one.

## Docs to update

`docs/ARCHITECTURE.md`: stage names, cancel, retry, `generate_questions` default false, file limit unchanged.

## Out of scope

DOCX and OCR (T-014). A new question generator. Changing embedding storage. Syncing stage rows. Replacing txt, md, pdf, and epub parsers.

## Definition of done

- [x] Migration drops `source_stages` on down
- [x] Cancel, retry, and stages documented
- [x] Ingest tests green, including cancel and retry
- [x] Flag-on queue can show the five names
- [x] Flag `ingest_stages` default off

## Open questions

None. DOCX and OCR are T-014, not a hidden part of this ticket.
