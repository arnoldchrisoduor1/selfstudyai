---
id: T-024
title: Optimize FSRS weights from review logs
epic: E06-reviews-fsrs
priority: P2
size: M
phase: 2
status: done
blocked_by: [T-002, T-004, T-005, T-023]
gaps: [library-3, hint-fsrs-optimize]
screens: [Settings, Library]
crates: [learning, api]
feature_flag: fsrs_model
---

## Summary

`POST /learning-settings/optimize` refits the 17 weights from `review_logs` and writes them back. `fsrs_auto_tune` records whether that job may run after reviews. Reset stays on T-023.

## User-visible behavior

Flag off: the route is 404. Library footer keeps the placeholder that says tuning is on. Settings "Optimize from my review history" stays inert.

Flag on: optimize enqueues a job and returns its id. When the job succeeds, `fsrs_weights` and `schedule_updated_at` update. `GET /learning-settings` includes `fsrs_auto_tune`. The Library footer shows that boolean. It is false by default. This ticket does not run optimize automatically even when the flag is true. The boolean is stored so the footer is true only when the user turned it on. A later scheduler may honor it. Do not start a hidden cron in this ticket.

Fewer than 50 review logs: job `failed`, weights unchanged, error `not enough reviews`.

No cloud model and no credits.

## Current state

`review_logs` store rating, `scheduled_days`, and `elapsed_days`. No optimizer. `rs-fsrs` exposes a parameter optimizer. `BACKEND_GAP(library-3)` is in `SourcesSection.tsx`. The hint is the settings button and is not a `BACKEND_GAP` comment.

## API contract

`POST /learning-settings/optimize`

- Auth: optional tenant, same as settings patch.
- Flag off: 404.
- 202:

```json
{"job_id": "job_1"}
```

Job kind `optimize`. Poll `GET /jobs/{id}` from T-005. The `jobs` flag must be on for the row to be visible. If `jobs` is off, still run the work on `spawn` and return 202 with `job_id` null. The client then refetches settings. Prefer requiring `jobs` on: if `jobs` is off, 400 `invalid` message `jobs flag is off`. The dependency is T-005. Document that operators turn `jobs` on before `fsrs_model` optimize is usable. Settings reads still work if `jobs` is off.

`PATCH /learning-settings` accepts `fsrs_auto_tune` boolean. Included on GET when `fsrs_model` is on.

Errors: 404 flag off. Job failure does not change weights.

Idempotency: `Idempotency-Key` optional. A second post while a job is `queued` or `running` returns that job id and does not start another.

OpenAPI: the route and the boolean.

## Data model

`fsrs_auto_tune` integer 0/1 on the same settings store as T-023, default 0. Down drops it. Weights write uses T-023's column.

## Business logic

Build the `rs-fsrs` optimizer input from `review_logs` for this tenant: rating, scheduled days, elapsed days. Ignore logs that fail to parse. On success, save the 17 weights and set `schedule_updated_at` to `Store::now()`.

Do not change `desired_retention` or max interval.

`fsrs_auto_tune` true does not enqueue this job. Only the POST does.

## Local-only vs synced behavior

Logs and weights are local to the database. After sync, a later optimize sees merged logs. The job row is device-local (T-005), not synced.

## AI and cost impact

None. CPU only.

## Events and audit

No outbox event. No IP.

## Security and privacy

Only the caller's logs. Job payload stores the user id, not log contents.

## Edge cases

- 49 logs: job failed, weights unchanged.
- Optimizer returns a non-finite weight: job failed, weights unchanged.
- Two devices post at once: one job, the second receives the same id.

## Acceptance criteria

1. Given the flag off, when optimize is posted, then 404.
2. Given 50 logs and the flag on, when the job finishes, then `fsrs_weights` has length 17 and `schedule_updated_at` is set.
3. Given 10 logs, when the job finishes, then status is `failed` and weights are unchanged.
4. Given `fsrs_auto_tune` true and no POST, then no optimize job exists.
5. Given a job is running, when POST repeats, then the same `job_id` is returned.

## Test plan

Learning-crate unit test with a synthetic log long enough to fit, asserting the saved length is 17. API test for the under-50 failure using the job row. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(library-3)`. The footer reads `fsrs_auto_tune` and the toggle patches it. The settings button POSTs optimize and polls the job. The hint has no gap comment. Flag off keeps the sample sentence.

## Docs to update

`Docs/LEARNING_ENGINE.md`: minimum 50 logs, auto-tune does not schedule itself, job kind `optimize`.

## Out of scope

A cron, per-subject weight vectors, and resetting weights (T-023).

## Definition of done

- [x] Route documented
- [x] Under-50 test green
- [x] `library-3` gap comment removed
- [x] Flag `fsrs_model` default off

## Open questions

None. `fsrs_auto_tune` is stored and not scheduled.
