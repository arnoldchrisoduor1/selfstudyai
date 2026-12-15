# 01 — UI/UX review (whole web app)

Paths are relative to the repository root. "Observed" means seen in the running app.

---

## Part A — Global problems

### A1. Fake data presented as real
Eight sections import placeholder modules from `apps/web/src/lib/placeholders/`:
`OverviewSection`, `SubjectsSection`, `SourcesSection`, `QuizzesSection`, `StudyHomeSection`,
`TestHistorySection`, `AnalyticsSection`, `SettingsSection` (plus `AiModelsPanel`, `StudyFsrsPanel`).
Fallbacks are used whenever an API field is missing, so real and fake values sit side by side.
Full inventory and removal plan: [07-real-data-loading-seed.md](./07-real-data-loading-seed.md).

**Rule for the overhaul:** a widget either shows real data, an honest empty state with one action, or is
not rendered. No sample strings, no invented percentages, no "design sample" fallbacks.

### A2. Loading states are indistinguishable from empty states
- Library initially renders **Files 0 · Cards 0 · Concepts 0 · "No documents match these filters"**, then
  jumps to real values (observed).
- Most sections show a three‑dot `Loader` in the middle of a blank page; layout shifts when data arrives.
- Long‑running work (ingestion, embedding, question generation, AI replies) has no progress narrative.

→ Standard: skeletons shaped like the final layout, shimmer, staged progress for jobs, streaming for AI
text. Spec in [07](./07-real-data-loading-seed.md#part-c--loading--animation-standard).

### A3. Information architecture is feature‑shaped, not learner‑shaped
Current sidebar: Overview, Subjects, Library, Quizzes, Reviews, Tutor, Final Tests, Analytics,
Settings, **Components** (a dev gallery shipped in production navigation).

Problems:
- Subjects and Library both list the same subjects/materials with different half‑views.
- "Reviews" routes to `/study/`, and the Reviews page also builds "practice" sessions — overlapping Quizzes.
- Nothing lets you drill from a subject into its topics, then into the questions, past quizzes and
  answers for one topic.

**Proposed navigation**

```
Home                      (today: what to do next, real progress)
Subjects                  (merged Subjects + Library → subject workspace)
  └─ Subject workspace    tabs: Syllabus · Materials · Practice history · Tests · Stats
       └─ Topic page      lesson (Tutor) · questions · your answers · reviews · source pages
Learn   → Tutor
Practice→ Quizzes · Reviews (due cards)
Assess  → Final tests
Progress→ Analytics
Settings
```

Remove **Components** from the sidebar; keep `/dev/components` reachable only in development builds.

### A4. Header bar
- **"Offline"** pill is always shown even with the local API up (observed). Show sync status only when
  signed in; otherwise show nothing or "Local".
- Every page logs `401 /auth/me` twice to the console. When not signed in, call it once and cache the
  anonymous result.
- "Add material" and "Start review" are global CTAs; "Start review" with 0 due cards should be disabled
  with a tooltip ("Nothing due — next review tomorrow 09:00").
- Global search ("Search notes and books") should open a command palette: topics, materials, questions,
  and "Ask your notes" in one place, with keyboard shortcut `/` or `Ctrl+K`.

### A5. Copy and terminology
Inconsistent and jargon‑heavy wording: "Consolidate Today's Memory Traces", "Corpus view: 2 active
readings", "Synced with vault", "synced notebooks", "Burst", "Grounding: Notes/Online", "Gold questions",
"Knowledge Score 250/1000". Proposal:

| Current | Use |
|---|---|
| Burst / Burst size | Question set / Set size |
| Grounding: Notes / Online | Questions from: My materials / General knowledge |
| Gold questions | Key questions (pinned) |
| Cards | Review cards (only in Reviews) |
| Corpus view / vault / notebooks | Materials |
| Chunk N | The step title (see Tutor) |

### A6. Visual design
- Dense dark UI with many 10–11px uppercase labels; low contrast `text-muted` on dark cards. Raise minimum
  body text to 14px, labels to 12px, and verify contrast ≥ 4.5:1 for muted text.
- Too many equal‑weight cards per page (Overview has 5 KPI cards + 3 side cards + chart + 3 bottom panels).
  Each page needs **one primary action** and at most 3–4 supporting facts above the fold.
- Long topic lists render as hundreds of wrapping pill buttons (Tutor shows ~100 for DDIA, ~570 for the ML
  book). Use a collapsible tree with search.
- Icons come from a Material Symbols font; when the font is slow the icon names appear as text
  ("menu_book", "dashboard") in the accessibility tree. Use inline SVG icons from one set, marked
  `aria-hidden`.

### A7. Accessibility
- Icon‑only buttons (pagination chevrons, theme toggle, more‑menu) need `aria-label`s; some have none
  (pagination "button [disabled]" without a name in the a11y tree).
- Disabled buttons with no explanation ("Preview scope", "Customize", "Show all", "View all 6 modules",
  "Practice" on difficult cards). Either implement or remove.
- Radio groups implemented as pill buttons must keep arrow‑key navigation.
- Reduced motion is honored in some components only; make it global.

### A8. Error handling
Generic "The API did not respond" everywhere. Use the API error body (`error`, `message`) and give a
specific next step: "Upload failed: file is 56 MB, limit 100 MB", "No AI provider key — add one in
Settings › AI providers", etc. Retry should exist on every data section.

---

## Part B — Page‑by‑page review

Each page: **does now** → **problems** → **redesign**.

### B1. Overview (`/overview`, `sections/OverviewSection.tsx`)
**Does now:** greeting, streak, "cards today" ring, 5 KPI cards, "Continue studying" subject cards,
next recommended batch, due‑queue card, upcoming final test, 7/30/90‑day chart, Ask your notes,
recent activity, weak topics.

**Problems (observed):**
- "Next recommended batch: *Consensus & Leader election — Raft log replication*" — placeholder.
- Subject cards show "48 / 65 flashcards · 4 notes" and "32 / 60 flashcards · 2 lecture PDFs" — placeholder.
- Subject chapter label for ML is "Front matter"; weak topic list shows "Front matter 0% accuracy".
- "2/10 cards today", "Knowledge Score 250 (+250)" with no explanation of what it measures.
- "Synced with vault" label while not signed in.
- Recent activity row "Review · 2" has no meaning; file names are shown raw (including
  "(z-library.sk, 1lib.sk…)").

**Redesign:**
1. **Today panel** (primary): one big CTA chosen by priority — due reviews → continue tutor topic →
   weak topic quiz → start next syllabus topic. Show why ("12 cards due, ~8 min").
2. **Continue learning**: last 3 topics with progress through the syllabus (topic N of M, % mastered),
   real counts from `/subjects/{id}/progress`.
3. **This week**: study time, questions answered, accuracy, streak — four numbers max, each linking to
   Analytics.
4. **Weak spots**: topics with lowest recent accuracy *excluding non‑study sections*, each with
   "Practice 5 questions".
5. **Upcoming test** only when one exists.
6. **Ask your notes** moves to the global command palette.
Remove Knowledge Score unless it gets a clear definition and a details popover.

### B2. Subjects (`/subjects`, `sections/SubjectsSection.tsx`)
**Does now:** subject cards with mastery, cards/notes counts, "Key syllabus modules", study/export
actions, category filter, sort, grid/list, KPI strip.

**Problems (observed, all from `placeholders/subjects.ts`):** "Active Study Vault 164 cards · 7 documents ·
14 quizzes", "Urgent Reviews 28 — Distributed Systems 14 due", "Gold 18 · 98.2%", categories
"Core Engineering (2) / Hardware & Circuits (1) / Archived (1)", modules "Consensus & Raft 88%",
"Op‑Amp & Frequency Response 61%", labels "Core CS · Advanced", "Hardware · Intermediate", avatar "ID".
"View all 6 modules" is disabled.

**Redesign — merge with Library into a Subject workspace:**
- **Subjects index:** card per subject with real data only: materials count, topics in syllabus,
  % syllabus covered, due cards, last studied, next action button. Create subject inline.
- **Subject workspace** (`/subjects/[id]`) with tabs:
  - **Syllabus** — collapsible topic tree (Part → Chapter → Section) with per‑topic status chips
    (Not started / Learning / Mastered / Needs review), question count, last score; row actions:
    *Learn* (Tutor), *Quiz*, *View questions*. Excluded sections (front/back matter) collapsed under
    "Not part of study" with an include toggle.
  - **Materials** — the subject's sources (what Library shows today), upload here, ingestion progress.
  - **Practice history** — every quiz/tutor/review session; drill into a session to see each question,
    your answer, the grade, the explanation and the source snippet.
  - **Tests** — final tests for this subject.
  - **Stats** — subject‑level charts.
- **Topic page** (`/subjects/[id]/topics/[topicId]`): summary, learning objectives, source pages,
  questions for the topic, your attempts, review card states, Start lesson / Quiz this topic.

### B3. Library (`/sources`, `sections/SourcesSection.tsx`)
**Does now:** KPI cards (files, cards, concepts, storage), "Core Curriculum Textbooks", upload panel
(subject select, dropzone, URL import, Generate questions, OCR), filterable table/grid, FSRS
auto‑tune controls, subjects breakdown, backup & sync.

**Problems:**
- Flash of zeros before load (observed).
- "Storage 56.2 MB of 1000.0 MB" — the 1000 MB quota is invented.
- "Concepts 570" is actually the number of topics (bookmarks), including Cover/Index.
- FSRS "Optimize weights / Auto‑tune" and "Configure FSRS thresholds" do not belong in a library.
- Raw filenames shown as titles.
- "Generate questions" checkbox is a hidden, all‑or‑nothing decision at upload time.
- Format filter offers "Slide Decks" though PPT is not supported.

**Redesign (becomes "Materials" inside a subject, plus a global "All materials" list):**
- Upload flow as a 3‑step sheet: **1 File → 2 Details** (title auto‑cleaned from PDF metadata, author,
  editable) **→ 3 Review syllabus** (detected chapters with front/back matter pre‑excluded; user can toggle).
  Question generation happens per topic later, not as a checkbox.
- Ingestion card with staged progress: Uploading → Extracting (page x/y) → Structuring → Embedding (batch
  x/y) → Ready; failure shows the stage and message with Retry.
- Material detail = reader (see [06](./06-source-snippets-minio.md)) with TOC on the left and pages on the right.
- Move FSRS controls to Settings › Reviews.

### B4. Source detail (`/sources/detail`, `sections/SourceDetailSection.tsx`)
Shows topics and chunks as text. Replace with the reader: TOC tree, page images, extracted text toggle,
"Learn this section" and "Quiz this section" per heading.

### B5. Quizzes (`/quizzes`, `sections/QuizzesSection.tsx`)
**Does now:** KPI header, resume banner, "Create a quiz" (Subject/Topic select that only lists subjects,
Source My notes/Online, Material select, count 5/10/20/Custom, types, focus Weak/Due/Everything,
application % slider, estimated duration, Generate & start), "Recommended for today", "Recent
assessment results".

**Problems (observed):** no topic selection; recommended cards list topics "Front matter", "Cover";
"Last score 72% / 61%", "All (42) Passed (38) Needs Retry (4) Simulations (6)" are placeholders while
"Showing 0 recorded assessments"; "Preview scope" and "Customize" disabled; "50% retained" header
undefined; "synced notebooks" copy.

**Redesign:** full spec in [04](./04-quizzes-tests-reviews.md#part-a--quizzes). Summary: topic‑tree scope picker,
presets, real history with per‑question drill‑down, single‑question runner with source snippet feedback.

### B6. Reviews (`/study`, `sections/StudyHomeSection.tsx`) and study session (`/study/session`)
**Does now:** daily session hero (New/Learning/Review counts), subject, grounding, study mode
(Practice/Due/Mixed), burst size, scope, target retention, burst vs full session, KPI cards, subject
queues, 7‑day forecast, difficult cards.

**Problems (observed):** "Difficult Cards" are placeholders (PBFT, phase margin, softmax underflow with
fake lapses/stability); "Retention Rate 50% +50 pts — on track for semester exam targets" and
"FSRS average stability 7.9 days" are not explained or are fallbacks; Practice/Due/Mixed + Grounding
makes Reviews a second quiz builder; "Resume notes · burst 5" label is cryptic.

**Redesign:** Reviews = only spaced‑repetition of cards that are due. One button "Review N due cards
(~M min)". Card UI: prompt → reveal → self‑rate (Again/Hard/Good/Easy with next interval preview) or
answer‑then‑grade for written cards. Real "Leeches" list from review logs. Details in
[04](./04-quizzes-tests-reviews.md#part-c--reviews-fsrs).

### B7. Tutor (`/tutor`, `sections/TutorSessionSection.tsx`)
**Problems (observed):** wall of ~100–570 topic pill buttons; "Resume ea0fff2b" (session id as label);
"Chunk 1…5" outline; canned replication text on a DQN passage; hyphenation artifacts; mid‑sentence
starts; "From notes" badge without book/page; Ask box is a plain textarea with "Send"; no progress or
end summary. Full redesign: [03-tutor.md](./03-tutor.md).

### B8. Final tests (`/tests`, `/tests/new`, `/tests/session`, `/tests/results`)
**Problems (observed):** hero card "Distributed Systems Final — Comprehensive examination covering
Consensus, Replication, and Fault Tolerance · 120 min · 35 questions · Saved progress on Question 14 ·
Resume saved test (Q14 of 35)" — all placeholder; "Syllabus coverage 0 of 101 topics" counts only one
source's topics; two builders ("Create a final test" inline and "Full builder"); question mix is a radio
(MCQ *or* written) while the label says "mix".

**Redesign:** [04](./04-quizzes-tests-reviews.md#part-b--final-tests).

### B9. Analytics (`/analytics`, `sections/AnalyticsSection.tsx`)
**Problems:** heavy placeholder use (`samplePoints: 14850`, "Distributed Systems 42.0 hrs", concept
mastery rows "Raft Consensus Algorithm 96%", "Two‑Pole Op‑Amp…"). Many charts for little data.

**Redesign:** four real views — *Time* (minutes/day, by subject), *Accuracy* (by topic, trend),
*Memory* (FSRS retention curve, due forecast, leeches), *Coverage* (syllabus topics started/mastered).
Each chart has an empty state "Answer 10 questions to see this".

### B10. Settings (`/settings`, `sections/SettingsSection.tsx`)
**Problems:** placeholder credit text ("Sufficient for ~840 quiz questions or 42 full chapter
summaries"), sample subjects in FSRS panel ("Raft Consensus Leader Leases", "Op‑Amps & Feedback");
"Mock" provider kind and "Ollama" visible; provider Test only checks chat, not embeddings; key/value
raw settings tab exposed.

**Redesign:** tabs *AI provider* (one form: base URL, key, chat model, embedding model, dims, **Test
chat** and **Test embeddings** buttons, live status), *Study* (daily goal, question mix, tutor depth),
*Reviews* (retention target, FSRS optimize), *Library* (upload limits, OCR), *Account & sync*.
Hide Mock/Ollama behind a "developer options" toggle; remove raw key/value editor from normal UI.

### B11. 404 and Components
404 is fine. Remove Components from nav (dev only).

---

## Part C — Shared component work (packages/ui)

| Component | Change |
|---|---|
| `Skeleton` | Add `SkeletonText`, `SkeletonCard`, `SkeletonTable`, `SkeletonTree`; shimmer; respect reduced motion |
| `Loader` | Keep only for inline button spinners |
| `TopicTree` (new) | Search, expand/collapse, checkboxes, status chips, virtualized for 500+ nodes |
| `SourceSnippet` (new) | Page image crop with highlight + "Open page" — see [06](./06-source-snippets-minio.md) |
| `ReaderDrawer` (new) | Right‑side drawer with page viewer and TOC |
| `QuestionRunner` (new) | One question per screen, keyboard shortcuts, feedback panel, confidence |
| `StreamingText` (new) | Renders token streams with caret and "stop" |
| `JobProgress` (new) | Multi‑stage progress with ETA and error state |
| `EmptyState` | Require an action prop; illustrations optional |
| `CitationList` | Replace chunk ids with "Book · Chapter · p. 412" + snippet |
