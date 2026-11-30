---
id: T-014
title: Parse DOCX and add an OCR stage that can fail closed
epic: E02-documents-ingestion
priority: P1
size: M
phase: 2
status: done
blocked_by: [T-013]
gaps: []
screens: [Add Material]
crates: [ingest, api]
feature_flag: ingest_stages
---

## Summary

DOCX becomes a normal ingest file. OCR runs only when the client asks, and fails with `ocr unavailable` when no command is configured. The hint id stays on T-013. This ticket is the parser remainder that hint names. Do not enable the DOCX or OCR controls until it ships.

## User-visible behavior

Same flag as T-013 (`ingest_stages`). Flag off: `parser_for("file.docx")` stays `None`. No OCR stage.

Flag on: a `.docx` upload can reach `ready`. The Add Material OCR retry control calls `POST /sources/{id}/retry` after a failed `read` stage whose error is `ocr unavailable` or a parser OCR error. If `OCR_COMMAND` is unset, the source fails and stays visible.

No new quota. `MAX_UPLOAD_BYTES` still applies.

## Current state

`crates/ingest/src/parser` returns a parser for txt, md, pdf, and epub. DOCX returns none. There is no OCR binary and no image parser.

## API contract

No new route. `POST /sources` accepts `.docx` when the flag is on. Optional multipart field `ocr` (`true` or `false`, default false).

Flag off: `.docx` still fails as today. `ocr` is ignored.

When `ocr` is true, the stage list from T-013 inserts no sixth name. OCR is part of `read`. The stage error text is `ocr unavailable` or the command's failure line trimmed to 200 characters with no file path.

OpenAPI: document the multipart field on `POST /sources`.

## Data model

No new table. Extracted text goes through the existing chunk path.

## Business logic

DOCX: read OOXML `word/document.xml` paragraph text in document order. Ignore images and comments. Empty document: source `failed`, error `empty document`.

OCR: when `ocr` is true and the file is a PDF whose text extraction returns empty, or a `.png` or `.jpg`, run `OCR_COMMAND` with the file path as the last argument. The command must be an executable path from the environment, not a client-supplied string. Capture stdout as UTF-8 text. Non-zero exit fails the `read` stage.

When `ocr` is false, do not call the command. A scanned PDF with no text fails `read` with the existing empty-extract error so the user can retry with `ocr` true. Retry from T-013 must pass the stored `ocr` choice. Persist that choice on the source as integer `ocr_requested` default 0 in this ticket's migration.

`.png` and `.jpg` without `ocr` true: 400 `invalid` `unsupported type` at upload, no source row.

## Local-only vs synced behavior

Parsing happens on the API that holds the file. A desktop local API can set `OCR_COMMAND`. The hosted API can leave it unset and users see `ocr unavailable`. No credits unless T-013 generate-on-ingest is also on.

## AI and cost impact

OCR is a local process, not a cloud model. No credit row.

## Events and audit

Same as T-013. No IP in errors.

## Security and privacy

`OCR_COMMAND` is server configuration. Reject a command string that comes from the request. Run it without a shell. Stage errors must not include the absolute path.

## Edge cases

- DOCX that is a zip but has no `word/document.xml`: `failed`, error `unsupported type`.
- `OCR_COMMAND` set but not executable: `ocr unavailable`.
- Flag off: migration column may exist but upload behavior is unchanged.

## Acceptance criteria

1. Given the flag on, when a DOCX with two paragraphs is uploaded, then chunks contain both paragraphs in order.
2. Given the flag on, `ocr` true, and `OCR_COMMAND` empty, when a PNG is uploaded, then the source is `failed` and the read stage error is `ocr unavailable`.
3. Given the flag off, when a DOCX is uploaded, then the result matches today's unsupported type.
4. Given `ocr` false and a PDF with extractable text, when ingest runs, then `OCR_COMMAND` is not spawned.

## Test plan

Unit tests in `crates/ingest` with a tiny DOCX fixture built in the test (zip of `word/document.xml`). OCR test uses a stub executable that prints a fixed line. No Playwright.

## Frontend wiring

When `ingest_stages` is on and this ticket has shipped, Add Material may offer `.docx`. The OCR control sends `ocr=true` on retry. Until this ticket ships, those controls stay disabled (T-013).

## Docs to update

`docs/ARCHITECTURE.md`: DOCX via OOXML text, OCR only through `OCR_COMMAND`, fail closed.

## Out of scope

A bundled OCR model, image captions, HTML, and changing stage names.

## Definition of done

- [x] DOCX fixture test green
- [x] OCR fail-closed test green
- [x] Flag still `ingest_stages`, default off
- [x] No gap id on this ticket

## Open questions

None.
