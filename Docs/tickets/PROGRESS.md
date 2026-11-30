# Ticket backlog progress

Docs only. No application code, migrations, or tests in this pass.

Source of truth for this phase: `docs/backend-gaps/`, `BACKEND_GAP(...)` in `apps/web`, `apps/web/src/lib/placeholders/`, and the Rust workspace under `crates/`.

## T0 — Inventory

- [x] Parse every gap doc row into `docs/tickets/_work/gaps.json`
- [x] Verify each row against the API, entities, and migrations. Status is `MISSING`, `PARTIAL`, or `EXISTS`
- [x] `EXISTS` rows are in `docs/tickets/_work/wiring-fixes.md` and will not become tickets
- [x] Design HTML scan is in `docs/tickets/_work/possible-missed-gaps.md`
- [x] Hint list checked. Accepted hints are `source: "hint"` in `gaps.json`. Rejected hints are in the hint table in `possible-missed-gaps.md`

Stopped here. Say **continue** to start T1 (capability map and epics).

### Counts

Gap-doc rows: **67**. Missing **34**, partial **32**, exists **1**.

| View | Missing | Partial | Exists | Total |
|---|---:|---:|---:|---:|
| Overview | 5 | 8 | 0 | 13 |
| Subjects | 5 | 3 | 0 | 8 |
| Library | 4 | 1 | 0 | 5 |
| Reviews | 4 | 4 | 0 | 8 |
| Quizzes | 2 | 6 | 0 | 8 |
| Final tests | 5 | 2 | 0 | 7 |
| Analytics | 5 | 3 | 1 | 9 |
| Settings | 4 | 5 | 0 | 9 |

Hint rows added, not in the table above: **5** (1 missing, 4 partial).

`settings-9` is in the gap doc and is not tagged `BACKEND_GAP` in the frontend.

### Exists (no ticket)

- `analytics-9` — plot `GET /tests` scores. Keep the sample for the empty state only.

## T1 — Capability map and epics

- [x] `docs/tickets/capabilities.md` — 33 capabilities, each open gap on exactly one
- [x] `docs/tickets/epics/E00-foundations.md` through `E12-exports.md`

Stopped here. Say **continue** to start T2 (dependency graph, priority, five delivery phases, `docs/tickets/ROADMAP.md`).

### Capabilities

33 (C00–C32). 7 foundation capabilities close no design gap. 26 close 71 open gaps. `analytics-9` is not assigned.

| Epic | Capabilities |
|---|---|
| E00 Foundations | C00–C06 |
| E01 Sync and devices | C07 |
| E02 Documents and ingestion | C08–C11 |
| E03 Search and answers | C12 |
| E04 AI providers | C13 |
| E05 Credits | C14 |
| E06 Reviews and FSRS | C15–C17 |
| E07 Quizzes | C18 |
| E08 Exams | C19–C21 |
| E09 Curriculum | C22 |
| E10 Scoring | C23–C26 |
| E11 Analytics | C27–C30 |
| E12 Exports | C31–C32 |

## T2 — Dependency graph and ordering

- [x] `blocked_by` for all 33 capabilities
- [x] Build order: foundations, then dependency, then screens unlocked, then core-loop weight
- [x] Priority P0–P3
- [x] Five delivery phases in `docs/tickets/ROADMAP.md`
- [x] Graph check: 0 cycles, 0 dependencies on a later phase, mermaid edges match the table

The five `Docs/Plan/` phases are the finished build. This roadmap is the next five phases for the gap backlog.

Stopped here. Say **continue** to start T3 (tickets, epic by epic, stopping after each epic). First epic is E00 Foundations.

### Order

| Phase | Capabilities | Priority mix |
|---|---|---|
| 1 Foundations | C00–C06 | 2 P0, 3 P1, 2 P2 |
| 2 Review load and library | C15, C16, C08, C09, C10, C11 | 4 P1, 2 P2 |
| 3 Mastery, exams, dashboard score | C22, C19, C27, C17, C24, C23, C31 | 1 P0, 4 P1, 2 P2 |
| 4 Generation, quizzes, transcript | C13, C12, C21, C18, C20, C26 | 2 P0, 1 P1, 2 P2, 1 P3 |
| 5 Sync copy, credits, analytics | C07, C14, C28, C29, C25, C30, C32 | 5 P1, 2 P2 |

## T3 — Tickets

E00 through E12 written. 45 tickets, T-001 through T-045. No L tickets. Every open gap id is on exactly one ticket. `analytics-9` is on none. `T-014` has an empty gap list. It is the DOCX and OCR remainder of `hint-ingest-stages`, and that id stays on T-013.

| Epic | Tickets | Gaps |
|---|---|---|
| E00 Foundations | T-001–T-008 | none |
| E01 Sync and devices | T-009 | library-4 |
| E02 Documents and ingestion | T-010–T-015 | library-1, library-5, subjects-6, library-2, hint-ingest-stages, subjects-4 |
| E03 Search and answers | T-016 | hint-ask-notes |
| E04 AI providers | T-017, T-018 | settings-9, settings-5 |
| E05 Credits | T-019, T-020 | settings-6, settings-7 |
| E06 Reviews and FSRS | T-021–T-025 | C15, C16, C17 gap lists in the ticket files |
| E07 Quizzes | T-026–T-028 | quizzes-3–quizzes-8 |
| E08 Exams | T-029–T-032 | settings-4, final-tests-1, overview-9, quizzes-2, final-tests-2, final-tests-4–7, hint-exam-rubric |
| E09 Curriculum | T-033–T-035 | overview-3, subjects-1, analytics-4, subjects-7, subjects-8, final-tests-3, analytics-8, overview-5, overview-6, overview-12 |
| E10 Scoring | T-036–T-039 | overview-4, subjects-3, overview-1, analytics-5, analytics-7, reviews-7 |
| E11 Analytics | T-040–T-043 | overview-10, reviews-1, quizzes-1, analytics-3, analytics-6, analytics-1, overview-11 |
| E12 Exports | T-044, T-045 | reviews-5, analytics-2 |

Defaults locked in the tickets, previously open:

- Credits do not expire. `reset_at` null. Auto-reload cannot be enabled.
- Knowledge score weights 0.4 recent accuracy, 0.4 mastery, 0.2 gold accuracy.
- Mastered: FSRS state `review`, stability >= 21 days, latest score >= `good_below`.
- In-exam rubric shows criterion names only. No satisfied count and no model answer until submit.
- Review minutes use 30 seconds per due card.
- Deck and analytics downloads are JSON. `GET /export` stays as it is.
- `encrypted` on sync status stays false.

T4 indexes (`tickets.json`, `BY-SCREEN.md`, coverage script) are not started.

## Implementation — phase 1

T-001 page envelope and idempotency store are in code. T-002 feature flags and `GET /flags` are in code. T-003 serves `GET /openapi.json` when `openapi_export` is on and generates `apps/web/src/lib/api-types.ts`. T-004 documents every route already in `routes/mod.rs`. T-005 job rows and `GET /jobs/{id}` are in code. T-006 writes `audit_log` when that flag is on. T-007 writes the five outbox events and marks them in-process. T-008 adds `cargo run -p api -- --seed`. Phase 1 is in code. T-010 stores source bytes, page count, and author, and serves `GET /library/summary` when `source_metadata` is on. Phase 2 is in code: T-011 import history, T-012 URL import, T-013 ingest stages, T-014 DOCX and OCR, T-015 subject taxonomy, T-021 review load, T-022 forecast and next batch, T-023 FSRS weights, T-024 optimize. Phase 3 is in code: T-025 flashcard ratings, T-029 exam date, T-030 readiness, T-033 mastered rule, T-034 syllabus, T-035 progress and weak topics, T-036 gold stats, T-037 knowledge score, T-040 retention series, T-044 deck export. Phase 4 is in code: T-016 cited answers, T-017 inference mode, T-018 gateway key, T-026 quiz progress/kinds, T-027 quiz scope/duration, T-028 quiz history/recommendation, T-031 test list, T-032 exam transcript, T-039 streak milestones. Phase 5 is in code: T-009 sync status/devices, T-019 credits plan, T-020 credits CSV, T-038 points breakdown, T-041 study time, T-042 reporting window, T-043 activity feed, T-045 analytics export. Gap backlog phases 1–5 complete; `analytics-9` stays a wiring-only note.

## T4 — Indexes and validation

Not started.
