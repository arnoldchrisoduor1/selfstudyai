---
id: T-045
title: Download the analytics window as JSON
epic: E12-exports
priority: P2
size: M
phase: 5
status: done
blocked_by: [T-002, T-004, T-006, T-034, T-038, T-040, T-041, T-042]
gaps: [analytics-2]
screens: [Analytics]
crates: [core, learning, api]
feature_flag: analytics_export
---

## Summary

`GET /exports/analytics` downloads the analytics screen for the active window: retention, study time, points breakdown, the topic table, and test scores. Exam-results export stays T-032.

## User-visible behavior

Flag off: the route is 404. The Analytics export button stays a placeholder. `GET /export` is unchanged.

Flag on: the button downloads one JSON file for `from` and `to`. Local-only and signed-in users export their own rows.

No AI and no credits.

## Current state

`GET /export` does not include analytics. Gap comment `analytics-2`. The series this file embeds are T-034, T-038, T-040, T-041, and T-042.

## API contract

`GET /exports/analytics?from&to`

- Flag off: 404.
- Auth: optional, same as `GET /export`.
- If `from` and `to` are omitted and `semester_start` is set, use the T-042 window. If that is null, use the last 30 local days.
- 200 `application/json` attachment `analytics.json`.

```json
{
  "exported_at": "2026-11-21T12:00:00Z",
  "from": "2026-09-01",
  "to": "2026-11-21",
  "retention": {"retention": 0.9, "retention_delta": 0.01, "desired_retention": 0.9},
  "study_time": {"total_minutes": 10, "by_modality": {"review": 10, "quiz": 0, "test": 0, "ingest": 0}},
  "points": {"total": 10, "reviews": 10, "quizzes": 0, "gold": 0, "streak": 0},
  "topics": [{"id": "top_1", "title": "Quorum", "mastery_pct": 80, "lapse_count": 0}],
  "tests": [{"id": "test_1", "title": "Midterm", "score": 0.8, "submitted_at": "2026-11-01T00:00:00Z"}]
}
```

`topics` is the syllabus module list across all subjects, flat, without the tree wrapper. `tests` are submitted tests whose `submitted_at` falls in the window. `title` uses T-031 when that field exists, otherwise the subject name.

The file has no IP, no API keys, and no other users.

Audit: action `export` when `audit_log` is on.

Not a job. If the JSON is large, still return it in the request. No PDF.

OpenAPI: the route.

## Data model

No new table. Call the same queries as the routes this file depends on, in process. Do not HTTP-call localhost.

## Business logic

A missing optional series because its flag is off: include the key with an empty object or empty array, not a 404. `analytics_export` can be on while `retention_series` is off. In that case `retention` is `{ "retention": null, "retention_delta": null, "desired_retention": null }` and the other sections follow the same empty pattern. Document that. The dependency tickets are what make the sections meaningful. Shipping this route before those flags are on still returns a valid file.

## Local-only vs synced behavior

The file matches the database being read.

## AI and cost impact

None.

## Events and audit

`export` when the audit flag is on. No IP in the file.

## Security and privacy

Tenant filter on every section.

## Edge cases

- No rows: empty arrays and null retention, 200.
- Bad dates: 400.
- Flag off: 404.
- `GET /export` body unchanged.

## Acceptance criteria

1. Given the flag off, when the route runs, then 404.
2. Given one submitted test in the window, when the file is downloaded, then `tests` has that id and score.
3. Given the file, then it has no `ip` key.
4. Given `retention_series` off, when the file is downloaded, then the status is 200 and `retention.retention` is null.
5. Given `GET /export`, then it still returns subjects, settings, and profiles only.

## Test plan

API test with one test row and the audit flag off. Assert the JSON keys. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(analytics-2)`. The button passes the active `from` and `to`. Flag off keeps the placeholder. Do not point this button at T-032.

## Docs to update

`docs/ARCHITECTURE.md`: analytics JSON versus account `GET /export` versus exam results JSON.

## Out of scope

PDF, a zip of `FILES_DIR`, Anki, and replacing `GET /export`.

## Definition of done

- [x] Route documented
- [x] Test green
- [x] Gap comment removed
- [x] Flag `analytics_export` default off

## Open questions

None.
