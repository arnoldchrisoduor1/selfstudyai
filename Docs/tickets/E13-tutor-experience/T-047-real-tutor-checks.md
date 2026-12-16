---
id: T-047
title: Real tutor checks; remove template text and fake FSRS input
epic: E13-tutor-experience
priority: P0
size: M
phase: 5
status: todo
blocked_by: [T-046]
screens: [Tutor]
crates: [api, core, learning]
feature_flag: tutor_lesson_plan
---

## Summary

Replace `make_check_question` ("From the notes / Not in the notes / Unrelated") with AI-generated recall and application questions from each section's `must_know` list. Remove DDIA template text.

## Current state

Checks always have the correct option "From the notes" yet call `record_learning_outcome`, polluting FSRS. `template_deeper`, `template_reteach`, `template_chat_reply_text` print replication text for any subject. Mode is frozen in session state at start.

## Design

- Check = MCQ or short answer targeting one `must_know` fact, graded like quiz answers, with an explanation.
- Template mode is removed from tutor actions. If no model is available, disable "Go deeper", "Explain differently" and Ask with a message saying why.
- Only real graded checks may feed FSRS and learning events (T-051).
- Existing sessions with frozen template mode are re-evaluated on each action.

## Acceptance criteria

1. No check option set contains "From the notes".
2. A Deep Q-Learning passage never yields replication text.
3. FSRS receives no outcome from legacy fake checks.
4. With no model, actions are disabled with an explanation.

## Test plan

API tests: check shape, grading, no FSRS write on skip, no-model behaviour.
