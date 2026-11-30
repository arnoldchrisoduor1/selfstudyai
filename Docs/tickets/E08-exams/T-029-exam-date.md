---
id: T-029
title: Store a subject exam date and clear a learning override
epic: E08-exams
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004]
gaps: [settings-4, final-tests-1]
screens: [Settings, Final tests]
crates: [core, storage, api]
feature_flag: exam_plan
---

## Summary

Each subject can store an exam date. A subject learning override can be cleared back to the user default. Readiness is T-030.

## User-visible behavior

Flag off: `PATCH /learning-settings?subject_id=` can set `desired_retention` and cannot unset it. Subjects have no exam date. Final tests "next final" stays a placeholder.

Flag on: settings Edit can clear the override. The exam chip and the Final tests upcoming line show `exam_on`. Clearing the date sets it null.

Local-only and signed-in users store the date on their own subject row. No AI and no credits.

## Current state

`LearningSettingsPatch` has `Option` fields and no clear sentinel. `FinalTest` has `created_at`, `started_at`, `submitted_at`, and no exam date. `BACKEND_GAP(settings-4)` is in `StudyFsrsPanel.tsx`. `final-tests-1` is the upcoming date on the final tests section.

## API contract

`PATCH /subjects/{id}` flag on accepts `exam_on` as `YYYY-MM-DD` or null.

```json
{"exam_on": "2026-11-29"}
```

`GET /subjects` includes `exam_on` when the flag is on. Flag off: key absent.

`DELETE /learning-settings/overrides?subject_id=`

- Flag off: 404.
- 200: resolved settings whose `desired_retention` source is the user default.
- 404 if the subject is missing.
- Removes the subject override row for the fields this patch can set (`desired_retention` and, if T-023 shipped, `maximum_interval_days`). Does not delete the user defaults.

400 if `exam_on` is not a date.

OpenAPI: the field and the delete.

## Data model

Column `subjects.exam_on` text null. Down drops it. No backfill.

Override clear deletes the subject-scoped settings rows the repository already writes. No new table if those rows exist. If overrides are JSON inside one blob, set the subject keys to null and document the key names used in storage.

## Business logic

Countdown text is the client's job. The server returns the date. Days-until is not a stored column.

`exam_on` in the past is allowed. T-030 decides how readiness treats a past date.

## Local-only vs synced behavior

`exam_on` is on the subject and syncs with the subject row when that column is in the payload. Include it in the subject sync payload when the flag is on.

## AI and cost impact

None.

## Events and audit

None. No IP.

## Security and privacy

Subject must be in the tenant.

## Edge cases

- Clear when no override exists: 200 and the user default.
- `exam_on` null: chip has no date.
- Flag off delete: 404, override remains.

## Acceptance criteria

1. Given the flag off, when subjects are listed, then `exam_on` is absent and the delete route is 404.
2. Given the flag on and a subject patch `exam_on`, when the subject is fetched, then the date matches.
3. Given a subject retention of 0.99 and a user default of 0.9, when delete runs, then resolved retention is 0.9 and the source is the user default.
4. Given `exam_on` `not-a-date`, then 400.

## Test plan

API test for clear and for the date. Use the existing settings precedence test in `learning_phase4.rs` as the pattern. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(settings-4)` and the `final-tests-1` comment. The chip shows `exam_on`. Clear calls DELETE. Flag off keeps the placeholder. Readiness numbers stay on T-030.

## Docs to update

`docs/ARCHITECTURE.md`: `exam_on` on the subject, clear override route.

## Out of scope

Readiness percent (T-030). Test titles (T-031). Changing user defaults.

## Definition of done

- [x] Migration drops `exam_on`
- [x] Routes documented
- [x] Precedence test green
- [x] Gap comments removed
- [x] Flag `exam_plan` default off

## Open questions

None.
