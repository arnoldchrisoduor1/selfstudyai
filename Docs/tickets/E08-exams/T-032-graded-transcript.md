---
id: T-032
title: Add rubric weights, exit durations, and a results download
epic: E08-exams
priority: P2
size: M
phase: 4
status: done
blocked_by: [T-002, T-004, T-017, T-031]
gaps: [hint-exam-rubric]
screens: [Exam results, Exam workspace]
crates: [core, learning, questions, api]
feature_flag: exam_transcript
---

## Summary

Results gain point weights, a per-criterion rubric, and exit durations when focus-lost and focus-regained pair up. The learner can download that transcript as JSON and create questions from missed criteria. During the test, the client may show criterion names only.

## User-visible behavior

Flag off: `GET /tests/{id}/results` stays score, pass, `time_taken_s`, feedback, topic breakdown, and the integrity timeline of kind, at, and meta.

Flag on, after submit: each question includes `points` and `points_max`, a rubric list, and the timeline includes `duration_s` on lost-focus events that have a matching regain. Export downloads that JSON. "Create cards from mistakes" calls the generator scoped to missed criteria and returns new question ids.

During the test, `GET /tests/{id}` may include `criteria` names when the flag is on. It does not include a satisfied count or a model answer. `feedback_timing=immediate` still follows `Docs/LEARNING_ENGINE.md` for the answer itself. The default for the live rubric is names only.

Local-only and signed-in users read results on their own API. Cloud grading of written answers still spends credits. MCQ grading stays deterministic. Card generation uses T-017 and spends credits only in cloud mode.

## Current state

Results already include corrections, additions, `missing_points`, `model_answer`, and `integrity_timeline`. No weights, no exit duration, no results file, no "cards from mistakes". The hint is not a `BACKEND_GAP` comment. The in-exam checklist in the design conflicts with the answer-leak rule.

## API contract

Flag on, each question in results adds:

```json
{
  "points": 8,
  "points_max": 10,
  "rubric": [
    {"name": "names the quorum", "satisfied": true, "weight": 0.4}
  ]
}
```

`points_max` values on the test sum to 100. Split evenly across questions, with the remainder on the first questions, so the sum is exactly 100. `points` is `round(points_max * score)`. `score` stays 0..=1 as today.

`rubric` for MCQ: one criterion `correct option`, weight 1, `satisfied` when the attempt is correct. For written: one criterion per `missing_points` entry plus one `covered` criterion when `corrections` is empty. If `missing_points` is empty and the score is 1, a single criterion `answer` with `satisfied` true. Weights in a question sum to 1. `satisfied` is false for each missing point. This mapping uses feedback the grader already stored. It does not call the model again.

Integrity item adds `duration_s` when the next event is focus-regained. Unpaired lost-focus: `duration_s` null.

`GET /tests/{id}/results.export`

- Flag off: 404.
- 200 `application/json` attachment, same body as results plus the new fields. Not a PDF.

`POST /tests/{id}/cards-from-mistakes`

- Flag off: 404.
- 201: `{ "question_ids": ["q1"] }`.
- Uses the existing generator. Prompt scope is the missed criterion names and the question stem. Cap 10 new questions. Zero mistakes: 201 with an empty array and no provider call.
- Idempotency-Key required in cloud mode.

Live test, flag on, each question on `GET /tests/{id}` adds `criteria: ["correct option"]` or the written criterion names if they are known before grading. Before grading, written questions have `criteria: []`. No `satisfied` and no `model_answer` on this payload.

OpenAPI: the fields and both routes.

## Data model

No new table. Rubric is computed from the stored attempt feedback. Do not persist a second copy that can drift.

## Business logic

Export is a read. Cards-from-mistakes writes questions through the existing create path, grounded in the test's subject. It does not mark them gold.

## Local-only vs synced behavior

Export is local to the API. Generated cards sit in that database. Cloud mode charges for generation. Template mode does not.

## AI and cost impact

Results read: none. Card generation: one call when there is at least one missed criterion and the mode is not template. Template still returns questions from the criterion names without a credit row.

## Events and audit

When `audit_log` is on, the export writes action `export`. Card generation does not. No IP in the file or the timeline.

## Security and privacy

The export is the caller's test. It includes `model_answer` because the test is submitted. The live payload does not.

## Edge cases

- Unpaired focus-lost: `duration_s` null.
- Immediate feedback during the test: still no satisfied count on the rubric names.
- Idempotency replay: same question ids, no second generation.

## Acceptance criteria

1. Given the flag off, when results are fetched, then questions have no `rubric` and the export route is 404.
2. Given two questions and the flag on, when results run, then `points_max` sums to 100.
3. Given a focus-lost and a later focus-regained, when results run, then `duration_s` is the difference in seconds.
4. Given the test is in progress, when the test detail is fetched, then criterion objects have no `satisfied` key and no `model_answer`.
5. Given no missed criteria, when cards-from-mistakes runs, then `question_ids` is empty and no provider is called.

## Test plan

API test on a submitted fixture test. One in-progress test that the detail JSON lacks `model_answer`. No Playwright.

## Frontend wiring

Exam results show points, rubric, and exit durations from results. Export downloads the JSON. Create cards calls the POST. The in-exam workspace shows `criteria` names only. The hint has no gap comment. Flag off keeps the current results screen.

## Docs to update

`Docs/LEARNING_ENGINE.md`: live rubric is names only; points_max sums to 100; export is JSON.

## Out of scope

PDF layout, formula sheet, changing the answer-leak guard, and the analytics report (T-045).

## Definition of done

- [x] Routes documented
- [x] Sum-to-100 test green
- [x] Live payload has no model answer
- [x] Flag `exam_transcript` default off

## Open questions

The design's in-exam "3 checks satisfied" conflicts with the answer-leak rule. Default: criterion names only, no satisfied count and no model answer, until submit. `feedback_timing=immediate` still reveals the answer feedback the engine already allows, not a satisfied tally.
