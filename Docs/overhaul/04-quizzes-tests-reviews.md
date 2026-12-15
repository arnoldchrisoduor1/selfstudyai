# 04 — Quizzes, Final tests and Reviews

Three different jobs that the app currently blurs together:

| Mode | Purpose | Unit | Feeds FSRS |
|---|---|---|---|
| **Quiz** | practise a chosen scope now | question set (5–20) | yes |
| **Final test** | simulate an exam, measure readiness | timed blueprint (20–60) | yes (lower weight) |
| **Reviews** | keep what you learned (spaced repetition) | due cards only | it *is* FSRS |

Today Reviews also builds practice sessions (Practice / Due / Mixed, Grounding, Burst size), which
duplicates Quizzes. Separate them.

---

## Part A — Quizzes

### A1. Today
- `POST /sessions` with subject, optional `topic_ids`, kinds, weak‑only, application %, minutes, burst size
  (`crates/api/src/routes/sessions.rs`, `crates/api/src/phase4.rs`).
- Questions delivered in bursts; generated on demand from retrieved chunks or taken from the bank.
- UI (`QuizzesSection.tsx`): **"Subject / Topic" only lists subjects**; Material select; My notes / Online;
  5/10/20/Custom; types; focus Weak/Due/Everything; application slider; "Generate & start".
- Recommended cards list topics "Front matter", "Cover"; scores and filter counts are placeholders.
- History shows "0 recorded assessments" next to "All (42)".

### A2. Quiz builder redesign

```
Create quiz
┌─────────────────────────────────────────────────────────────────────────────┐
│ Subject  [ ML and Deep Learning ▾ ]                                          │
│                                                                              │
│ Quick start:  (●) Weak spots   ( ) Continue syllabus   ( ) Whole chapter     │
│               ( ) Mixed review ( ) Custom                                    │
│                                                                              │
│ Scope                                   ┌ Summary ─────────────────────────┐ │
│ 🔍 search topics                        │ 3 topics · 41 questions in bank  │ │
│ ▾ Ch.4 Training Models        62% ●     │ 10 questions · ~12 min           │ │
│    ☑ Gradient Descent         40% ●     │ 6 MCQ · 4 written                │ │
│    ☑ Polynomial Regression    —         │ 3 new will be generated          │ │
│    ☐ Regularized Linear Models 81% ●    │                                  │ │
│ ▸ Ch.5 Support Vector Machines          │ [ Start quiz ]                   │ │
│ ▸ Not part of study (12)                └──────────────────────────────────┘ │
│                                                                              │
│ Questions  ( 5 ) (10) (20) (custom)   Types ☑ MCQ ☑ Written ☐ Flashcard     │
│ Difficulty ( Recall )( Understand )( Apply )( Mixed ✓ )                      │
│ Source     (● My materials) ( General knowledge on this topic )              │
└─────────────────────────────────────────────────────────────────────────────┘
```

- Topic tree with mastery chips and question counts; only `include_in_study` topics.
- Live summary shows bank vs to‑be‑generated, time estimate, type split.
- Presets fill the scope automatically; **Custom** opens the tree.
- "Due for review" focus moves to Reviews.

### A3. Quiz runner
- One question per screen, progress dots, timer optional.
- Keyboard: `1–4` choose, `Enter` submit/next, `S` show source, `?` hint (costs score).
- Optional confidence (Sure / Unsure / Guess) before submit → improves FSRS rating mapping.
- **Feedback panel** after each answer: correct/incorrect, explanation, for written answers the key
  points hit/missed, and the **source snippet** with page link ([06](./06-source-snippets-minio.md)).
- "Report question" (wrong, unclear, not in material) → flags question, excluded from future sets.

### A4. Results and history
- Results: score, per‑topic bar, time, list of questions with your answer vs correct, filter "Wrong only",
  "Retry wrong answers", "Add all wrong to Reviews" (already automatic — show it).
- History tab (also in Subject workspace › Practice history): table of sessions with date, scope, score;
  drill into any session to see each question/answer/explanation/source.
- Remove placeholder filters; real filters: All / Passed / Needs retry, by subject, by topic.

### A5. Selection logic
1. Build candidate pool = active questions for selected topics, excluding flagged, mock, front/back
   matter, and questions answered correctly in the last 24h.
2. Weight by (a) low mastery of the concept, (b) never seen, (c) due soon, (d) cognitive‑level target.
3. Ensure ≥1 question per selected topic when count ≥ topic count; no two questions on the same concept
   back‑to‑back.
4. Shortfall → generate per concept (see [02](./02-content-pipeline-topics-questions.md#b7-question-generation)), shown as
   "Generating 3 questions…" with streaming skeleton rather than blocking the start.

---

## Part B — Final tests

### B1. Today
- `pick_test_questions` (`crates/api/src/learning_services.rs`): pool = **all active subject questions**,
  optional topic filter, then `truncate(question_count)` — **first N, no shuffle, no blueprint**. The pool
  currently includes the mock questions and the front‑matter questions.
- Test answers do call `record_learning_outcome` (FSRS is updated).
- UI hero ("Distributed Systems Final… Q14 of 35") is placeholder; two builders exist.

### B2. Redesign
- **Exam setup** (one builder): subject, exam date (optional), duration, question count, **blueprint**
  auto‑computed from syllabus weight (pages/words per chapter) and editable as a table:

  | Chapter | Weight | Questions |
  |---|---|---|
  | Ch.2 End‑to‑End Project | 15% | 6 |
  | Ch.4 Training Models | 20% | 8 |
  | … | | |

- Cognitive mix (Recall / Understand / Apply / Analyze) as a stacked bar, not a single "Application %".
- Randomized selection per blueprint cell; generate missing questions before start (progress shown).
- Exam mode: fullscreen optional, flag for review, question palette, autosave, resume (real).
- Results: score vs pass mark, per‑chapter breakdown, time per question, readiness projection, list of
  wrong answers with sources, "Make a quiz from my mistakes".
- Readiness = rolling estimate from test + quiz accuracy per blueprint cell (explain the formula in a
  popover).

---

## Part C — Reviews (FSRS)

### C1. Today
- Learning outcomes → FSRS rating → card state + review log (`record_learning_outcome`).
- Due queue, forecast, next batch, retention series exist in the API.
- UI mixes due reviews with practice session builder; "Difficult cards" list is placeholder; retention and
  stability KPIs not explained; tutor template checks pollute card state.

### C2. Redesign
- **Reviews home:** "N cards due · ~M min" big button; next 7 days forecast bar; per‑subject due counts;
  "Leeches" (real: cards with ≥4 lapses from review logs) with "Rewrite card" / "Suspend".
- **Card types:**
  - *Concept card* (front: prompt/question, back: answer + source snippet). Self‑rated Again/Hard/Good/Easy,
    each button shows the next interval ("Good · 4d").
  - *MCQ card*: auto‑graded, rating inferred (correct+fast = Good/Easy, correct+slow/unsure = Hard,
    wrong = Again).
  - *Written card*: answer → AI grade with key points → suggested rating the user can override.
- **Card creation:** from tutor checks, quiz mistakes, and concepts mastered in tutor; user can also
  "Add to reviews" on any question.
- Settings › Reviews: retention target, daily new‑card limit, max reviews/day, optimize weights (moved from
  Library).

### C3. Cleanup
- Exclude/delete cards linked to template tutor checks (`prompt_version = 'tutor-template-1'`) and mock
  questions.
