---
id: T-031
title: Show title, format, progress, time, and exits on the test list
epic: E08-exams
priority: P1
size: M
phase: 4
status: done
blocked_by: [T-002, T-004]
gaps: [final-tests-4, final-tests-5, final-tests-6, final-tests-7]
screens: [Final tests]
crates: [core, storage, learning, api]
feature_flag: test_list
---

## Summary

`FinalTest` gains `title` and `format`. In-progress rows include `answered_count`. Submitted rows include `time_taken_s` and an exit count taken from integrity events, so the history table does not call results once per row.

## User-visible behavior

Flag off: `GET /tests` stays the current `FinalTest` shape. Create ignores `title` and `format`.

Flag on: the history table shows the name, the format, "Question 14 of 35" from `answered_count` and the config count, time spent, and exit count.

Local-only and signed-in users see their own tests. No AI on the list. Written grading credits stay on the existing submit path.

## Current state

`FinalTest` has no `title` or `format`. `TestConfig` has `question_count` and `time_limit_s` and no format. `TestDetail` is the test plus questions, without an answered count. `time_taken_s` is on results only. `integrity_status` is `clean|flagged|unverified`. Exit events exist on the integrity timeline inside results. Gap comments `final-tests-4` through `final-tests-7`.

## API contract

`POST /tests` flag on accepts:

```json
{"title": "Midterm 2", "format": "midterm"}
```

`format` is `full_exam`, `midterm`, or `short_quiz`. Omitted: `full_exam`. Unknown value: 400. `title` is 1..=120 characters or omitted. Omitted title: the subject name plus the format, stored at create so the list does not recompute a moving label. Example stored title: `Algorithms midterm`.

`GET /tests` flag on adds on every row:

```json
{
  "title": "Algorithms midterm",
  "format": "midterm",
  "answered_count": 14,
  "time_taken_s": null,
  "exit_count": 0
}
```

`answered_count` is attempts for that test. `time_taken_s` is null until submit, then the same value results already compute. `exit_count` is the number of integrity events whose kind is the focus-lost kind already in `IntegrityEventKind`. Do not count focus-regained. Confirm the variant name in `crates/core` or `crates/learning` and use that one. Do not add IP.

`GET /tests/{id}` (`TestDetail`) includes `answered_count` when the flag is on.

Flag off: keys absent.

OpenAPI: the fields. Create body documents `title` and `format` as optional.

## Data model

Columns on `final_tests`: `title` text null, `format` text not null default `full_exam`. Down drops them. Backfill `format` to `full_exam` and `title` to null. A null title on old rows displays as the subject name in the API response without writing it.

`answered_count`, `time_taken_s`, and `exit_count` are computed. `time_taken_s` may already be stored on the results path. Read that column if it exists. Do not duplicate it.

## Business logic

Format does not change `question_count` or `time_limit_s`. The builder still sends those. Format is a label.

Exit count uses stored events. It does not infer exits from `integrity_status` alone. `clean` with zero lost-focus events is 0. `flagged` can still be 0 if the flag came from another kind. Return the count anyway.

## Local-only vs synced behavior

Tests stay on the database that created them. This ticket does not add tests to `SYNC_TABLES`.

## AI and cost impact

None on list and create. Grading is unchanged.

## Events and audit

No new event. Integrity events gain no IP.

## Security and privacy

List is tenant-scoped. Exit count is a number. The client timeline stays the existing results payload.

## Edge cases

- In-progress test: `time_taken_s` null, `answered_count` is the current attempts.
- Old row with null title: response `title` is the subject name, `format` is `full_exam`.
- Flag off create with `format`: ignore, column stays default, key omitted from JSON.

## Acceptance criteria

1. Given the flag off, when tests are listed, then objects have no `title` or `exit_count`.
2. Given create with `format` `short_quiz` and `title` `Quiz A`, when the list runs, then both are present.
3. Given 14 answers on a 35-question test, when the list runs, then `answered_count` is 14.
4. Given two focus-lost events, when the list runs after submit, then `exit_count` is 2 and `time_taken_s` matches the results payload.
5. Given `format` `essay`, then 400.

## Test plan

Extend the learning phase-4 test-timer test file with a create-and-list case and two integrity events. No Playwright.

## Frontend wiring

Remove the four gap comments. The table uses the list fields and does not call results per row. The format select sends `format`. Flag off keeps placeholders.

## Docs to update

`docs/ARCHITECTURE.md`: `title`, `format`, list aggregates.

## Out of scope

Readiness (T-030). Rubric weights and the results export (T-032). Changing the answer-leak guard.

## Definition of done

- [x] Migration reversible
- [x] List fields documented
- [x] Tests green
- [x] Gap comments removed
- [x] Flag `test_list` default off

## Open questions

None.
