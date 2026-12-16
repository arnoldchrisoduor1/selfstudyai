---
id: T-058
title: Save quiz questions and chat with AI about them
epic: E13-tutor-experience
priority: P1
size: M
phase: 5
status: todo
blocked_by: []
screens: [Quizzes, Saved]
crates: [storage, api, web]
---

## Summary

A bookmark on each quiz feedback card saves the question for later review and AI conversation. The quiz system is otherwise unchanged.

## Data model

`saved_questions(id, question_id, session_id, user_answer, correct, explanation, note, created_at)`.

## Design

- `POST/DELETE /saved-questions`, `GET /saved-questions?subject_id=`.
- Saved page lists items with filters and a note field.
- "Chat about this" opens a conversation seeded with the stem, options, user answer, explanation and source citations, reusing the tutor chat endpoint.
- Saving a question also marks its concept as shaky candidate for T-051.

## Acceptance criteria

1. Bookmark toggles on the feedback card and persists.
2. Saved page lists the item with the user's answer.
3. Chat opens with the question context already present.

## Test plan

API CRUD tests; Playwright for save then chat.
