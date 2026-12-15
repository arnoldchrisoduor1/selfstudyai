# Overhaul fixes — implemented log

Suggested order from the brief: placeholders/seed → content quality → source snippets → Tutor → quizzes/tests → navigation.

---

## Status

| Phase | Focus | Status |
|---|---|---|
| 1 | Remove placeholders, seed cleanup, loading/empty standards | done |
| 2 | Content pipeline (topics / questions) | done (lean) |
| 3 | Source snippets + MinIO PDF highlight | done (lean) |
| 4 | Tutor rebuild | done (lean) |
| 5 | Quizzes, tests, reviews | done (lean: topic scope + session UX) |
| 6 | Navigation + subject workspace | done |

---

## Phase 1 — Real data only

### Chosen solution

1. Delete `apps/web/src/lib/placeholders/` entirely.
2. Every widget shows live API data, an honest `EmptyState` with one action, or is not rendered.
3. Shared `SectionState` switches loading / empty / error / ready so first paint never looks like empty zeros.
4. Keep `ensure_initial_provider`; move `--seed` demo content out of the app binary (tests only).
5. One-off cleanup for mock / tutor-template leftover questions.b
6. ESLint `no-restricted-imports` for `@/lib/placeholders/*`.

### Done so far

- **Deleted** `apps/web/src/lib/placeholders/` (all 8 modules).
- **ESLint:** `apps/web/.eslintrc.json` blocks `@/lib/placeholders/*`.
- **Settings panels:** Removed `settingsPlaceholder` from `SettingsSection`, `AiModelsPanel`, and `StudyFsrsPanel`. Empty credit ledger and empty per-subject overrides use `EmptyState`; cycle/due/credits show API values or `—`.
- **Shared UI:** `EmptyState` optional `icon` and `action`; new `SkeletonCard`, `SkeletonText`, and `SectionState` in `packages/ui/src` with package exports.
- **`SubjectsSection`:** Live APIs only; skeletons on first paint; `EmptyState` + New subject CTA; no vault/urgent/gold sample modules.
- **`SourcesSection`:** Bytes-only storage when flagged; empty library → `EmptyState` (“Upload a book”); no fake 1000 MB quota.
- **`OverviewSection`:** Layout skeleton + `Loader`; metrics use API or `—`; honest empty widgets; removed “Synced with vault”.
- **`QuizzesSection`:** Live sessions only; filters from real counts; empty history → `EmptyState`.
- **`StudyHomeSection`:** Difficult cards from due-queue only; `EmptyState` “No difficult cards”.
- **`TestHistorySection`:** No Q14 resume fake; empty list → `EmptyState`.
- **`AnalyticsSection`:** No sample topics/points; API or `EmptyState` per widget.
- **Backend B1 — seed CLI removed:** `cargo run -p api` ignores `--seed`. `seed.rs` kept for integration tests only.
- **Backend B2 — mock/tutor-template cleanup:** Startup `cleanup_v1_done` deletes mock/tutor-template questions + orphans.
- **Providers UI:** Mock and Ollama kinds hidden unless Developer options is on.
- **Header A4:** Sync chip shows **Local** when API up and signed out (not permanent Offline); `/auth/me` cached when anonymous; Start review disabled with “Nothing due” when `due_today === 0`.
- **Nav:** Removed **Components** from sidebar; `/dev/components/` URL-only.
- **Overview chart fix:** `PointsChart` `flatMap` now receives `index` (was runtime `ReferenceError`).

---

## Phase 2 — Content quality

### Chosen solution (lean first slice)

1. Deterministic topic `role` + `include_in_study` at ingest (front/back matter excluded).
2. Tutor / topic lists filter to `include_in_study = true`.
3. Cheap hyphenation repair in chunk text.
4. Defer concepts table, LLM outline call, syllabus confirm UI, and full re-chunk to later slices.

### Done so far

- **Core:** `TopicRole` + `classify_topic_tree` in `crates/core/src/topic_role.rs`.
- **Storage:** `topics.role` / `topics.include_in_study` columns + entity mapping.
- **Ingest:** section classification wired; API topic list supports study-only filter.
- **Tutor start:** `weak_or_first_topic` lists study-only topics.
- **Hyphenation:** `repair_hyphenation_linebreaks` in ingest chunk path.
- **Questions:** meta-book stem filter; startup reclassify + purge for excluded topics.
- **Questions (prompts):** `PROMPT_VERSION` → `qgen-v2`; notes/online generation system prompts aligned with overhaul P3 (meta-book ban, MCQ distractor rules, cognitive-level guidance, chunk citations in materials mode); online mode de-emphasizes trivia/war-stories; written grading prompt uses key-point rubric, partial credit, learner-facing feedback mapped to `corrections` / `additions` / `missing_points`; learner answer wrapped in untrusted block when grading.

---

## Phase 3 — Source snippets

### Chosen solution (lean)

1. `BlobStore` trait; `local` default (FILES_DIR); optional `s3` for MinIO later.
2. Lazy page render + `GET /sources/{id}/pages/{n}` (stream local or redirect/presign).
3. `SourceSnippet` UI + wire into Tutor / quiz feedback when chunk page_ref exists.
4. Full anchors/MinIO compose can follow; ship local path first so UI is identical.

### Done so far

- **`BlobStore`** in `crates/storage/src/blob.rs`: `local` default (`FILES_DIR` layout); `BLOB_BACKEND=s3` stub errors until MinIO wiring.
- **Upload path** uses `BlobStore` (`jobs.rs` persist + resume read; source delete removes blob tree).
- **`GET /sources/{id}/pages/{n}`** lazy PDFium render (1.5× width PNG), cache at `{source_id}/pages/{nnnn}.png`, stream bytes.
- **`GET /chunks/{id}/anchor`** returns `source_id`, titles, `page_ref`, and parsed `page_start` / `page_end` from `Page N`.
- **UI:** `SourceSnippet` in `packages/ui`; tutor right column + quiz feedback via `useChunkSourceSnippet`.
- **Deferred:** MinIO compose, presigned URLs, thumb endpoint, anchor rects, `ReaderDrawer`.

---

## Phase 4 — Tutor

### Chosen solution (lean)

1. Kill canned DDIA template prose; show source text + “AI explanations unavailable — add a provider in Settings” when no provider.
2. Re-evaluate `model_mode` on each tutor action from live flags/providers (not session-start freeze).
3. Replace fake MCQ checks: AI-generated question when inference is on; otherwise written recall (`tutor-check-recall`) with **no FSRS** (no `tutor-template-1`).
4. Outline step titles from passage text; topic picker search + study-only topics; resume by **topic title + step x/y + relative time**.
5. **Deferred:** full lesson-plan JSON + cache, MinIO page side panel, streaming Ask (overhaul `03-tutor.md` Part B).

### Done so far

- **Backend (`tutor_flow.rs`):** Removed `template_deeper` / `template_reteach` / `template_chat_reply_text`; `ai_unavailable_source_text` for deeper, reteach, Ask. `sync_model_mode` on act, answer, chat, effects. `make_check_question` → `questions::generate_burst` (size 1) or `make_recall_check`; skip `record_learning_outcome` for `tutor-check-recall`. `view`: `topic_title`, `outline[].title`, `model_mode`, `ai_available`. `list_sessions`: `topic_title`, `outline_step`, `outline_total`.
- **UI:** `TutorSessionSection` search/filter, scrollable topic list, resume cards, `ProgressRail` + header use API titles, AI-unavailable banner. `api-client` types updated.
- **Tutor topic picker:** `TutorTopicPicker` tree dropdown; front/back/solutions/exercises out of lesson list; **Challenges found** → Practice quiz with `topic_id` / `topic_ids`.
- **Tests:** Mock inference for gate/points flows; `tutor_go_deeper_uses_source_not_canned_template` regression.

---

## Phase 5 — Quizzes / tests / reviews

### Chosen solution (lean)

Quiz builder scope from the subject topic tree (`listTopics` + `getSyllabus` + `listQuestions` bank counts); pass `scope.topic_ids` through existing `POST /sessions`. Runner stays burst API with clearer single-question progress (dots + “Question N of M”).

### Done so far

- **Schema:** Migration `m20251215_013_topic_study_flags` adds `role` and `include_in_study` on `topics` (defaults `core` / `true`).
- **Domain:** `TopicRole` + `classify_topic_tree` in `study_core` (title rules, page-text ISBN/© signals, preface child inheritance).
- **Ingest:** `section_classify` after parse; `repair_hyphenation_linebreaks` in chunk path; pipeline persists role flags on `NewTopicRow`.
- **API:** `GET /topics?study_only=true`; tutor first/weak topic, phase3 `topic_facts`, and burst chunk loading skip non-study topics.
- **Web:** Tutor, test builder, study home, analytics call `listTopics(..., studyOnly)`; source detail keeps full tree.
- **Questions:** `is_meta_book_stem` filter in `generate_burst`; startup `topic_study_flags_v1` reclassifies legacy topics and purges meta-book / excluded-topic questions.
- **Quizzes UI:** `QuizTopicScopePicker` on Create quiz — searchable tree, checkboxes, `include_in_study` vs “Not part of study”, mastery badges from syllabus, bank counts from active questions; summary card + `topic_ids` on start.
- **Session UI:** `BurstProgress` quiz headline/step dots; MCQ keys `1–9` in `StudySessionSection`.
- **Deferred:** quick-start presets, confidence rating, post-answer source panel, results/history tables, final-test blueprint, reviews builder split, `concepts` table, MinIO snippets, full B7 validator.

---

## Phase 6 — Navigation + subject workspace

### Chosen solution

1. Learner-shaped sidebar: **Home**, **Subjects**, grouped **Learn** (Tutor), **Practice** (Quizzes, Reviews), **Assess** (Final tests), **Progress** (Analytics), **Settings**; remove top-level Library and dev Components (URL-only).
2. Subject workspace at `/subjects/detail/?id=` (static export pattern) with tabs: Syllabus, Materials, Practice history, Tests, Stats.
3. `/sources/` stays reachable as **All materials** across subjects; per-subject materials live in the workspace Materials tab.
4. Subject index cards open the workspace; syllabus uses `getSyllabus` / `listTopics` with Learn → Tutor and Quiz → `/quizzes/?subject_id&topic_id`.

### Done so far

- **`nav.ts`:** Home label; Library removed; Learn / Practice / Assess / Progress groups.
- **`Sidebar` / `_app`:** Optional group headings in the nav.
- **`pages/subjects/detail.tsx` + `SubjectWorkspaceSection`:** Five tabs, real APIs, `SectionState` / `EmptyState` / upload via `MaterialUploadPanel`.
- **`SubjectSyllabusTree`:** Collapsible tree, excluded “Not part of study”, Learn / Quiz row actions.
- **`SubjectsSection`:** Card title navigates to workspace.
- **`QuizzesSection` / `TutorSessionSection`:** Deep-link query presets for subject + topic.
- **`/sources/`:** Page title “All materials”; section header de-emphasizes “Library” branding.
