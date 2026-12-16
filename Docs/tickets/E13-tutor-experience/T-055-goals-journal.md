---
id: T-055
title: Goals journal steering topics
epic: E13-tutor-experience
priority: P1
size: M
phase: 5
status: todo
blocked_by: []
screens: [Journal, Subjects, Tutor]
crates: [core, storage, api, web]
---

## Summary

Learners write goals at account, subject or topic scope. The AI uses them to choose examples and extensions without hiding or skipping required material.

## Data model

`goals(id, scope, subject_id, topic_id, text, active, created_at)`.

## Design

- CRUD routes and a Goals tab in the journal.
- Prompt rule: "relate examples and optional extensions to these goals when natural; never omit or de-prioritise required material."
- Goals influence callouts, the example domain, and "go further" suggestions only.
- Learner can toggle a goal off.

## Acceptance criteria

1. An active goal appears in lesson and quiz-explanation prompts.
2. Coverage of must-know facts is unchanged with or without goals.
3. Deactivating removes it from prompts.

## Test plan

API tests with a fake model asserting prompt text and coverage.
