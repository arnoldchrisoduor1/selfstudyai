---
id: T-034
title: Return a subject syllabus with topic mastery bands
epic: E09-curriculum
priority: P1
size: M
phase: 3
status: done
blocked_by: [T-002, T-004, T-015, T-033]
gaps: [subjects-7, subjects-8, final-tests-3, analytics-8]
screens: [Subjects, Syllabus, Final tests, Analytics]
crates: [core, storage, learning, api]
feature_flag: curriculum
---

## Summary

`GET /subjects/{id}/syllabus` returns the topic tree with card counts, mastery, and a status band. The same stats feed the analytics topic table and the Final tests coverage line.

## User-visible behavior

Flag off: the route is 404. Topic list stays title and position. Placeholders remain.

Flag on: Subjects can open the syllabus and show Strong, Stable, or Review. Analytics can filter lapses. Final tests show covered topics over total topics.

`category` is read from T-015 when that flag is on. This ticket does not edit it.

No AI and no credits.

## Current state

Topics have `parent_id`, `title`, `position`, `is_core`. `GET /topics/{source}` returns title and position. No subject syllabus. Gap comments `subjects-7`, `subjects-8`, `final-tests-3`, `analytics-8`.

## API contract

`GET /subjects/{id}/syllabus`

- Flag off: 404.
- 404 if the subject is missing.
- 200:

```json
{
  "subject_id": "sub_1",
  "category": "computer_science",
  "covered_topics": 24,
  "total_topics": 26,
  "modules": [
    {
      "id": "top_1",
      "title": "Quorum",
      "parent_id": null,
      "position": 0,
      "is_core": true,
      "card_count": 10,
      "mastered_count": 8,
      "mastery_pct": 80,
      "status": "strong",
      "stability_band": "strong",
      "lapse_count": 1
    }
  ]
}
```

`modules` is every topic on sources in the subject, ordered by `parent_id` nulls first, then `position`, then `id`. The client builds the tree from `parent_id`.

`status`: `strong` if `mastery_pct` >= 80, `stable` if >= 60, `review` otherwise. Zero cards: `review`.

`stability_band` uses mean stability of the topic's cards: `strong` if mean >= 21, `stable` if mean >= 7, `review` otherwise. No cards: `review`.

`lapse_count` is the sum of `lapses` on those card states.

`covered_topics` counts topics with at least one card. `total_topics` counts every topic. The Final tests "24 of 26" line uses these two numbers.

`GET /subjects/{id}/syllabus?lapses=true` keeps modules with `lapse_count` > 0. Coverage numbers stay the unfiltered totals.

OpenAPI: the route.

## Data model

No new table. Topics already form the tree. Ingest keeps building it.

## Business logic

Mastered cards use T-033. A topic's `mastery_pct` is round(100 * mastered cards / cards). 

`category` is the subject column when present, else null.

## Local-only vs synced behavior

Read-only. Recomputed after sync the same way mastery is.

## AI and cost impact

None.

## Events and audit

None.

## Security and privacy

Subject tenant check. Titles are the user's topics.

## Edge cases

- Subject with no sources: `modules` empty, totals 0.
- Flag off: 404.
- `lapses=true` and none: empty `modules`, totals unchanged.

## Acceptance criteria

1. Given the flag off, when syllabus is fetched, then 404.
2. Given two topics and one has a mastered card, when syllabus is fetched, then that module's `mastery_pct` matches T-033 and `total_topics` is 2.
3. Given `mastery_pct` 80, then `status` is `strong`.
4. Given `lapses=true` and one topic with lapses, then `modules` has length 1 and `total_topics` is still the full count.
5. Given a topic whose parent is in the subject, then `parent_id` is that id.

## Test plan

API test with a parent and child topic and one card state. No Playwright.

## Frontend wiring

Remove the four gap comments. "View all modules" and the analytics table use this route. The lapse filter sets the query. Final tests coverage uses `covered_topics` and `total_topics`. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: syllabus route and the two bands.

## Out of scope

Add chapter, drafted modules, and AI study tips. Editing `category`.

## Definition of done

- [x] Route documented
- [x] Tree test green
- [x] Gap comments removed
- [x] Flag `curriculum` default off

## Open questions

None. Bands use the cutoffs in this ticket.
