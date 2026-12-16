---
id: T-057
title: Book exercises as a quiz question source
epic: E13-tutor-experience
priority: P2
size: M
phase: 6
status: todo
blocked_by: [T-056]
screens: [Quizzes]
crates: [ingest, questions, storage]
---

## Summary

Detect exercise and problem sections during ingestion and use them as a source of quiz questions, so new quizzes have fresh material beyond generated items.

## Design

- Ingestion tags chunks as `exercise` from headings (Exercises, Problems, Review Questions) and numbering patterns.
- The question pipeline can convert an exercise into an MCQ or written item with a model-written answer key, marked `source: book_exercise` with page reference.
- Selection prefers unseen exercises (T-056 hashes).
- Optional web-sourced items follow T-053 rules and carry URLs.

## Acceptance criteria

1. A fixture book with an exercises section yields tagged chunks.
2. A quiz can include a `book_exercise` item with a page citation.
3. Exercises are not repeated until all are seen.

## Test plan

Ingestion fixture test; question-assembly test.
