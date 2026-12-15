# 02 — Content pipeline: topics, chunks and questions

How a book becomes topics, chunks and questions today, why the results are poor, and the pipeline
that should replace it.

---

## Part A — What happens today

```
upload PDF ──► PDFium text per page ──► topics = PDF bookmarks ──► chunks (~500 words, 50 overlap)
                                                                     │
                                                                     ├─► embeddings
                                                                     └─► (if "Generate questions" ticked)
                                                                          one AI call, ALL chunks, 4 questions
```

### A1. Topics
- `crates/ingest/src/parser/pdf.rs` turns **every PDF bookmark into a topic** (blank titles become
  "Section"). Bookmark parent = topic parent.
- If the first bookmark starts after page 1, a synthetic **"Front matter"** topic owns the leading pages.
- If a PDF has no usable bookmarks, every page becomes a topic called **"Page N"**.
- `crates/ingest/src/pipeline.rs` sets `is_core = false` for **every** topic.
- There is **no** classification of cover, copyright, TOC, preface, acknowledgments, "how to contact
  us", exercises, solutions, index, about the author, colophon.

**Observed for *Hands‑On ML*:** 571 topics, starting *Front matter → Cover → Copyright → Table of
Contents → Preface → The Machine Learning Tsunami → … → Changes in the Second Edition → Other Resources →
Conventions Used in This Book → Code Examples → Using Code Examples → O'Reilly Online Learning → How to
Contact Us → Acknowledgments*, then 19 × "Exercises", "Thank You!", "Appendix A. Exercise Solutions" with
19 children, "Index", "About the Author", "Colophon".

That is why the tutor lists preface subsections such as "The Machine Learning Tsunami" as study topics,
and quizzes show "Front matter" / "Cover" as topics.

### A2. Chunks
- `crates/ingest/src/chunk.rs`: ~500 whitespace tokens, 50 overlap, sentence‑boundary preference.
- A chunk inherits the **section's** `page_ref` ("Page N" of the section start), not the pages it spans.
- Line‑break hyphenation is not repaired ("exe‑ cute", "approxi‑ mate" observed in tutor).
- Chunks can start mid‑sentence because of overlap windows.
- No character offsets or page coordinates are stored, so the UI cannot show where text came from.

### A3. Questions on upload
`crates/api/src/jobs.rs::generate_questions`:
- loads **all chunks of the source** (thousands for a book),
- asks for **4 questions** (`burst_size: 4`) with the default cognitive mix,
- marks every chunk `is_core_topic: false`,
- sends every chunk as an untrusted block in **one prompt** (`crates/questions/src/generate.rs`).

A 500‑page book overflows any useful context; providers truncate or the model anchors on the first
blocks — title page, copyright, preface. **Observed questions for the ML book (all 5):**

1. *Who is the author of the second edition of Hands‑On Machine Learning…?*
2. *What is the ISBN listed for the second edition of the book?*
3. *According to the Preface, what best describes Keras?*
4. *If you are using TensorFlow and want Keras with support for advanced features…*
5. *Based on the second edition's stated objectives, why did the author migrate…*

Also in the bank: 13 `Mock question N (level): unique-topic-N — what is the key idea?` rows from the mock
provider — still served to quizzes.

### A4. Questions during study
- Quiz/Review sessions generate "bursts" from retrieved chunks; topic scope is optional and often the
  first topic (front matter).
- Tutor checks are template MCQs (see [03](./03-tutor.md)).
- No notion of **concept** or **learning objective**: questions are tied to a chunk and a topic only,
  so coverage cannot be measured and duplicates are only caught by embedding similarity.

---

## Part B — Target pipeline

```
Upload
  │
  ▼
1 Extract     PDFium: text + char boxes per page, metadata, bookmarks
  │           repair hyphenation, normalize ligatures/quotes, drop running headers/footers
  ▼
2 Structure   outline = bookmarks ∪ detected headings
  │           classify every section: role ∈ {front, core, exercises, solutions, appendix, back}
  │           build study units (chapter → sections), merge tiny sections, split huge ones
  ▼
3 Confirm     UI "Review syllabus" (pre‑excluded front/back matter, editable)
  ▼
4 Chunk       section‑aware chunks with page span + char offsets + bbox anchors
  │           embeddings (already batched)
  ▼
5 Understand  per study unit (lazy or background): summary, learning objectives, key concepts
  ▼
6 Questions   per concept: generate → validate → dedupe → store with concept_id
              coverage targets per unit; generated on first use and topped up in background
```

### B1. Extraction fixes (cheap, high value)
- Join `word-\nword` → `wordword` when the joined form is in a dictionary or the fragment is lowercase.
- Normalize ligatures (ﬁ, ﬂ), smart quotes, non‑breaking spaces (the ML book contains `\u00a0` in
  "Chapter 1").
- Keep paragraph breaks; keep headings as markdown headings inside the section text.
- Record for every page: text with char offsets and PDFium char rectangles (for highlights, see [06](./06-source-snippets-minio.md)).

### B2. Section classification
Two layers; the first is free and catches >90% of cases.

**Rules (deterministic):**

| Signal | Role |
|---|---|
| Title matches `^(cover|title page|copyright|table of contents|contents|dedication|foreword|preface|about this book|how to contact us|acknowledg(e)?ments?|conventions used|using code examples|o'reilly online learning|safari)` | `front` |
| Title matches `^(index|about the author|about the authors|colophon|bibliography|references|glossary|thank you)` | `back` |
| Title `^exercises?$` / `^problems$` / `^questions$` | `exercises` (keep, attach to parent chapter) |
| Title matches `exercise solutions|answers to exercises|solutions` or parent is such an appendix | `solutions` (keep for grading, never teach directly) |
| `^appendix` | `appendix` (included but not core by default) |
| Page text contains `ISBN`, `©`, `All rights reserved`, `Printed in`, `Library of Congress`, edition history | `front` |
| Page is mostly dot leaders + page numbers | `front` (TOC) |
| Page is mostly `term, 12, 45–47` lines | `back` (index) |
| Section before the first "Chapter 1"/"Part I" and < 5% of pages | `front` |

**LLM refinement (one call per book, ~2–4k tokens):** send the outline (titles, depth, page counts, first
200 characters of each section) and ask for `role`, `is_core`, and merge suggestions. Prompt in
[05-ai-prompts.md](./05-ai-prompts.md#p1-outline-classification). Rules win when confident; the LLM
handles odd titles like "The Machine Learning Tsunami" (preface subsection → `front`).

### B3. Study units
- Unit = chapter (or top‑level heading for notes). Sections become sub‑topics.
- Merge sections < 150 words into their neighbour; split sections > 4,000 words at sub‑headings.
- Parts ("Part I. The Fundamentals…") are grouping nodes only — not studyable.
- Store on `topics`: `role`, `include_in_study`, `depth`, `page_start`, `page_end`, `word_count`,
  `summary`, `objectives_json`, `status` (`draft|confirmed`).

### B4. Syllabus confirmation UI
After structure, show the tree with excluded sections collapsed under "Not part of study (front matter,
index…)". User can toggle include, rename, merge. Default is accepted automatically after 10 seconds or
on "Looks good" so it never blocks.

### B5. One topic tree everywhere
Tutor, Quizzes, Final tests, Reviews, Overview "weak topics" and Analytics must read the same
**confirmed, included** topic tree (`include_in_study = true`). Today:
- Tutor lists all topics of all sources for the subject.
- Quizzes cannot select topics at all.
- Weak‑topic calculation includes "Front matter".

### B6. Concepts and learning objectives
For each unit (on first study or in background after ingest):
- 3–7 learning objectives ("Explain why stochastic GD can escape local minima").
- 5–20 key concepts, each with a one‑line definition and the chunk ids that support it.

Questions are generated **per concept**, so we can track mastery per concept, guarantee coverage, and
avoid near‑duplicates by construction.

### B7. Question generation
- **Input:** one concept + its supporting chunks (≤ 3k tokens) + unit summary + existing stems for that
  concept.
- **Output:** 2–4 questions of different cognitive levels, schema‑validated (JSON schema / structured
  output).
- **Quality gate** (rules + cheap validator call):
  - reject stems about the book itself: author, edition, ISBN, publisher, preface, page numbers,
    "according to the notes/passage/preface", chapter numbers;
  - reject questions answerable without the material (pure trivia) in "My materials" mode;
  - MCQ: 4 options, one correct, distractors plausible and same length class, no "all of the above";
  - written: model answer 1–4 sentences + 2–5 key points for grading;
  - every question cites ≥1 chunk id from the provided set.
- **Budget:** generate lazily (first time a unit is studied: ~8–15 questions), top‑up in background
  when the bank for a concept drops below 3 unseen questions.
- Upload checkbox "Generate questions" is removed.

### B8. Data clean‑up
- Delete questions where `generated_by` starts with `mock` or stem starts with `Mock question`.
- Delete/flag questions whose topic role is `front|back` or whose stem matches the reject list.
- Re‑run structure + classification for existing sources (no re‑upload needed for topics, but chunks
  need re‑chunking for hyphenation/page spans — re‑ingest is simpler).

### B9. Schema additions (summary)

| Table | New columns |
|---|---|
| `topics` | `role`, `include_in_study`, `depth`, `page_start`, `page_end`, `word_count`, `summary`, `objectives_json`, `status` |
| `chunks` | `page_start`, `page_end`, `char_start`, `char_end`, `anchors_json` (page → rects) |
| `concepts` (new) | `id`, `topic_id`, `name`, `definition`, `chunk_ids_json`, `position` |
| `questions` | `concept_id`, `difficulty`, `key_points_json`, `quality_flags_json` |
| `source_pages` (new) | `source_id`, `page`, `object_key`, `width`, `height` (see [06](./06-source-snippets-minio.md)) |
