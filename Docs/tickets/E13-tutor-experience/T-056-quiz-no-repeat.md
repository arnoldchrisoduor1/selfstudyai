---
id: T-056
title: Quiz no-repeat question memory
epic: E13-tutor-experience
priority: P0
size: M
phase: 5
status: todo
blocked_by: []
screens: [Quizzes]
crates: [questions, storage, api]
---

## Summary

A new quiz on the same topic must not repeat questions or identical option sets already seen.

## Current state

A new session on the same topic returned the exact same questions and choices. Root cause to confirm in `questions` (cached or deterministic generation, no seen-set).

## Design

- Store a normalised hash of stem and of stem plus sorted options per (user, topic) for every served question.
- Generation prompt gets the recent stems as "avoid" list; results matching a stored hash are rejected and regenerated up to N times.
- Shuffle option order per serve.
- When the pool is exhausted, fall back to variants (T-057 book exercises, web in T-053) and tell the user. Reuse only if nothing else exists, ordered least-recently-seen.
- Retake (T-028) is exempt only if the user chooses "same questions".

## Acceptance criteria

1. Two consecutive quizzes on one topic share no question hash.
2. Option order differs between serves.
3. Exhausted pool produces a notice, not silent repeats.

## Test plan

API test with a fake generator forced to return duplicates; assert rejection and retry.
