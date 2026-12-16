---
id: T-054
title: Lesson reflection journal
epic: E13-tutor-experience
priority: P1
size: M
phase: 5
status: todo
blocked_by: [T-048]
screens: [Tutor, Journal]
crates: [core, storage, api, web]
---

## Summary

After each lesson the learner records how it felt, what could improve, and where they want the topic to go.

## Data model

`lesson_journal(id, session_id, topic_id, felt, improve, direction, created_at)`.

## Design

- Prompt at lesson end; skippable.
- `POST /tutor/sessions/{id}/journal`, `GET /journal?subject_id=`.
- Journal page listing entries by subject and topic, searchable.
- Recent entries are passed into lesson generation (T-052).

## Acceptance criteria

1. Finishing a lesson shows the form; skipping stores nothing.
2. Saved entries appear in the journal page.
3. The next lesson prompt includes the latest entry.

## Test plan

API CRUD tests; Playwright for the end-of-lesson prompt.
