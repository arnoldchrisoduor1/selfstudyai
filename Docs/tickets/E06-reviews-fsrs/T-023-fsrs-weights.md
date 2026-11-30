---
id: T-023
title: Store FSRS weights, max interval, and an uncapped review session
epic: E06-reviews-fsrs
priority: P2
size: M
phase: 2
status: done
blocked_by: [T-002, T-004]
gaps: [settings-2, settings-3, settings-8, reviews-6]
screens: [Settings, Reviews]
crates: [core, storage, learning, api]
feature_flag: fsrs_model
---

## Summary

Persist the 17 `rs-fsrs` weights, a max interval, and `schedule_updated_at`. `FsrsScheduler` reads them. `review_due` sessions may exceed the burst cap of 20, up to 500. Reset restores crate defaults. The optimizer is T-024.

## User-visible behavior

Flag off: `GET/PATCH /learning-settings` omit the new fields. `FsrsScheduler::parameters` stays `Parameters::default()` plus `request_retention` and `enable_fuzz` false. `burst_size` stays 1..=20 for every mode.

Flag on: settings show w0–w16, max interval days, and the timestamp of the last weight or interval change. Reviews "full session" sends `mode: review_due` with `burst_size` up to 500. Practice and mixed stay 1..=20.

Per-subject max interval uses the existing subject override on `PATCH /learning-settings?subject_id=`. Null means inherit the user default. Clearing that override is T-029, not this ticket.

No paid model. Local-only and signed-in users store weights on the API they call.

## Current state

`crates/learning/src/scheduler.rs` `parameters()` copies `Parameters::default()` and sets retention and `enable_fuzz = false`. It does not set `w` or `maximum_interval`. `LearningSettings` has no weight vector. `NewStudySession` rejects `burst_size` outside 1..=20. `BACKEND_GAP(settings-2)`, `settings-3`, and `settings-8` are in `StudyFsrsPanel.tsx` and `SettingsSection.tsx`. `reviews-6` is the full-session control.

## API contract

Flag on, `LearningSettings` and the patch gain:

```json
{
  "fsrs_weights": [0.4, 0.6],
  "maximum_interval_days": null,
  "schedule_updated_at": null
}
```

`fsrs_weights` is either null (use crate default) or an array of exactly 17 finite numbers. Any other length is 400 `invalid`.

`maximum_interval_days` is null or an integer 1..=36500. Subject patch may set it. Null on the subject override means inherit. The user-level null means the crate default.

`schedule_updated_at` is set by the server when weights or max interval change. Clients cannot send it. Patch ignores it.

`POST /learning-settings/reset-fsrs`

- Flag off: 404.
- 200: settings with `fsrs_weights` null and `maximum_interval_days` null, and `schedule_updated_at` equal to `Store::now()`.
- Does not change `desired_retention`.

`POST /sessions` with `mode` `review_due` accepts `burst_size` 1..=500 when the flag is on. Over 500 is 400. Other modes over 20 stay 400. Flag off: 20 remains the cap for `review_due` too.

OpenAPI: the fields, reset, and the burst rule.

## Data model

New migration. Store weights as a JSON text column on the learning-settings row the app already uses (the settings key/value table or the dedicated learning settings store). Follow the existing persistence for `desired_retention`. Add:

| key or column | notes |
|---|---|
| fsrs_weights | text JSON, null |
| maximum_interval_days | integer, null, also on the subject override row |
| schedule_updated_at | text, null |

Down drops them. No backfill. Null means crate default.

Subject override stores only `maximum_interval_days` in this ticket, not a second weight vector. Weights stay user-level.

## Business logic

`FsrsScheduler::parameters` takes the stored weights and max interval. Null weights: `Parameters::default().w`. Null interval: `Parameters::default().maximum_interval`. `request_retention` and `enable_fuzz = false` stay as they are today.

Reset sets both to null and bumps `schedule_updated_at`.

A successful patch of weights or interval bumps `schedule_updated_at`. Retention-only patches do not.

## Local-only vs synced behavior

Settings already sync. New keys travel with the settings row. Card states stay derived from `review_logs`. Optimizer is not in this ticket.

## AI and cost impact

None.

## Events and audit

None. No IP.

## Security and privacy

Weights are numbers, not secrets.

## Edge cases

- 16 weights: 400, previous row unchanged.
- Non-finite number: 400.
- Flag off session with `burst_size` 21: 400, including `review_due`.
- Subject override interval 180 and user null: that subject schedules with 180. Other subjects use the crate default.

## Acceptance criteria

1. Given the flag off, when settings are fetched, then `fsrs_weights` is absent and a `review_due` burst of 21 is rejected.
2. Given the flag on and a patch of 17 weights, when a card is scheduled, then the scheduler uses those weights.
3. Given reset, when settings are fetched, then weights are null and `schedule_updated_at` is the fake clock.
4. Given the flag on, when `review_due` is created with `burst_size` 100, then the session stores 100.
5. Given mode `practice` and `burst_size` 21, then 400.

## Test plan

Unit test on `FsrsScheduler` with a non-default weight vector (assert the parameters struct). API test for reset and burst cap. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(settings-2)`, `settings-3`, `settings-8`, and the `reviews-6` comment. The weight grid reads and writes 17 values. Empty means default. Max interval binds the field. "Cycle updated" shows `schedule_updated_at`. Full session sends `review_due` and a size above 20 only when the flag is on.

## Docs to update

`Docs/LEARNING_ENGINE.md`: where weights are read, reset, and the 500 cap for `review_due`.

## Out of scope

Optimize and `fsrs_auto_tune` (T-024). Clearing a retention override (T-029). Exam date.

## Definition of done

- [x] Migration reversible
- [x] Reset and burst cap documented
- [x] Scheduler test green
- [x] Gap comments removed
- [x] Flag `fsrs_model` default off

## Open questions

None. Subject overrides apply to max interval only. Weights are one vector per user.
