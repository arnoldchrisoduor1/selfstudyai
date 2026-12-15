# 03 — Tutor: current behaviour and redesign

---

## Part A — How it works today

### A1. Start
`POST /tutor/sessions {subject_id, topic_id?}` (`crates/api/src/tutor_flow.rs`).
- No topic → `weak_or_first_topic`: weakest topic, else **the first topic of the first source** — for a
  book that is "Front matter" or "Cover".
- Topic list in the UI = every topic of every source in the subject, rendered as pill buttons.

### A2. Outline ("Chunk 1 … Chunk N")
`build_outline` makes **one step per stored chunk** of the topic and keeps only the **first
`chunk_words` words (default 125)**. A ~500‑word chunk loses ~75% of its text. Steps are labelled
`Chunk {n}` in `TutorSessionSection.tsx`.

### A3. Actions
| Button | Server behaviour |
|---|---|
| **Got it** | advance to next chunk; after N chunks serve a check; at the end evaluate the gate |
| **Go deeper** | same chunk, `depth+1` (capped), AI or template "deeper" text |
| **Explain differently** | reteach (capped), AI or template analogy |
| **Skip topic** | end topic |
| Check answer / skip check | grade, maybe reteach, advance |
| Ask | chat about the current step |

### A4. Template mode (the "replication" text)
`model_mode()` returns `"template"` when the `inference_mode` flag is off, and the mode is **stored in the
session state at start**. In template mode:

- *Go deeper* → `template_deeper`: "Why it matters: copies on more than one machine let the system keep
  serving when a single node dies… replication alone is not enough."
- *Explain differently* → `template_reteach`: "think of the same notebook kept in several desks…"
- *Ask* → `template_chat_reply_text`: "replication copies data, but the system must still detect outages…"

These were written for the DDIA demo. **Observed:** on a Deep Q‑Learning passage, *Go deeper* printed
the replication paragraph. Sessions started before flags were enabled keep doing this forever.

### A5. Checks
`make_check_question` creates an MCQ:
- stem: `"{level} check: {first 12 words of the chunk}"` or `"Apply this idea: …"`
- options: **From the notes / Not in the notes / Unrelated / Skip this**
- correct: always **From the notes**

These checks measure nothing, yet their results feed FSRS via `record_learning_outcome`, polluting
review scheduling.

### A6. References
Provenance badge "From notes" + chunk id in citations. No book title, chapter, page, or original layout.

### A7. Observed UI issues
- ~100 (DDIA) / ~570 (ML) topic pills; no tree, no search, no status.
- "Resume ea0fff2b" — session id as label.
- Mid‑sentence starts ("from then on. To estimate…"), hyphenation ("exe‑ cute").
- No lesson title, objective, progress %, time estimate, or end‑of‑topic summary.
- Ask box is a plain form below the lesson; answers are not streamed.

---

## Part B — Redesign

### B1. Principles
1. **Teach a topic, not chunks.** The tutor follows a lesson plan built from the topic's sections.
2. **Always grounded and always shown.** Every step shows the real page snippet it is based on.
3. **Active recall every 2–3 steps** with real questions, graded, feeding Reviews.
4. **No canned content.** If no AI provider is available, show the source text itself and say
   "AI explanations unavailable — add a provider in Settings". Never substitute unrelated prose.
5. **Mode is evaluated per request**, not frozen in the session.

### B2. Lesson plan (generated once per topic, cached)
Built when a topic is first opened (stream a skeleton while generating):

```json
{
  "topic_id": "…",
  "title": "Gradient Descent",
  "objectives": ["Explain…", "Compare batch, stochastic and mini‑batch GD", "Choose a learning rate"],
  "prerequisites": ["Linear Regression cost function"],
  "steps": [
    {
      "id": "s1",
      "title": "Why iterative optimisation?",
      "kind": "explain",            // explain | example | derive | compare | recap
      "key_terms": ["cost function", "gradient"],
      "anchors": [{"chunk_id": "…", "page": 118}],
      "check_after": false
    },
    { "id": "s2", "title": "The learning‑rate trade‑off", "kind": "explain", "anchors": [...], "check_after": true },
    …
  ],
  "estimated_minutes": 18
}
```

- 4–10 steps per topic, each with a human title.
- Steps are generated text grounded in their anchors (explanation in the learner's language), with the
  original passage available one click away.
- Stored in `tutor_lesson_plans` keyed by topic + prompt version; regenerate on demand.

### B3. Step screen layout

```
┌───────────────┬───────────────────────────────────────────────┬─────────────────────┐
│ Lesson        │  Step 3 of 7 · The learning‑rate trade‑off     │  Source             │
│ ✓ Why iter…   │  ───────────────────────────────────────────── │  Hands‑On ML        │
│ ✓ Cost surf…  │  explanation (streamed, markdown, formulas)    │  Ch.4 · p.119       │
│ ● Learning…   │                                               │  [page image crop   │
│ ○ Batch GD    │  Key terms: learning rate · convergence        │   with highlight]   │
│ ○ SGD         │                                               │  Open page ↗        │
│ ○ Mini‑batch  │  [Continue]  [Example]  [Simpler]  [Deeper]   │                     │
│ ○ Recap       │  [Quiz me]                         Ask… (⌘K)  │                     │
└───────────────┴───────────────────────────────────────────────┴─────────────────────┘
```

- Left: step titles with state (done / current / upcoming); click to revisit.
- Centre: the explanation, streamed; KaTeX for formulas; code blocks for code.
- Right: `SourceSnippet` ([06](./06-source-snippets-minio.md)) for the step's anchors; collapsible on narrow screens.
- Top: topic title, objective list (collapsed), progress bar, time remaining.

### B4. New action set (replaces Got it / Go deeper / Explain differently)

| Action | Purpose | Behaviour |
|---|---|---|
| **Continue** (Enter) | I understood | next step; every `check_after` step inserts a check first |
| **Example** | concrete grounding | worked example from the source if present, else a clearly labelled constructed example |
| **Simpler** | I'm lost | re‑explain with fewer terms, an analogy *from the same domain*, and a one‑line takeaway |
| **Deeper** | I want more | the "why", edge cases, links to neighbouring concepts, still anchored |
| **Quiz me** | self‑test now | one question on this step immediately |
| **Ask** | free question | chat with retrieval over the whole subject (not only this step), cites pages |

Each variant is appended under the step as a collapsible card ("Simpler explanation", "Example") so
the learner can compare instead of losing the original. Counts of Simpler/Deeper feed the topic's
difficulty signal.

### B5. Checks
- Generated from the step's concept(s) using the question pipeline ([02](./02-content-pipeline-topics-questions.md#b7-question-generation)),
  mixing: free recall ("In one sentence, what does the learning rate control?"), MCQ with real
  distractors, and short application.
- Written answers graded by the grading prompt with key points; feedback shows what was missing and the
  source snippet.
- Wrong → targeted reteach of the missing key point (not a generic reteach), then one follow‑up check.
- Results feed FSRS as cards for the concept (not a fake MCQ).

### B6. End of topic
- Summary: objectives with ✓/✗, concepts mastered, time spent.
- "Added 9 review cards" (one per concept/check) → Reviews.
- Next: "Continue to *Stochastic Gradient Descent*" or "Quiz this chapter".

### B7. Topic picker
- Subject select → `TopicTree` (search, Part/Chapter/Section, status chips, estimated minutes).
- Only `include_in_study` topics.
- "Continue where you left off" card at the top; open sessions listed by **topic title + step x/y +
  last activity**, never by id.

### B8. Ask (chat)
- Retrieval: top‑k chunks from the whole subject biased to the current topic.
- Answer streams; citations render as "Ch.4 · p.121" chips that open the snippet.
- If the answer is not in the materials: say so, then optionally answer from general knowledge,
  labelled "Not from your materials".

### B9. Backend changes
- Remove `template_deeper`, `template_reteach`, `template_chat_reply_text`.
- Remove `make_check_question` template; use question generation.
- `model_mode` computed per request; template mode only means "show source text, no AI".
- Replace `build_outline` truncation with lesson plan steps.
- New endpoints: `GET /topics/{id}/lesson` (create or fetch plan, SSE progress),
  `POST /tutor/sessions/{id}/steps/{step}/variant {kind}` (streamed),
  `POST /tutor/sessions/{id}/ask` (streamed, with citations).
- Credits/charging stays per AI call.

Prompts: [05-ai-prompts.md](./05-ai-prompts.md#tutor-prompts).
