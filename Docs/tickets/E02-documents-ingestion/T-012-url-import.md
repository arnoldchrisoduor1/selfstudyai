---
id: T-012
title: Import a source from a URL
epic: E02-documents-ingestion
priority: P2
size: M
phase: 2
status: done
blocked_by: [T-002, T-004, T-005]
gaps: [library-2]
screens: [Library, Add Material]
crates: [core, storage, ingest, api]
feature_flag: url_import
---

## Summary

`POST /sources/url` fetches one http(s) document into `FILES_DIR` and runs the same ingest pipeline as a file upload.

## User-visible behavior

Flag off: the route is 404. Library "Import from URL" stays a placeholder.

Flag on: the user submits `subject_id` and `url`. The API stores the body, creates a source, and ingests it. Add Material samples (a course page, an ArXiv abstract URL) use this route. The response is the same source object as `POST /sources`.

Local-only and signed-in users can import. Fetch uses the server network. Paid cloud AI is unchanged unless generate-on-ingest is later turned on by T-013; this ticket does not generate questions.

## Current state

`POST /sources` is multipart only (`crates/api` source routes). `parser_for` accepts txt, md, pdf, epub. No URL client.

`MAX_UPLOAD_BYTES` defaults to 50 MiB (`crates/api/src/config.rs`). Designs that say 75 MB or 250 MB do not raise that limit.

## API contract

`POST /sources/url`

- Auth: same as `POST /sources` (optional user, tenant write).
- Flag off: 404.
- Body:

```json
{
  "subject_id": "sub_1",
  "url": "https://example.com/notes.pdf",
  "title": "Notes"
}
```

`title` is optional. When omitted, use the final path segment or `untitled`.

- 201: the `Source` JSON `POST /sources` returns today.
- Errors:
  - 400 `invalid` for a missing subject, a non-http(s) URL, or a URL with a userinfo part (`https://user:pass@host`).
  - 404 if the subject is not in the tenant.
  - 409 if the content hash matches an existing source, same as file upload.
  - 413 when the body exceeds `max_upload_bytes`. Use 400 `invalid` with message `file too large` if the router has no 413 mapping yet. Do not add a new error variant unless `ApiError` already has one.
  - 502 `upstream_error` when the fetch fails, times out, or the host resolves to a loopback, link-local, or private address.

Timeout: 30 seconds. Redirects: at most 3, and each hop must pass the same address check. Record the final URL only in server logs if needed; the source `file_name` is the saved file name, not the URL.

Idempotency: optional `Idempotency-Key` header, stored with T-001, scope `local` or `user:<id>`. Replay returns the original source JSON and does not fetch again.

Job: when the `jobs` flag is on, ingest uses the T-005 job row the same way file upload will. When `jobs` is off, `spawn_ingest` stays as it is today. This ticket does not require the `jobs` flag to be on.

OpenAPI: document the route. Multipart `POST /sources` stays.

## Data model

No new column required. `sources.file_name` is the saved name (`<id>.pdf` or the content-type extension). `kind` stays `notes` or `book` using the same rule as file upload.

If T-010 has shipped, set `bytes` to the downloaded length. If it has not, skip those columns.

## Business logic

1. Parse the URL.
2. Reject non-public addresses before the first byte (resolve DNS, then check).
3. Stream to a temp file, abort past `max_upload_bytes`.
4. Hash, then the existing create-source and ingest path.

HTML pages: save as `.html` only if a parser exists. Today `parser_for` does not accept HTML. Return 400 `invalid` with message `unsupported type` for HTML, DOCX, and anything else `parser_for` rejects. ArXiv PDF URLs work when the response is a PDF. An ArXiv abstract HTML page does not.

## Local-only vs synced behavior

The file lands in the server `FILES_DIR` the client called. A local-only desktop calls its local API. A signed-in web user calls the account API. No credit charge.

## AI and cost impact

None in this ticket.

## Events and audit

No new outbox event. `source.ingested` still waits for T-007's flag and the existing ingest success path. No IP in the source JSON.

## Security and privacy

SSRF: deny loopback, link-local, private, and unspecified IPs, including after redirect. Do not send cookies. Do not return the response body in the error JSON. `upstream_error` message stays generic (`fetch failed`).

## Edge cases

- Redirect to a private IP: 502, no source row.
- Empty body: 400 `invalid`.
- Duplicate hash: 409, temp file removed.
- Flag off: 404, no fetch.

## Acceptance criteria

1. Given the flag off, when `POST /sources/url` runs, then the status is 404 and no source is created.
2. Given the flag on and a public PDF URL under the size limit, when import succeeds, then a source exists and ingest reaches `ready` or `failed` through the normal pipeline.
3. Given the URL is `http://127.0.0.1/secret`, when import runs, then the status is 502 and no source row exists.
4. Given the same `Idempotency-Key` and the same body, when the call repeats, then the same source id is returned and the fetch count stays 1.
5. Given a body larger than `max_upload_bytes`, when import runs, then no source row remains.

## Test plan

API test with a local stub HTTP server bound to a public-looking test double. Inject the address check so the stub is allowed only in that test. One test that a loopback URL is rejected without the stub. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(library-2)`. Library and Add Material submit `subject_id` and `url` when `url_import` is on. Flag off keeps the placeholder. Do not change the upload size sentence to 75 MB or 250 MB. The client may display the server limit only if a later settings call exposes it. Until then leave the existing hint text.

## Docs to update

`docs/ARCHITECTURE.md`: `POST /sources/url`, SSRF checks, 30 second timeout, `MAX_UPLOAD_BYTES` as the only size limit.

## Out of scope

HTML scraping, ArXiv API metadata, DOCX, OCR, auth headers on the remote URL, and changing `MAX_UPLOAD_BYTES`.

## Definition of done

- [x] Route documented; no migration unless T-010's columns are filled when present
- [x] Tests cover success, SSRF, idempotency, and oversize
- [x] `library-2` gap comment removed
- [x] Flag `url_import` default off

## Open questions

None.
