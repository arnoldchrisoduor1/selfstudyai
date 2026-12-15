# Self Study

Local-first learning tool: ingest notes and books, search chunks, generate and grade questions, FSRS review, points, streaks, and tests. Optional accounts add cloud sync and prepaid platform AI credits. **CI/CD is not set up yet**—checks are manual.

## Layout

| Path | Role |
| --- | --- |
| `crates/core` | Domain types (`study_core`). No I/O. |
| `crates/storage` | SeaORM repositories and migrations. SQLite default; Postgres via `DATABASE_URL`. |
| `crates/ingest` | Source parsing, chunking, background ingest. |
| `crates/ai` | `Provider` trait — OpenAI-compatible, Ollama, mock. |
| `crates/learning` | FSRS scheduling, points, streaks. |
| `crates/questions` | Question generation and grading. |
| `crates/api` | Axum API — study, learning, tests, auth, sync, credits, export. |
| `apps/web` | Product app. Next.js pages router, static export. |
| `apps/landing` | Marketing site. Static export with real feature copy from `Docs/FEATURES.md`. |
| `apps/desktop` | Tauri 2 shell. Web export + in-process API. |
| `packages/ui` | Shared UI. Only cross-app component sharing path. |
| `e2e` | Playwright smoke tests. |
| `design-system/self-study-ai` | Brand and page/component specs. |
| `Docs` | `FEATURES.md`, `ARCHITECTURE.md`, deploy and security notes. |

## Dependency direction

```
core
  ^
  |
storage, learning, ingest, ai, questions
  ^
  |
 api  ←  desktop
```

- `core` depends on nothing in the workspace (lib name `study_core`).
- `api` is the only crate that wires the full backend.
- `apps/desktop` depends on `api` and `storage`.

Frontend:

```
pages -> sections -> components
                  -> hooks (web)
                  -> lib
```

`apps/web` and `apps/landing` do not import each other. Import shared controls as `@self-study/ui/Button` (no barrel).

## Web and landing

Both apps use `output: 'export'`. No server-only Next.js features.

| App | Dev URL | Notes |
| --- | --- | --- |
| Web | `http://127.0.0.1:3000/` | `NEXT_PUBLIC_BASE_PATH` empty locally; Docker uses `/app`. |
| Landing | `http://127.0.0.1:3001/` | `NEXT_PUBLIC_LANDING_ORIGIN`, `NEXT_PUBLIC_APP_URL` optional at build. |

The product app uses `apps/web/src/lib/api-client.ts`. Default API: `http://127.0.0.1:18080`. Desktop sets `window.__STUDY_API_BASE__`.

**Product routes:** `/subjects/`, `/sources/`, `/study/`, `/quizzes/`, `/overview/`, `/tests/`, `/settings/`, `/dev/components/`.

**Landing routes:** `/`, `/privacy/`, `/terms/` (legal pages are placeholders).

## Accounts, sync, credits (Phase 5)

Optional. Local-only use remains fully supported.

- **Auth:** `/auth/*` — email/password, sessions, link-local, export, delete account.
- **Sync:** `/sync/status`, `/sync/pull`, `/sync/push` — versioned rows and tombstones. Migrations run `001` through `009_phase3`.
- **Credits:** `/credits/*` — ledger, mock top-up, admin adjust when `ADMIN_USER_ID` is set. **No real payment gateway** (`Docs/PAYMENTS_TODO.md`).

See `Docs/FEATURES.md` and `Docs/ARCHITECTURE.md` for detail.

## Desktop

Tauri 2 serves `apps/web` and runs Axum on `127.0.0.1:18080`. SQLite under OS app data `self-study-ai/selfstudy.db`. Windows is the first verification target.

```bash
cd apps/desktop
npm run dev
```

```bash
cargo build -p self-study-desktop
cargo run -p self-study-desktop -- --smoke
```

## Logs

Rust: `tracing`. `APP_ENV=production` → JSON logs. Request completion lines include `request_id`, `latency_ms`, and `x-request-id`. Web failures log once via `apps/web/src/lib/logger.ts` (no payloads).

## Run

```bash
cp .env.example .env
cargo run -p api
cargo run -p api -- --seed
npm install
npm run dev:web
npm run dev:landing
```

API: `127.0.0.1:18080`. SQLite: `data/selfstudy.db`. Postgres: `postgres://` URL selects Postgres. Migrations `001`–`006` on connect. `--seed` loads one local subject from the sample note. `APP_ENV=production` refuses that command with `seed refused in production`.

To enable all install-level feature flags for local testing, add
`FLAGS_ENABLE_ALL=1` to `.env` and restart the API. Enabled flags persist in the
database, and user-specific overrides take precedence.

Docker (Nginx `8088`):

```bash
docker compose up --build
```

| URL | Service |
| --- | --- |
| `http://localhost:8088/` | Landing |
| `http://localhost:8088/app/` | Product app |
| `http://localhost:8088/healthz` | API |

Set `NEXT_PUBLIC_APP_URL=http://localhost:8088/app/` when building landing for compose.

### PDF extraction and embeddings

PDF ingestion uses `pdfium-render` with PDFium **8179** (ABI pinned in
`crates/ingest/Cargo.toml`). Docker images include the matching checksum-verified
Linux library and its licenses. No Ollama installation is required; embeddings
continue to use the default provider selected in Settings.

Uploads default to a 100 MiB file limit. Set `MAX_UPLOAD_BYTES` on the API
to change it, and restart the API for the change to take effect. Reverse proxies
may also impose their own request-size limits. New installations seed an
OpenRouter provider without an API key, and the provider form is prefilled with
the same settings. Enter your key in Settings and select the provider as default.
Existing providers are left unchanged; no key is included in the repository.

On Windows x64, install the native library once from the repository root:

```powershell
.\scripts\setup-pdfium.ps1
$env:PDFIUM_LIBRARY_PATH = (Resolve-Path .\native\pdfium\pdfium.dll).Path
```

Set that environment variable in the terminal used to launch the API or desktop
development app, or add its absolute value to the API's `.env`. The DLL can also
sit beside the executable or in its `pdfium` subdirectory. Running the API from
the repository root also discovers `native\pdfium`. Desktop installers bundle
that directory, including licenses; run the setup script before building them.
Other platforms must supply a matching PDFium 8179 library through
`PDFIUM_LIBRARY_PATH` or the system loader. Missing or incompatible libraries
fail PDF ingestion explicitly; other document types remain available.

Extraction opens each PDF once for text, metadata, and bookmarks. Every nonempty
page is assigned once, including front matter and pages between bookmarks.
Same-page headings retain their topic hierarchy but share a single page owner;
intra-page heading segmentation is not performed. Repeated short boundary lines
and standalone numeric page numbers are removed conservatively from the outer
5% page margins on longer PDFs;
body line breaks and indentation are preserved. Complex column reading order,
equations, tables, and scanned pages still have extraction limitations. OCR
remains an explicit option and requires `OCR_COMMAND`.

Content writes use one transaction per source; embedding vectors use atomic
batch upserts. Embeddings use batches of 32 with at most two requests in flight
across ingestion jobs, validate vector counts/dimensions/values, and report
batch progress. OpenAI-compatible responses are matched by their input index.
Embedding HTTP requests time out after two minutes. Info logs record parsing,
content-storage, and embedding durations for performance diagnosis.
The configured provider and model are not changed. Re-upload previously ingested
PDFs to recover pages lost by the old bookmark parser; re-embedding alone cannot
recover missing text.

## Checks

```bash
cargo build --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm run generate:api-types
npm run typecheck
npm run lint:web
cd apps/landing && npm run typecheck && npm run lint
```

Playwright (`e2e/`) is optional smoke—not part of the minimal scaffold gate. Specs: `smoke.spec.ts`, `phase2`–`phase4`, and `phase5.spec.ts` (auth API smoke). **No CI pipeline** runs these automatically yet.

## Design

Tokens: `design-system/self-study-ai/MASTER.md` → `packages/ui/tailwind.preset.ts`. Landing overrides: `design-system/self-study-ai/pages/landing.md`. Lexend + Source Sans 3 via `next/font`.