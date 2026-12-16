---
id: T-051
title: Learning record and shaky-concepts queue
epic: E13-tutor-experience
priority: P0
size: L
phase: 5
status: todo
blocked_by: [T-047]
screens: [Tutor, Quizzes, Reviews]
crates: [core, storage, learning, api]
---

## Summary

Record per-concept outcomes from tutor checks and quizzes, derive mastery, and surface concepts needing repetition.

## Data model

- `learning_events(id, concept_id, topic_id, source, outcome, created_at)`; outcome is understood, shaky or missed.
- `concept_mastery(concept_id, state, last_seen, next_repeat_kind)`. Concepts come from `must_know` items (T-046) and quiz question tags.

## Design

- Writers: graded tutor checks and quiz answers. Fake legacy checks are excluded.
- Shaky rule: two misses in the last three events, or a miss after a correct answer.
- `GET /learning/concepts?status=shaky&subject_id=` and a "Needs repetition" panel on Tutor.
- Quiz and review generation prefers shaky concepts and a different question kind than the one missed.
- A "What I've learned" list per topic.

## Acceptance criteria

1. A missed check creates a shaky concept visible in the panel.
2. Two later correct answers clear it.
3. Next quiz includes at least one question on a shaky concept in a different form.

## Test plan

Storage and learning unit tests for the state machine; API test for listing.
