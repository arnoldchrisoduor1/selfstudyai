---
id: T-042
title: Store a semester start for the analytics window
epic: E11-analytics
priority: P2
size: S
phase: 5
status: done
blocked_by: [T-002, T-004]
gaps: [analytics-1]
screens: [Analytics]
crates: [core, storage, api]
feature_flag: reporting_window
---

## Summary

Learning settings gain `semester_start`. The Analytics semester preset turns that date into `from` and `to`. `GET /daily-activity?from&to=` already filters a range.

## User-visible behavior

Flag off: settings omit `semester_start`. The semester control stays a placeholder. Daily activity query params keep working as they do today.

Flag on: the user can save a start date. The semester preset uses that date through today. 7 days, 30 days, and all time stay client-computed ranges on the existing query. They do not need new routes.

No AI and no credits.

## Current state

Daily activity accepts a date list or range. There is no semester boundary. Gap comment `analytics-1`.

## API contract

Flag on, `LearningSettings` and the patch gain `semester_start` as `YYYY-MM-DD` or null.

```json
{"semester_start": "2026-09-01"}
```

400 if the string is not a date. Null clears it.

`GET /analytics/window`

- Flag off: 404.
- 200: `{ "semester_start": "2026-09-01", "from": "2026-09-01", "to": "2026-11-21" }`.
- `to` is today in `learning_timezone`. If `semester_start` is null, `from` and `to` are null.

The client passes `from` and `to` to `GET /daily-activity` and to T-038 and T-041. This ticket does not change those handlers except that they already accept a range.

OpenAPI: the setting field and the window route.

## Data model

Store `semester_start` beside the other learning settings, same mechanism as T-023's columns. Down drops it. No backfill.

## Business logic

A start date in the future: `from` is that date and `to` is today, even if `from` is after `to`. The client can show an empty chart. Do not reject future dates.

## Local-only vs synced behavior

The setting syncs with learning settings. The window route is a read.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

A date. Tenant settings only.

## Edge cases

- Null start: window route returns nulls, 200.
- Flag off: field absent, route 404.
- Invalid date: 400, previous value kept.

## Acceptance criteria

1. Given the flag off, when settings are fetched, then `semester_start` is absent.
2. Given a patch `2026-09-01`, when the window route runs, then `from` is that date and `to` is the fake clock's local date.
3. Given null, when the window route runs, then `from` is null.
4. Given `semester_start` `not-a-date`, then 400 and the stored value is unchanged.

## Test plan

API test for patch and window. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(analytics-1)`. The semester preset calls the window route and then daily activity with `from` and `to`. Flag off keeps the placeholder. Other presets keep sending their own ranges.

## Docs to update

`docs/ARCHITECTURE.md`: `semester_start` and the window route.

## Out of scope

A semester end date. Changing daily-activity aggregation.

## Definition of done

- [x] Field and route documented
- [x] Test green
- [x] Gap comment removed
- [x] Flag `reporting_window` default off

## Open questions

None.
