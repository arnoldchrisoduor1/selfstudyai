---
id: T-048
title: Stable section outline and progress
epic: E13-tutor-experience
priority: P0
size: S
phase: 5
status: todo
blocked_by: [T-046]
screens: [Tutor]
crates: [api]
---

## Summary

The left panel shows a fixed list of sections with done / current / upcoming states. Progress is completed sections over total sections and never decreases.

## Current state

Progress moves up and down because depth, reteach and checks change the step count and index.

## Design

- Session exposes `sections: [{index, title, state}]` and `progress: {completed, total}`.
- Go deeper, Explain differently and checks happen inside the current section and do not alter either value.
- Current section is highlighted and scrolled into view. Clicking a completed section reopens it read-only.
- Show a topic-level bar plus per-section state; no percent that can regress.

## Acceptance criteria

1. Go deeper three times: progress is unchanged.
2. Completing a section increments `completed` by one.
3. Reload keeps the same state.
4. Progress never decreases across any action sequence (property test).

## Test plan

API property test over random action sequences; Playwright check of the highlighted section.
