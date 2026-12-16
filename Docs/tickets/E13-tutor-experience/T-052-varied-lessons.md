---
id: T-052
title: Varied lessons from learner history
epic: E13-tutor-experience
priority: P1
size: M
phase: 5
status: todo
blocked_by: [T-046, T-051]
screens: [Tutor]
crates: [api, core]
---

## Summary

Each tutoring session should feel new. Lesson generation receives what the learner has already seen and is told to use a different angle.

## Design

- Store `variation_seed`, analogy tags and callout kinds used per session.
- Prompt inputs: previous analogies and examples for the topic, shaky concepts (T-051), recent reflections (T-054), goals (T-055).
- Rotate the teaching style (story, worked example, question-first, compare/contrast).
- Must-know coverage is unchanged; only presentation varies.

## Acceptance criteria

1. Two sessions on one topic use different examples (prompt contains prior example tags).
2. Every must-know fact is still covered.
3. Shaky concepts get extra emphasis.

## Test plan

API test with a fake model asserting prompt contents.
