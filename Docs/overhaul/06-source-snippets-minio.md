# 06 — Real source snippets with MinIO

Goal: wherever the app teaches, asks or answers, the learner can see **the actual page of the book**
it came from, with the passage highlighted — not a chunk id.

---

## Part A — Today

- Originals are written to the local disk: `<FILES_DIR>/<source_id>/<file name>` (`crates/api/src/jobs.rs`).
- No S3/MinIO support exists in the code. (A `security-minio` container on the host belongs to another
  project and must not be reused.)
- Chunks store text and a section‑level `page_ref` ("Page N" of the section start), not their real page
  span or position.
- UI citations show provenance badges / chunk ids only.

---

## Part B — Design

### B1. Storage abstraction
Add a `BlobStore` trait in `crates/storage` with two implementations:

| Backend | Config | Use |
|---|---|---|
| `local` (default) | `FILES_DIR` | current behaviour, tests |
| `s3` | `BLOB_BACKEND=s3`, `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY_ID`, `S3_SECRET_ACCESS_KEY`, `S3_FORCE_PATH_STYLE=true` | MinIO locally, any S3 in production |

Rust crate: `aws-sdk-s3` (or `object_store` for a lighter, backend‑agnostic API).

### B2. MinIO in this project's compose
Add a dedicated service (own name, ports and volume so it never collides with other projects):

```yaml
  minio:
    image: minio/minio:RELEASE.<pin>
    container_name: study-minio
    command: server /data --console-address ":9001"
    environment:
      MINIO_ROOT_USER: ${MINIO_ROOT_USER}
      MINIO_ROOT_PASSWORD: ${MINIO_ROOT_PASSWORD}
    ports: ["19000:9000", "19001:9001"]
    volumes: [study_minio:/data]
```
Plus a one‑shot `minio-init` (mc) that creates the private bucket `selfstudy`. Credentials only in `.env`.

### B3. Object layout

```
selfstudy/
  sources/{source_id}/original.pdf
  sources/{source_id}/pages/{page:04}.webp        # rendered at 1.5x, ~100–200 KB each
  sources/{source_id}/thumbs/{page:04}.webp       # 200px wide, for TOC/thumb strip
```

Render pages **lazily** on first request (PDFium already in the API) and cache to MinIO; optionally pre‑render
pages used by the first study unit after ingest. A 500‑page book ≈ 50–100 MB of WebP if fully rendered —
lazy keeps it small.

### B4. Anchors at ingest
PDFium provides per‑character rectangles. During extraction keep, per page, the char offset → rect mapping
and store for each chunk:

```json
{ "page_start": 118, "page_end": 119,
  "anchors": [ {"page":118, "rects":[[x,y,w,h], …]}, {"page":119, "rects":[…]} ] }
```
Rects are normalized to 0–1 of page width/height so they work at any render size. Merge adjacent line
rects to keep JSON small.

### B5. API

| Endpoint | Returns |
|---|---|
| `GET /sources/{id}/pages/{n}` | 302 to a presigned MinIO URL (5‑min TTL) of the rendered page; renders if missing |
| `GET /sources/{id}/pages/{n}/thumb` | same for thumbnail |
| `GET /sources/{id}/file` | presigned URL to original (download / pdf.js reader) |
| `GET /chunks/{id}/anchor` | `{source_id, source_title, chapter, section, page_start, page_end, anchors}` |

Local backend serves the same paths by streaming from disk, so the UI is identical.

### B6. UI components
- **`SourceSnippet`** — shows "Hands‑On ML · Ch.4 Training Models · p.119", a crop of the page image
  around the anchor rects (with 40px context), translucent highlight over the rects, buttons
  *Open page* and *Show text*. Lazy‑loads; skeleton while loading.
- **`ReaderDrawer`** — right drawer with page viewer (page images or pdf.js on the original), TOC,
  page thumbnails, prev/next, and highlight for the current anchor.
- Used in: Tutor right panel, quiz/test feedback, review card back, Ask answers, question bank, topic page.

### B7. Security, privacy, licensing
- Bucket is private; only presigned GETs with short TTL; no public policy.
- Presign only after checking the source belongs to the current user/tenant.
- Books are the user's own copies for personal study; never send page images to AI providers (text only),
  and never make them public.

### B8. Migration
1. Add `BlobStore`, default `local`; move upload/download code to it.
2. Add `source_pages` table and chunk anchor columns ([02](./02-content-pipeline-topics-questions.md#b9-schema-additions-summary)).
3. Background job copies existing `FILES_DIR` originals to MinIO when `BLOB_BACKEND=s3`.
4. Re‑ingest existing PDFs to compute anchors (text quality fixes require it anyway).
