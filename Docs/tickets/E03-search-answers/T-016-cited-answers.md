---
id: T-016
title: Answer from notes with citations to search hits
epic: E03-search-answers
priority: P2
size: M
phase: 4
status: done
blocked_by: [T-001, T-002, T-004, T-005, T-007, T-017]
gaps: [hint-ask-notes]
screens: [Search, Syllabus]
crates: [core, storage, ai, api]
feature_flag: cited_answers
---

## Summary

`POST /search/answer` retrieves the same hits as `POST /search`, asks the active inference mode for a short answer, and returns that answer with the hit ids it used. `POST /search` stays passage search.

## User-visible behavior

Flag off: the route is 404. Search results stay hits only. Syllabus "Ask your notes" stays inert.

Flag on: the learner submits the same filters as search plus a question string. The response is a short answer and the citations. Copy is a client action on that text. Save-as-card and follow-up suggestions are not built.

Local or bring-your-own-key mode does not charge credits. Cloud mode uses the existing reserve-and-settle path and requires a signed-in user. Template mode returns an answer built from the hit text without a model call.

## Current state

`POST /search` returns `SearchHit` (chunk, source, topic, `page_ref`, score) from `crates/core`. No composed answer. Notes-mode question generation already requires chunk citations in `crates/questions`. This route does not create questions.

## API contract

`POST /search/answer`

- Auth: optional. Cloud mode with no session: 401 `unauthorized`.
- Flag off: 404.
- Body: the search request fields already on `POST /search`, plus `question` (1..=500 characters).

```json
{
  "question": "What is a quorum?",
  "subject_id": "sub_1",
  "limit": 8
}
```

- 200:

```json
{
  "answer": "A quorum is the minimum number of nodes that must agree.",
  "citations": [
    {"hit_id": "chunk_1", "source_id": "src_1", "page_ref": "12", "quote": "quorum means..."}
  ]
}
```

`hit_id` is the chunk id `POST /search` already returns. `quote` is a substring of that hit, max 240 characters. If the model cites an id that was not retrieved, drop that citation.

Errors: 400 empty question. 401 cloud mode signed out. 402 is not an `ApiError` variant today. Insufficient credits stay the status the current cloud generation path already returns. Do not invent 402. 502 `upstream_error` when the provider fails and the mode is not template.

Idempotency: `Idempotency-Key` required when the mode is cloud. Replay returns the stored JSON and does not call the provider again. Other modes may send the header. Same T-001 store.

Job: write a `jobs` row of kind `answer` when the `jobs` flag is on. The HTTP call still waits and returns 200. Timeout 60 seconds, then 502. Flag `jobs` off: no job row, same 200.

Pagination: none. `limit` on the retrieval defaults to 8, max 20.

OpenAPI: the route. Do not change `POST /search`.

## Data model

No question row. Persist the answer only as an outbox event when `outbox` is on (T-007): kind `search.answered`, payload ids only (`subject_id`, chunk ids). Do not store the answer text in the outbox. The HTTP response holds the text. Flag `outbox` off: skip the event, still return the answer.

No new table. Idempotency replay uses T-001.

## Business logic

1. Run the existing search with the caller's filters.
2. If there are zero hits, return `answer` `""` and `citations` `[]` with 200. Do not call the model.
3. Otherwise call the factory from T-017. The prompt includes hit id and text. The reply must be JSON `answer` plus `citation_ids`.
4. Template mode: `answer` is the first hit text trimmed to 500 characters. Citations are the top three hits. No provider call.

The answer does not become a question.

## Local-only vs synced behavior

Search runs on the database of the API being called. Local-only cannot select cloud mode (T-017). Signed-in cloud users pay credits. The answer is not a synced row.

## AI and cost impact

One chat call in local, BYOK, or cloud mode. Cloud uses reserve-and-settle. Template costs nothing. No embedding call beyond what `POST /search` already does.

## Events and audit

`search.answered` only when the outbox flag is on, ids only. No IP. No audit row.

## Security and privacy

The prompt contains the user's chunks. Do not log the prompt. Do not return other tenants' hits. `quote` must be copied from the retrieved chunk, not from the model.

## Edge cases

- Provider returns prose instead of JSON: 502, no partial answer.
- Citation id not in the hit set: drop it.
- Idempotency key reused with a different question: 409 `conflict`.

## Acceptance criteria

1. Given the flag off, when the route is called, then 404.
2. Given the flag on, template mode, and two hits, when the route runs, then `citations` are a subset of those hit ids and no provider client is called.
3. Given zero hits, when the route runs, then 200 with an empty answer and no provider call.
4. Given cloud mode and no session, when the route runs, then 401.
5. Given the same idempotency key and question in cloud mode, when the call repeats, then the provider is invoked once.

## Test plan

API test with the mock provider and a fixture source. Assert citation ids are a subset. One test for zero hits. No Playwright.

## Frontend wiring

Search overview and syllabus "Ask your notes" call this route when `cited_answers` is on. Show `answer` and the citations. Do not add save-as-card or follow-up. Those stay in `possible-missed-gaps.md`. The hint has no `BACKEND_GAP` comment. Wire the buttons that currently do nothing.

## Docs to update

`docs/ARCHITECTURE.md`: `POST /search/answer`, template fallback, cloud auth.

## Out of scope

Chat history, follow-up prompts, save-as-card, changing `POST /search`, and question-generation citation rules.

## Definition of done

- [x] Route documented
- [x] Mock-provider test green
- [x] Flag `cited_answers` default off
- [x] Hint wired without save-as-card

## Open questions

None.
