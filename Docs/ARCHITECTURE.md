# Architecture

Self Study AI is a local-first learning stack: Rust API + SQLite (or Postgres for multi-user cloud), static Next.js apps, and an optional Tauri desktop shell.

## Crate map

| Crate | Responsibility |
| --- | --- |
| `core` (`study_core`) | Domain types, clock, learning types. No I/O. |
| `storage` | SeaORM entities, migrations, repositories. SQLite default; Postgres via `DATABASE_URL`. |
| `ingest` | Source parsing, chunking, background jobs. |
| `ai` | `Provider` trait (embed, chat), OpenAI-compatible, Ollama, mock. |
| `learning` | FSRS scheduler, points, streaks, due queue helpers. |
| `questions` | Generation, grading, burst orchestration. |
| `api` | Axum router, auth context, routes, app state. |
| `apps/desktop` | Tauri 2; embedded API + webview. |

**Dependency rule:** `core` ← `storage` ← domain crates ← `api`. Only `api` and `desktop` compose the full stack. No Tauri or OS paths inside `core`, `storage`, or `api` internals beyond configured `FILES_DIR`.

```
core
  ^
  |
storage, learning, ingest, ai, questions
  ^
  |
 api  ←  desktop
```

## Frontend apps

| App | Port (dev) | Role |
| --- | --- | --- |
| `apps/web` | 3000 | Product UI. Static export. API via `lib/api-client.ts`. |
| `apps/landing` | 3001 | Marketing. Static export. No API calls. |
| `packages/ui` | — | Shared components; flat `src/`. No barrel file. |

`apps/web` and `apps/landing` never import each other. Share UI by moving files into `packages/ui`.

**Structure:** `pages` → `sections` → `components`. Sections do not import sections.

## Data stores

### Local (default)

- SQLite file: `data/selfstudy.db` (host API) or OS app data (`desktop`).
- Original uploads: `FILES_DIR` (default `data/files`), keyed by `content_hash`.

### Cloud (optional)

- Postgres when `DATABASE_URL` is `postgres://` or `postgresql://`.
- Same migrations as SQLite (`001` … `011_phase5`).
- `user_id` on synced tables; tombstones via `deleted_at`; `version` for sync.

### Phase 5 tables (migration 005)

- **Auth:** `users`, `auth_sessions`, `email_tokens`
- **Sync:** `sync_cursors`; sync metadata columns on existing entity tables
- **Credits:** `credits_ledger`, `credit_reservations`
- **Files (cloud):** `stored_files`
- **Rate limits:** `rate_limit_buckets`

Append-only merge tables include `attempts`, `review_logs`, `points_ledger`, `usage_events`, `integrity_events`, `daily_activity`. Scheduling state (`card_states`) is recomputed after sync merges.

## API

- **Framework:** Axum on `API_HOST`:`API_PORT` (default `127.0.0.1:18080`).
- **New lists** use `Page` (`items`, `limit`, `offset`, `has_more`). `limit` defaults to 50 and clamps to 100. `offset` defaults to 0. `limit` below 1 or `offset` below 0 is 400. Existing list routes still return their current JSON. `POST /sync/pull` stays on its cursor.
- **Idempotency-Key** is for future paid or AI writes. Same key and same body replays the stored response. Same key and a different body is 409. Scope is `local` or `user:<id>`. `POST /credits/topup` still uses its body field.
- **Feature flags:** `GET /flags` returns install defaults, overridden per signed-in user. Unknown names are off and are not echoed. Registry, all default off: `openapi_export`, `jobs`, `audit_log`, `outbox`, `source_metadata`, `import_history`, `url_import`, `ingest_stages`, `subject_taxonomy`, `review_load`, `fsrs_model`, `flashcard_ratings`, `exam_plan`, `curriculum`, `gold_stats`, `knowledge_score`, `retention_series`, `deck_export`, `inference_mode`, `quiz_sessions`, `test_list`, `exam_transcript`, `streak_milestones`, `cited_answers`, `sync_status`, `credits_plan`, `points_breakdown`, `study_time`, `reporting_window`, `activity_feed`, `analytics_export`. Flags are not synced. There is no public write route.
- **Jobs:** When `jobs` is on, ingest and re-embed insert a `jobs` row (`queued`, `running`, `succeeded`, `failed`) and `GET /jobs/{id}` reads it. Flag off keeps the spawn and the route is 404. `Source.status` stays the library status. Jobs are not synced. A `running` row left by a crash stays `running`.
- **Audit:** When `audit_log` is on, successful sign-in, logout, logout-all, delete-account, link-local, credit changes, and export append one `audit_log` row. The client IP is the first hop of `x-forwarded-for`, stored only on that row and on `auth_sessions.ip_hint`. Responses and `AuthSessionPublic` omit both. A failed audit insert does not fail the request. There is no read route.
- **Outbox:** When `outbox` is on, a ready ingest writes `source.ingested`, a study answer writes `question.answered`, a ledger row with reason `answer` writes `points.awarded`, test submit writes `test.submitted`, and an `is_gold` flip writes `question.gold_changed`. Payload is ids plus `is_gold`. A spawned task sets `delivered_at`. Process start sweeps rows that are still null. There is no bus and no HTTP feed. The activity feed will read this table later. Rows are not synced. The seed command does not emit them.
- **Source metadata:** When `source_metadata` is on, source JSON adds `bytes`, `page_count`, and `author`, and `GET /library/summary` returns `storage_used`, `storage_quota` (`MAX_UPLOAD_BYTES` times 10, display only), and `source_count`. Tombstoned sources are left out of the sum. txt and md leave `page_count` and `author` null. Flag off omits the three keys and the summary route is 404. A single upload still stops at `MAX_UPLOAD_BYTES` (default 50 MiB).
- **Phase 2 (migration `008`):** `import_history` serves `GET /sources/imports` as a page, including tombstones (`deleted` when `deleted_at` is set). `url_import` serves `POST /sources/url` (http/https, no userinfo, private and link-local hosts rejected, generic `fetch failed`). `ingest_stages` adds `source_stages` (`upload`, `read`, `sections`, `index`, `questions`), `POST /sources/{id}/cancel`, and `POST /sources/{id}/retry`. DOCX and optional OCR run only when that flag is on. `subject_taxonomy` adds `category`, `level`, and `archived` on subjects; flag off strips those keys. `review_load` turns `GET /due-queue` into `{items, estimated_review_minutes, mean_stability_days, subjects_due}` and adds `GET /due-queue/forecast`, `/projection`, and `/next-batch`. `fsrs_model` stores 17 weights and `maximum_interval_days`, allows `review_due` bursts up to 500, and `POST /learning-settings/optimize` needs `jobs` plus at least 50 review logs. `fsrs_auto_tune` is stored and does not enqueue itself. Flag off keeps the previous JSON.
- **Phase 3 (migration `009`):** `flashcard_ratings` adds `POST /sessions/{id}/preview` (intervals only, no card write), optional `rating` on `POST /sessions/{id}/answer`, `POST /cards/{id}/bury` (`card_buries` until the next local midnight), and session `scope.question_ids`. `exam_plan` adds `subjects.exam_on`, `DELETE /learning-settings/overrides?subject_id=`, and `GET /tests/upcoming`. `curriculum` adds mastered counts, `GET /analytics/concepts`, `GET /subjects/{id}/syllabus`, `/progress`, and `/resume`, and fills `weakest_topics`. `gold_stats` adds `questions.gold_at` plus dashboard `gold_count`, `gold_delta`, and `gold_accuracy`. `knowledge_score` adds `knowledge_score`, `knowledge_score_delta`, and `knowledge_band` (weights 0.4/0.4/0.2, 0..=1000). `retention_series` adds `GET /analytics/retention` and daily `retention` plus `cards_mastered`. `deck_export` adds `GET /exports/deck` (`deck.json`). Flag off keeps the previous JSON and the new routes are 404. Historical mastery does not invent stability: a review log before the cutoff with no stored stability counts as not mastered.
- **Phase 4 (migration `010`):** `inference_mode` stores template/local/byok/cloud and drives generation via `TemplateProvider` fallback. Gateway fields ride on `GET /inference-mode`; cloud ping is `POST /inference-mode/test`. `quiz_sessions` stores kind mix, weak scope, application share, and estimated minutes in session `scope` JSON, decorates open sessions with `answered_count`/`quiz_length`, finishes when attempts hit `burst_size`, and adds finished listing, retake, and recommendation. `test_list` adds `tests.title`/`format` plus list progress fields. `exam_transcript` adds rubric points, exit durations, `results.export`, and cards-from-mistakes. `streak_milestones` adds `next_days`/`next_label`. `cited_answers` adds `POST /search/answer`. Flag off keeps the previous JSON and the new routes are 404.
- **Phase 5 (migration `011`):** `sync_status` upserts `sync_cursors` on push/pull and extends `GET /sync/status` with `encrypted: false` plus devices. `credits_plan` adds `credit_plans`, balance tier/reset/auto-reload (auto-reload cannot enable), ledger titles, and `GET /credits/ledger.csv` (cap 5000). `reporting_window` stores `semester_start` and serves `GET /analytics/window`. `study_time` / `points_breakdown` / `activity_feed` add analytics aggregates and `GET /activity`. `analytics_export` downloads `analytics.json` (vs account `GET /export` and exam results export). Flag off keeps the previous JSON and the new routes are 404.
- **Seed:** `cargo run -p api -- --seed` inserts local profile `seed-profile`, subject `seed-subject`, source `seed-source`, and questions `seed-question-1` through `seed-question-4` from `crates/ingest/tests/fixtures/sample.md`. The source is ready and `needs_reembed` is true, so vectors stay absent until a re-embed. `APP_ENV=production` prints `seed refused in production` and writes nothing. A second run inserts nothing.
- **OpenAPI:** `GET /openapi.json` is the route list when `openapi_export` is on. The flag off response is 404. Handlers are registered in `crates/api/src/routes/mod.rs`. Regenerate `apps/web/src/lib/api-types.ts` with `npm run generate:api-types`. `api-client.ts` does not import that file yet.
- **Auth:** Built-in email/password. `auth_context::current_user` on protected routes (no global auth middleware yet — see `Docs/SECURITY_REVIEW.md`).
- **Sync:** Pull/push with cursor in `sync_cursors`.
- **Credits:** Ledger + reservations; `MockPaymentProvider`; admin adjust when `ADMIN_USER_ID` set.
- **Logging:** `tracing`; one line per request with `request_id`, `latency_ms`, `x-request-id` response header.

## Learning pipeline

1. Ingest source → topics/chunks/embeddings/FTS.
2. Search or study scope → question generation (notes or online grounding).
3. Attempt graded → FSRS `review_logs` → due queue.
4. Points/streaks from ledger rules (`Docs/LEARNING_ENGINE.md`).
5. Tests record `integrity_events`; attempts still schedule reviews.

## Desktop

Tauri loads exported `apps/web`, starts the same router on localhost, sets `window.__STUDY_API_BASE__`. SQLite under app data. The web `api-client` sends `x-study-client: desktop` on sign-in and `Authorization: Bearer …` afterward (cookies are not used in the webview). Remote cloud sign-in uses the same headers against a hosted API.

## Docker (dev stack)

`docker compose up` — Nginx on `8088`: `/` landing, `/app/` product, `/healthz` API. See `README.md`.

## Design system

- Tokens: `design-system/self-study-ai/MASTER.md` → `packages/ui/tailwind.preset.ts`.
- Landing overrides: `design-system/self-study-ai/pages/landing.md`.
- Edit page/component specs **before** implementing UI.

## Testing and CI

- Rust: unit + integration tests (mock providers).
- Playwright: `e2e/` (API health, landing, app smoke, `phase5.spec.ts` auth API).
- **CI/CD:** not configured in this repository (manual `cargo build`, `clippy`, `tsc`, lint per README).

## Security notes

See `docs/SECURITY_REVIEW.md` and `docs/DEPLOY_READINESS.md` for cookies, CORS, rate limits, and deploy env vars.