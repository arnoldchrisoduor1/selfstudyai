---
id: T-049
title: Scrollable lesson pane, callouts, colours, animations
epic: E13-tutor-experience
priority: P0
size: M
phase: 5
status: todo
blocked_by: [T-046, T-047]
screens: [Tutor]
crates: [web]
---

## Summary

Make the reading pane a fixed-height card with its own vertical scrollbar, and give the tutor the same feedback language as quizzes.

## Design

- Lesson pane: height is viewport minus header, `overflow-y: auto`, sticky action bar. No page scroll for long lessons.
- Remove the "From the notes" label. Show section title and summary.
- Callout cards: Did you know?, Real-world example, Watch out, Prerequisite. Badge each as notes or web (T-053).
- Checks reuse quiz components: green correct, red incorrect, explanation panel.
- Animations: section-complete check, streak toast, mastered-section confetti. All respect `prefers-reduced-motion`.
- Popups for caveats (e.g. "this section depends on X").

## Acceptance criteria

1. A 3000-word lesson scrolls inside the pane; the page does not.
2. Correct and incorrect check answers use the quiz colours.
3. Reduced-motion disables animations.
4. Callouts render only when present in lesson JSON.

## Test plan

Playwright: scroll containment, colour states, reduced motion. Visual snapshots light and dark.
