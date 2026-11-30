---
id: T-039
title: Return the next streak milestone
epic: E10-scoring
priority: P3
size: S
phase: 4
status: done
blocked_by: [T-002, T-004]
gaps: [reviews-7]
screens: [Reviews]
crates: [core, learning, api]
feature_flag: streak_milestones
---

## Summary

`StreakInfo` gains the next threshold and a label. The thresholds include 14 days, which is the badge the Reviews design shows while the streak is 12.

## User-visible behavior

Flag off: streak JSON stays `current`, `longest`, `timezone`.

Flag on: Reviews shows the next threshold above `current`. A streak of 12 yields 14. A streak of 14 yields 30. Past the last threshold, `next_days` is null.

No AI and no credits. The streak itself still updates on the existing answer path.

## Current state

`StreakInfo` is `current`, `longest`, `timezone`. Gap comment `reviews-7`.

## API contract

Flag on, streak objects on the dashboard add:

```json
{"next_days": 14, "next_label": "14 days"}
```

Thresholds, in order: 7, 14, 30, 60, 100. `next_days` is the first value strictly greater than `current`. `next_label` is that number plus ` days`. No other badge names.

Flag off: keys absent.

OpenAPI: the two fields.

## Data model

No table. The list is a constant in `crates/learning`.

## Business logic

`current` is unchanged. This ticket does not award points at a threshold.

## Local-only vs synced behavior

The streak is already derived from the ledger and logs. The milestone is a label on read.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Two fields of numbers and a short label.

## Edge cases

- `current` 0: `next_days` 7.
- `current` 100: `next_days` null, `next_label` null.
- `current` 14: next is 30, not 14.

## Acceptance criteria

1. Given the flag off, when the dashboard loads, then `next_days` is absent.
2. Given `current` 12 and the flag on, then `next_days` is 14 and `next_label` is `14 days`.
3. Given `current` 100, then both next fields are null.
4. Given `current` 7, then `next_days` is 14.

## Test plan

Unit test the next-threshold function. No Playwright.

## Frontend wiring

Remove the `reviews-7` gap comment. The line uses `next_label`. When `next_days` is null, hide the line. Flag off keeps the placeholder.

## Docs to update

`Docs/LEARNING_ENGINE.md`: the five thresholds. They do not change streak points.

## Out of scope

New point awards, badges as images, and a user-edited threshold list.

## Definition of done

- [x] Fields documented
- [x] Unit test green
- [x] Gap comment removed
- [x] Flag `streak_milestones` default off

## Open questions

None. The list is 7, 14, 30, 60, and 100.
