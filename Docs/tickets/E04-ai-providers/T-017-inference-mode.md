---
id: T-017
title: Store the workspace inference mode and template fallback
epic: E04-ai-providers
priority: P0
size: M
phase: 4
status: done
blocked_by: [T-001, T-002, T-004]
gaps: [settings-9]
screens: [Settings]
crates: [core, storage, ai, api, questions]
feature_flag: inference_mode
---

## Summary

One setting chooses template, local, bring-your-own-key, or app-credit cloud. Generation, grading, and embeddings go through that mode. `GET /ai-providers` stays the config list.

## User-visible behavior

Flag off: provider list and calls behave as today. Nothing marks a product mode. Settings model cards stay on the placeholder. `settings-9` is not tagged `BACKEND_GAP` in the frontend. The cards in `AiModelsPanel` still switch to the stored mode when the flag is on.

Flag on: the settings cards read and write the mode. Template is the fallback when the selected provider errors, so a burst still returns. Cloud mode requires a signed-in user. Local-only users can pick template, local, or bring-your-own-key. They cannot pick cloud.

Changing the mode sets `needs_reembed` on sources the same way an embedding-model change does today.

## Current state

`GET /ai-providers` lists `openai_compatible`, `ollama`, and `mock`. `CloudProvider` in `crates/ai/src/cloud.rs` uses `CLOUD_AI_API_KEY` from the environment. `crates/ai/src/factory.rs` picks an implementation from provider rows. No workspace mode. No template generator.

## API contract

`GET /inference-mode`

- Auth: optional.
- Flag off: 404.
- 200:

```json
{"mode": "template", "provider_id": null}
```

`mode` is `template`, `local`, `byok`, or `cloud`. `provider_id` is the `ai_providers` id for `local` and `byok`, null for `template` and `cloud`.

`PUT /inference-mode`

```json
{"mode": "byok", "provider_id": "prov_1"}
```

- 200: the same shape.
- 400 if `local` or `byok` has no `provider_id`, or the id is not that kind (`ollama` for local, `openai_compatible` for byok).
- 401 if `mode` is `cloud` and there is no session.
- 404 if the flag is off.

Idempotency: not required. The put is a small setting write. No job.

OpenAPI: both routes. `GET /ai-providers` unchanged.

## Data model

New migration. One row table `inference_mode`:

| column | notes |
|---|---|
| user_id | text, primary key. Empty string means the local-only install |
| mode | text, not null |
| provider_id | text, null |
| updated_at | RFC3339 |

Default row is not required. Missing row means `template`. Down drops the table.

A mode change sets `sources.needs_reembed = 1` for that tenant, same as today's embedding model change.

## Business logic

Factory used by `questions` and ingest embeddings:

1. Resolve the row for the tenant.
2. `template`: `TemplateProvider` in `crates/ai` returns deterministic text from the prompt's source excerpts. It does not call the network. Question schema validation, citation checks, and the cognitive mix in `crates/questions` still run.
3. `local`: the Ollama provider id.
4. `byok`: the OpenAI-compatible provider id. The key stays on that row.
5. `cloud`: `CloudProvider` with `CLOUD_AI_API_KEY`. No user key.
6. If local, byok, or cloud returns an error, call `TemplateProvider` once and return that result. The HTTP handler adds no new error in that case. A tracing warn records the provider failure class, not the prompt.

`questions` does not grow a second switch. It calls the factory.

## Local-only vs synced behavior

The row is keyed by user id, or `""` for local-only. It is not in `SYNC_TABLES`. Each API install has its own mode. Cloud is rejected for local-only.

Embeddings follow the mode. Template embeddings: keep the current hash-based or mock embedding the factory already uses when no provider is configured. Do not invent a new vector format.

## AI and cost impact

Cloud mode spends credits on the existing path. Template, local, and byok do not write credit rows. A fallback to template after a cloud error does not settle a charge if the reserve was released by the existing error path. Do not double-charge.

## Events and audit

No new event. No IP. Keys never appear in mode JSON.

## Security and privacy

`PUT` cannot set a raw key. Cloud does not accept `provider_id`. Do not return `CLOUD_AI_API_KEY`.

## Edge cases

- Missing row: `template`.
- Provider deleted after it was selected: factory falls back to template and `GET` still returns the stored id. `PUT` of that id again is 400.
- Flag off: factory stays on today's selection. The table may exist.

## Acceptance criteria

1. Given the flag off, when `GET /inference-mode` runs, then 404 and generation is unchanged.
2. Given the flag on and no row, when `GET` runs, then `mode` is `template`.
3. Given `PUT` cloud with no session, then 401.
4. Given local mode and the Ollama provider errors, when a burst is generated, then the response is still a valid burst from the template provider.
5. Given a mode change from `template` to `local`, when it saves, then sources for that tenant have `needs_reembed` true.

## Test plan

API test with the mock provider. One questions test that a failing provider still returns a burst. No Playwright.

## Frontend wiring

`AiModelsPanel` cards call `GET` and `PUT /inference-mode` when the flag is on. Local, custom API, and app credits map to `local`, `byok`, and `cloud`. Template is the fourth state when nothing else is selected. Flag off leaves the cards as they are. `settings-5` gateway controls stay on T-018.

## Docs to update

`docs/ARCHITECTURE.md`: mode enum, template fallback, cloud env key.

## Out of scope

Gateway show-key UI (T-018). Credit pricing (E05). New question types. A model catalog or failover chain beyond this single fallback.

## Definition of done

- [x] Migration drops `inference_mode`
- [x] Routes documented
- [x] Fallback test green
- [x] Flag `inference_mode` default off

## Open questions

None.
