---
id: T-019
title: Add plan, reset, and auto-reload on the credit balance
epic: E05-credits
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-001, T-002, T-004, T-006]
gaps: [settings-6]
screens: [Settings]
crates: [core, storage, api]
feature_flag: credits_plan
---

## Summary

`GET /credits/balance` gains tier, reset, and auto-reload. Default until changed: prepaid credits do not expire, `reset_at` is null, auto-reload is off. `POST /credits/topup` stays the mock purchase.

## User-visible behavior

Flag off: balance JSON stays `balance`, `reserved`, `available`. Signed out stays 401.

Flag on, signed in: the settings card shows tier name, a null reset, and auto-reload off. Buy still calls `POST /credits/topup` with the body `idempotency_key`.

Flag on, signed out: 401. No tier is shown. Local and bring-your-own-key calls still write no credit row.

## Current state

`CreditsBalance` in `crates/core/src/credits.rs` is the three numbers. `GET /credits/balance` requires a user. Top-up uses `MockPaymentProvider` and `TopUpRequest.idempotency_key`. `BACKEND_GAP(settings-6)` is in `AiModelsPanel.tsx`. The marketing line that credits never expire disagrees with a reset date on the settings design. This ticket records that and implements the default below.

## API contract

Flag on, 200:

```json
{
  "balance": 1000,
  "reserved": 0,
  "available": 1000,
  "tier": "prepaid",
  "reset_at": null,
  "auto_reload": {"enabled": false, "threshold": null, "amount": null}
}
```

Flag off: the three original fields only.

`PUT /credits/auto-reload`

```json
{"enabled": false, "threshold": null, "amount": null}
```

- Auth: required. 401 signed out.
- Flag off: 404.
- 200: the balance object.
- 400 if `enabled` is true. Auto-reload cannot be turned on in this ticket. The body may only store the off state. A true value is 400 `invalid` message `auto-reload is off`.

`POST /credits/topup` is unchanged, including the body idempotency key. Do not switch it to the header in this ticket.

Audit: successful top-up already writes `credit_change` when `audit_log` is on (T-006). This ticket does not add a route that changes balance except the existing top-up.

OpenAPI: the extra fields and the put route.

## Data model

New migration `credit_plans`:

| column | notes |
|---|---|
| user_id | primary key |
| tier | text, not null, default `prepaid` |
| reset_at | text, null |
| auto_reload_enabled | integer, not null, default 0 |
| auto_reload_threshold | integer, null |
| auto_reload_amount | integer, null |

Missing row reads as the JSON defaults. Down drops the table. No backfill of balances. Credits do not expire: no job clears `credits_ledger`.

## Business logic

`tier` is always `prepaid` in this ticket. There is no second tier to buy. `reset_at` stays null. Nothing writes a future reset date.

Top-up, reserve, settle, refund, and the daily cap stay as implemented.

## Local-only vs synced behavior

Signed out and local-only: 401, same as today. Signed-in: the plan row. Cloud AI charges still use the ledger. Local and byok: no credit row.

## AI and cost impact

No new charge. Display only, plus the existing top-up.

## Events and audit

No new action. Top-up keeps `credit_change`. No IP in the balance JSON.

## Security and privacy

Balance stays per user. Do not return another user's plan.

## Edge cases

- User with no plan row: defaults, not 404.
- `PUT` with `enabled` true: 400, row unchanged.
- Flag off: plan table ignored.

## Acceptance criteria

1. Given the flag off and a session, when `GET /credits/balance` runs, then the body has no `tier` key.
2. Given the flag on and no plan row, when `GET` runs, then `tier` is `prepaid`, `reset_at` is null, and `auto_reload.enabled` is false.
3. Given the flag on and no session, when `GET` runs, then 401.
4. Given `PUT` with `enabled` true, then 400 and a following `GET` still shows enabled false.

## Test plan

Extend `crates/api/tests/auth_phase5.rs` credits test. No Playwright.

## Frontend wiring

Remove `BACKEND_GAP(settings-6)`. The card shows `tier`, `reset_at` (hide the date line when null and show no invented expiry sentence), and auto-reload off. Buy stays `POST /credits/topup`. Flag off keeps the placeholder.

## Docs to update

`docs/ARCHITECTURE.md` and `Docs/LEARNING_ENGINE.md` or `docs/PAYMENTS_TODO.md`: prepaid credits do not expire, `reset_at` null, auto-reload off, mock top-up unchanged.

## Out of scope

Stripe, M-Pesa, live auto-reload charges, expiring balances, and the usage CSV (T-020).

## Definition of done

- [x] Migration drops `credit_plans`
- [x] Balance documented
- [x] Tests green
- [x] `settings-6` gap comment removed
- [x] Flag `credits_plan` default off

## Open questions

The settings design shows a reset date. The marketing page says credits never expire. Default implemented here: they do not expire, `reset_at` is null, auto-reload stays off. A later decision can set `reset_at` and allow `enabled: true` without a new route name.
