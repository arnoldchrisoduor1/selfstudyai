---
id: T-018
title: Point the gateway key at the active provider
epic: E04-ai-providers
priority: P0
size: S
phase: 4
status: done
blocked_by: [T-017]
gaps: [settings-5]
screens: [Settings]
crates: [api]
feature_flag: inference_mode
---

## Summary

The settings gateway control shows the masked key of the provider the inference mode points at, replaces that key, and tests that provider. No second secret store. Cloud mode has no user key.

## User-visible behavior

Flag off: `AiModelsPanel` keeps `BACKEND_GAP(settings-5)`.

Flag on, mode `byok` or `local`: the card shows `has_api_key` and `api_key_hint` from that provider, the existing replace-key write, and `POST /ai-providers/test`. The raw key is never in a response.

Flag on, mode `cloud`: the card says the platform key is configured as a boolean `platform_key_configured`, true when `CLOUD_AI_API_KEY` is non-empty. No hint, no replace, no show. Test calls `CloudProvider` without returning the env value.

Flag on, mode `template`: the gateway block is hidden. There is no key.

## Current state

Keys live on each `AiProvider`. Responses already use `has_api_key` and `api_key_hint`. `POST /ai-providers/test` and `POST /ai-providers/default` exist. `BACKEND_GAP(settings-5)` is in `apps/web/src/components/AiModelsPanel.tsx`.

## API contract

No new secret route.

`GET /inference-mode` from T-017 gains, flag on:

```json
{
  "mode": "byok",
  "provider_id": "prov_1",
  "has_api_key": true,
  "api_key_hint": "sk-…ab12",
  "platform_key_configured": false
}
```

`has_api_key` and `api_key_hint` are null when the mode is `template` or `cloud`. `platform_key_configured` is true only for a non-empty `CLOUD_AI_API_KEY`, and only included so the cloud card can render. It is false in other modes.

Replace key: existing provider update. Test: `POST /ai-providers/{id}/test` for byok and local. For cloud, `POST /inference-mode/test` with an empty body, 200 `{ "ok": true }` or 502 `upstream_error`. Flag off: that test route is 404.

OpenAPI: the extra fields and the test route.

## Data model

No new column. Keys stay on `ai_providers`. The env var stays the cloud secret.

## Business logic

Resolve `provider_id` from T-017. Read the hint through the existing mask. Never serialize the stored key.

## Local-only vs synced behavior

Local-only can edit the byok or local key on this install. Cloud test is 401 when signed out, same as selecting cloud. Credits are not charged by the test. If the current test path charges, skip the charge for `POST /inference-mode/test` and document that. Prefer no ledger row.

## AI and cost impact

One short test call. No credit ledger row for the test.

## Events and audit

No event. Do not log the key or the env var.

## Security and privacy

Response has no raw key. Error bodies from the provider are passed through `upstream_error` only if that path already strips secrets. Do not attach the request payload.

## Edge cases

- Mode `byok` and the provider has no key: `has_api_key` false, hint null. Test returns 400 `invalid` message `api key required`.
- Env var set to whitespace: `platform_key_configured` false.

## Acceptance criteria

1. Given mode `byok` and a stored key, when `GET /inference-mode` runs, then the body has `has_api_key` true, a hint, and no field equal to the raw key.
2. Given mode `cloud`, when `GET` runs, then `has_api_key` is null and `platform_key_configured` matches whether the env var is non-empty.
3. Given mode `template`, when `GET` runs, then the hint fields are null.
4. Given mode `cloud` and no session, when `POST /inference-mode/test` runs, then 401.

## Test plan

Extend the AI provider API tests. Assert the raw key string is absent from the JSON. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(settings-5)`. The gateway block uses the fields above. Show, change, and test call the existing provider routes for byok and local. Cloud shows only the configured boolean and the cloud test route.

## Docs to update

`docs/ARCHITECTURE.md`: gateway key is the active provider or the env var, never a third store.

## Out of scope

A new key table, returning the cloud key, and credit pricing.

## Definition of done

- [x] OpenAPI updated
- [x] Test asserts the raw key is absent
- [x] `settings-5` gap comment removed
- [x] Same flag `inference_mode`, default off

## Open questions

None.
