---
id: T-043
title: Return a typed activity feed
epic: E11-analytics
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-001, T-002, T-004, T-007]
gaps: [overview-11]
screens: [Overview]
crates: [core, storage, api]
feature_flag: activity_feed
---

## Summary

`GET /activity` lists uploads, quizzes, gold changes, reviews, and submitted tests. Rows are written to the outbox when that flag is on, and the route can also build the page from the source tables when the outbox is empty.

## User-visible behavior

Flag off: the route is 404. Overview recent activity stays a placeholder.

Flag on: the feed shows `kind`, `title`, `detail`, and `occurred_at`. Relative time is the client's job.

No AI and no credits.

## Current state

No activity route. Sources, attempts, and the ledger are separate. T-007's outbox events are `source.ingested`, `question.answered`, `points.awarded`, `test.submitted`, and `question.gold_changed`. Gap comment `overview-11`.

## API contract

`GET /activity?limit&offset`

- Flag off: 404.
- 200, T-001 page:

```json
{
  "items": [
    {
      "kind": "upload",
      "title": "notes.md",
      "detail": "Algorithms",
      "occurred_at": "2026-11-21T12:00:00Z"
    }
  ],
  "limit": 50,
  "offset": 0,
  "has_more": false
}
```

`kind` is `upload`, `quiz`, `gold`, `review`, or `test`. `limit` default 50, max 100.

Mapping:

| kind | source | title | detail |
|---|---|---|---|
| upload | source reached `ready` | `file_name` | subject name |
| quiz | session with `ended_at` set and mode not `review_due` | subject name | `Quiz` |
| gold | `gold_at` set | question stem trimmed to 80 characters | `Gold` |
| review | a local day that has at least one review log | `Review` | the count as a decimal string |
| test | test with `submitted_at` | T-031 title or subject name | `Test` |

One review row per local day, not one per card. `occurred_at` is the latest log that day.

Order: `occurred_at` descending, kind ascending for ties.

When `outbox` is on, also append a row for each delivered event of those kinds if the source table row is missing. Prefer the source tables. Do not duplicate a source id that is already listed. The outbox payload is ids only, so the title still comes from the source table. If the row was deleted, skip it.

OpenAPI: the page.

## Data model

No activity table. Read the existing tables. Do not add a sixth outbox event kind. T-007 already covers ingested, answered, gold, and test. Quiz finished is a session write. This ticket does not require a new event. If the session finish has no outbox event, the feed still sees it from the session table.

## Business logic

Tenant filter on every query. Merge the five lists in memory after taking `limit + offset` from each, then sort and slice. Document that this is acceptable at the current data size.

## Local-only vs synced behavior

Reads the local database. Synced rows appear after pull.

## AI and cost impact

None.

## Events and audit

No new event kind. No IP in items.

## Security and privacy

Stems are trimmed. No other users' titles.

## Edge cases

- Empty account: empty page.
- Gold question deleted: omit.
- Flag off: 404.

## Acceptance criteria

1. Given the flag off, when the route runs, then 404.
2. Given a ready source, when the feed runs, then one `upload` item has that file name.
3. Given three review logs on one local day, then one `review` item exists and `detail` is `3`.
4. Given a gold question, then one `gold` item exists.
5. Given `limit` 1 and two items, then `has_more` is true.

## Test plan

API test with one source, one gold confirm, and two review logs on the same day. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(overview-11)`. The list uses `kind`, `title`, `detail`, and `occurred_at`. Flag off keeps the placeholder.

## Docs to update

`docs/ARCHITECTURE.md`: feed kinds and the one-row-per-review-day rule.

## Out of scope

A stored activity table, push notifications, and the points event as its own feed kind.

## Definition of done

- [x] Route documented
- [x] Tests green
- [x] Gap comment removed
- [x] Flag `activity_feed` default off

## Open questions

None.
