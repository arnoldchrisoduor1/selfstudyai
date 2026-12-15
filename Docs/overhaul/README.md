# Self Study AI — Web overhaul review

Scope: the **web app only** (`apps/web`, `packages/ui`) and the backend flows it depends on
(`crates/*`). Desktop is out of scope.

This review was produced by reading the code and by walking every page of the running app
(web on `:3010`, API on `:18080`) with two real books ingested:
*Designing Data‑Intensive Applications* (notes PDF) and *Hands‑On Machine Learning, 2nd ed.* (book PDF).

## Documents

| # | File | What it covers |
|---|------|----------------|
| 1 | [01-ui-ux-review.md](./01-ui-ux-review.md) | Global UI/UX problems, new information architecture, page‑by‑page review and redesign |
| 2 | [02-content-pipeline-topics-questions.md](./02-content-pipeline-topics-questions.md) | How topics, chunks and questions are created today; why you get "who is the author / ISBN" questions; the new pipeline |
| 3 | [03-tutor.md](./03-tutor.md) | Tutor today (chunks, Got it / Go deeper / Explain differently, checks) and a full redesign |
| 4 | [04-quizzes-tests-reviews.md](./04-quizzes-tests-reviews.md) | Quiz builder/runner, Final tests, Reviews (FSRS) — logic and UX redesign |
| 5 | [05-ai-prompts.md](./05-ai-prompts.md) | Every current AI prompt, what is wrong with it, and the proposed replacement prompts |
| 6 | [06-source-snippets-minio.md](./06-source-snippets-minio.md) | Storing originals in MinIO and showing the real PDF snippet behind every lesson, question and answer |
| 7 | [07-real-data-loading-seed.md](./07-real-data-loading-seed.md) | Removing all placeholder data and seed data, loading/animation standards |

## The ten things that matter most

1. **Placeholder data is mixed into real screens.** Overview, Subjects, Library, Quizzes, Reviews, Final
   Tests, Analytics and Settings import `apps/web/src/lib/placeholders/*`. You see "Consensus & Raft
   88%", "Op‑Amp & Frequency Response", "PBFT Quorum vs Paxos", "Distributed Systems Final — saved
   progress on Q14 of 35", "All (42) / Passed (38)", "Last score 72%". None of it is yours.
   → [07](./07-real-data-loading-seed.md)
2. **Topics are raw PDF bookmarks.** The ML book produced 571 flat topics including *Cover, Copyright,
   Table of Contents, Preface, How to Contact Us, Acknowledgments, Exercises ×19, Index, About the
   Author, Colophon*, plus a synthetic *Front matter* topic. Nothing classifies front/back matter.
   → [02](./02-content-pipeline-topics-questions.md)
3. **Upload question generation sends every chunk of the book but asks for 4–5 questions in one call.**
   The model answers from the first chunks it sees — the title/copyright pages. Real output for the ML
   book: *"Who is the author of the second edition…?"*, *"What is the ISBN…?"*, *"According to the
   Preface…"*. → [02](./02-content-pipeline-topics-questions.md), [05](./05-ai-prompts.md)
4. **The question bank still contains 13 `Mock question N … unique-topic-N` items** from the mock provider.
   → [07](./07-real-data-loading-seed.md)
5. **Tutor "Go deeper / Explain differently" can return canned text about database replication** no
   matter what you are studying (observed on a DQN passage). Template mode is chosen when
   `inference_mode` is off and is **frozen into the session at start**. → [03](./03-tutor.md)
6. **Tutor checks are not real questions.** Every check is an MCQ whose stem is the first 12 words of
   the passage and whose options are always *From the notes / Not in the notes / Unrelated / Skip this*,
   with "From the notes" always correct. → [03](./03-tutor.md)
7. **"Chunk 1 … Chunk 5"** is the tutor outline. Steps are the first 125 words of each ~500‑word chunk
   (truncation, not segmentation), often starting mid‑sentence, with PDF hyphenation ("exe‑ cute") and
   no book/chapter/page reference. → [03](./03-tutor.md), [06](./06-source-snippets-minio.md)
8. **Quizzes cannot pick a topic.** The "Subject / Topic" control only lists subjects; recommended
   cards show "Front matter / Cover" as topics. Tutor, Quizzes and Tests do not share one curated topic
   tree. → [04](./04-quizzes-tests-reviews.md)
9. **Loading looks like empty data.** Library first renders "0 files · 0 cards · No documents match"
   and then jumps to real numbers. Most sections use a three‑dot loader, not skeletons. → [07](./07-real-data-loading-seed.md)
10. **Library and Subjects are two half‑pages of the same thing.** They should become one drill‑down:
    Subject → Materials → Topics → Questions / Quizzes / Answers / Reviews. → [01](./01-ui-ux-review.md)

## Suggested delivery order

| Phase | Outcome | Main docs |
|-------|---------|-----------|
| **P0 — Honesty** | Delete placeholders and demo seed; purge mock questions; skeleton loaders; hide widgets that have no backing data | 07, 01 |
| **P1 — Content quality** | Section classification (front/back matter, exercises, solutions), syllabus confirmation step, hyphen/page‑span fixes, per‑topic concept extraction and question generation with a quality gate | 02, 05 |
| **P2 — Source of truth UI** | MinIO originals, page renders, chunk anchors; `SourceSnippet` and reader drawer used by Tutor, quiz feedback, Reviews, Ask | 06 |
| **P3 — Tutor rebuild** | AI lesson plans per topic, titled steps, real checks, new action set, chat with retrieval, tutor → reviews hand‑off | 03, 05 |
| **P4 — Practice & assessment** | Topic‑tree quiz builder, single‑question runner, results drill‑down, randomized blueprint tests, real Reviews card UI | 04 |
| **P5 — Navigation & polish** | Subject workspace (merged Library/Subjects), Overview from real data, Analytics rework, accessibility pass | 01 |

## How this was verified

- Ingested topics/questions were read from `GET /topics?source_id=…` and `GET /questions` on the running API.
- Every page was opened in the browser and compared against its section source file.
- Prompts are quoted from source in [05-ai-prompts.md](./05-ai-prompts.md).
