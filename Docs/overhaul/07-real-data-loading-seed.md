# 07 — Real data only, no seed data, and loading/animation standards

---

## Part A — Placeholder data inventory (remove all)

Placeholder modules (`apps/web/src/lib/placeholders/`) and where they leak into the UI:

| Module | Imported by | Fake values observed in the running app |
|---|---|---|
| `overview.ts` | `OverviewSection` | "Consensus & Leader election — Raft log replication" batch; subject cards "48 / 65 flashcards · 4 notes", "32 / 60 flashcards · 2 lecture PDFs"; knowledge scale 1000; upcoming "Distributed Systems Final"; "42 cards mastered" |
| `subjects.ts` | `SubjectsSection` | "Active Study Vault 164 · 7 documents · 14 quizzes"; "Urgent Reviews 28 · Distributed Systems 14 due"; "Gold 18 · 98.2%"; categories "Core Engineering / Hardware & Circuits / Archived"; modules "Consensus & Raft 88%", "Vector Clocks", "Byzantine FT", "Op‑Amp & Frequency Response", "Phase Margin & Bode Plots"; labels "Core CS · Advanced", "Hardware · Intermediate" |
| `library.ts` | `SourcesSection` | storage quota "of 1000.0 MB" |
| `quizzes.ts` | `QuizzesSection` | "Last score 72% / 61% / 94%"; filters "All (42) Passed (38) Needs Retry (4) Simulations (6)"; sample results "Byzantine Fault Tolerance & PBFT Quorums", "Two‑Phase Commit vs Raft" |
| `reviews.ts` | `StudyHomeSection` | Difficult cards "PBFT Quorum vs Paxos Quorum", "Second‑pole phase margin formula", "Softmax gradient underflow" with fake lapses/stability |
| `final-tests.ts` | `TestHistorySection` | "Distributed Systems Final — Comprehensive examination…", "120 min · 35 questions", "Saved progress on Question 14 · Resume (Q14 of 35)" |
| `analytics.ts` | `AnalyticsSection` | `samplePoints: 14850`; "Distributed Systems 42.0 hrs"; concept rows "Raft Consensus Algorithm 96%", "PBFT & Byzantine Quorums 71%", "Two‑Pole Op‑Amp Frequency Compensation 68%" |
| `settings.ts` | `SettingsSection`, `AiModelsPanel`, `StudyFsrsPanel` | "Sufficient for ~840 quiz questions or 42 full chapter summaries"; sample subjects "Raft Consensus Leader Leases", "7 cards due today · Op‑Amps & Feedback" |

Hardcoded copy in sections (not in placeholder files): "Synced with vault" (`OverviewSection.tsx`),
"synced notebooks" (`QuizzesSection.tsx`), "Offline" header pill.

### A1. Removal rules
1. Delete `apps/web/src/lib/placeholders/` entirely; the build must fail if anything still imports it.
2. For each widget decide: **backed** (real endpoint exists), **needs endpoint** (add it), or **remove**.
3. Empty data → `EmptyState` with one clear action ("Upload a book", "Answer 10 questions to unlock this").
4. Never show a derived number without its source (e.g. "Knowledge Score") unless a popover explains the formula.
5. Lint rule (ESLint `no-restricted-imports`) for `@/lib/placeholders/*`.

### A2. Widgets that need a real endpoint

| Widget | Endpoint to add / use |
|---|---|
| Subject card counts (materials, topics, questions, due) | `GET /subjects/{id}/summary` |
| Syllabus modules with mastery | `GET /subjects/{id}/syllabus` (topic tree + mastery per topic) |
| Quiz history with scores and filters | `GET /sessions?kind=quiz&subject_id=&status=` |
| Difficult cards / leeches | `GET /reviews/leeches` from review logs |
| Storage usage | `GET /library/summary` (bytes only; no invented quota) |
| Next recommended action | `GET /home/next` (due → continue tutor → weak topic → next syllabus topic) |
| Study time by subject | existing `/analytics/study-time` |

---

## Part B — Seed and mock data

### B1. What exists today
- **Startup (`crates/api/src/main.rs`)** — always:
  - `ensure_initial_provider`: inserts the OpenRouter provider (no key) when no provider exists. **Keep.**
  - `enable_all_flags` when `FLAGS_ENABLE_ALL=1`. **Keep (dev).**
- **`cargo run -p api -- --seed`** (`crates/api/src/seed.rs`): local profile "Seed", a subject from
  `crates/ingest/tests/fixtures/sample.md`, its topics/chunks, 4 demo questions, and
  `ensure_tutor_topics` ("Tutor rivers", "Tutor gate" with synthetic passages). **Remove from the app
  binary**; keep only as a test fixture helper under `#[cfg(test)]`/integration tests.
- **Database leftovers in the current `data/selfstudy.db`:**
  - provider row "Mock" (kind `mock`) — recreated by older startup code; delete in Settings.
  - 13 questions `Mock question N (level): unique-topic-N — what is the key idea?` — delete.
  - 5 ML‑book questions about author/ISBN/preface — delete.
  - Tutor template check questions (`prompt_version = 'tutor-template-1'`) and their card states — delete.

### B2. Clean‑up migration (one‑off)

```sql
DELETE FROM questions
 WHERE stem LIKE 'Mock question %'
    OR generated_by LIKE 'mock%'
    OR prompt_version = 'tutor-template-1';
-- then delete orphaned attempts / card_states / review_logs for those question ids
```
Ship as a migration guarded by a setting `cleanup_v1_done` so it runs once. Also hide the `mock` and
`ollama` provider kinds in the UI unless developer options are on.

---

## Part C — Loading & animation standard

### C1. States every data section must implement

| State | UI |
|---|---|
| `loading` (first load) | Skeleton matching final layout (same grid, card heights, table rows) with shimmer |
| `refreshing` | Keep content, thin progress bar at the top of the section, dim 10% |
| `empty` | `EmptyState` with icon, one sentence, one primary action |
| `error` | Inline error with API message, Retry button, request id in details |
| `partial` | Show available widgets; failed widget shows its own inline error |

Never render zeros or "No documents" before the first response resolves (Library bug).

### C2. Long‑running work

| Work | Indicator |
|---|---|
| Upload | byte progress bar with speed |
| Ingestion | `JobProgress` stepper: Upload ▸ Extract (page x/y) ▸ Structure ▸ Embed (batch x/y) ▸ Ready, with ETA; poll `/jobs/{id}` or SSE |
| Question generation | "Generating 6 questions…" with question‑card skeletons filling in as each arrives |
| Tutor lesson plan | outline skeleton; step titles appear one by one |
| AI text (tutor, ask, feedback) | `StreamingText` with blinking caret and Stop |
| Grading | "Grading…" shimmer on the feedback panel (target < 3 s) |

### C3. Motion
- Page/section enter: 150–200 ms fade + 4px rise (`reveal-up` already exists in `globals.css`); stagger
  list items 30 ms, max 8 items.
- Skeleton shimmer: 1.2 s linear infinite gradient.
- Answer feedback: correct = brief green pulse; incorrect = gentle shake (≤ 150 ms).
- Progress rings/bars animate value changes over 400 ms.
- Respect `prefers-reduced-motion` globally: disable shimmer/stagger/shake, keep opacity fades ≤ 100 ms.
- Implementation: Tailwind `motion-safe:` variants + CSS keyframes in `packages/ui`; no animation library needed.

### C4. Shared building blocks (packages/ui)
`Skeleton` (base), `SkeletonText`, `SkeletonCard`, `SkeletonTable`, `SkeletonTree`, `SkeletonChart`,
`JobProgress`, `StreamingText`, `InlineError`, `SectionState` (switches on the five states above).
Each page section wraps its body in `SectionState` so behaviour is uniform.
