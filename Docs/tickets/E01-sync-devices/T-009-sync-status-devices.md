---
id: T-009
title: Report sync time, devices, and encryption on sync status
epic: E01-sync-devices
priority: P1
size: M
phase: 5
status: done
blocked_by: [T-002, T-004]
gaps: [library-4]
screens: [Library, Settings]
crates: [core, storage, api]
feature_flag: sync_status
---

## Summary

`GET /sync/status` tells the Library backup card the truth: when this account last pushed or pulled, which sync client ids have done so, and that encryption is off. The flag-off response stays the three fields returned today.

## User-visible behavior

Flag off: Library backup card and the Settings account "Last sync" line stay as they are. `GET /sync/status` JSON is `state`, `last_sync_at`, `message` only. Push and pull responses are unchanged and do not write `sync_cursors`.

Flag on, signed out: Library card shows the existing "sign in to sync" message. No device count. No encryption claim.

Flag on, signed in, no successful push or pull yet: `last_sync_at` is null. Library card keeps the line "Not synced yet". The badge is not "Up to date". The top-bar sync chip still treats a signed-in user as synced, matching today.

Flag on, after at least one successful push or pull: Library card shows that timestamp and how many device ids have synced. "Up to date" only when `last_sync_at` is present. Settings account "Last sync" shows the same timestamp. Encryption lines from `libraryPlaceholder` are not rendered, because `encrypted` is false.

Paid cloud AI does not change this card.

## Current state

`SyncStatus` in `crates/core/src/sync.rs` is `state`, `last_sync_at`, `message`. `crates/api/src/routes/sync.rs` `status` sets `last_sync_at: None` and picks `Synced` or `Offline` from `optional_user`. It never reads the database. It does not return 401. The Library gap note that says the page skips this route because it 401s when signed out is wrong; `useSync` skips the call itself when `enabled` is false.

`sync_cursors` (`user_id`, `device_id`, `cursor`, `last_sync_at`) is created in migration 005. `SyncEngine::push` and `SyncEngine::pull` in `crates/storage/src/sync_engine.rs` never insert or update that table. `device_id` on `SyncPushRequest` and `SyncPullRequest` is accepted and ignored.

`SyncDevice` in `study_core` includes `cursor`. Do not put that struct on the status payload. The cursor is a sync token, not a Library field.

`apps/web/src/sections/SourcesSection.tsx` hard-codes the badge "Up to date", the line "Not synced yet", and `libraryPlaceholder` encryption and device sentences. Both spots are marked `BACKEND_GAP(library-4)`. `AccountSyncPanel` reads `getLastSyncAt()` from `localStorage` key `study_last_sync_at`, which `useSync` writes on the client clock after push and pull. Nothing in storage encrypts file bytes. A search of `crates/` finds no encryption implementation.

## API contract

`GET /sync/status`

- Auth: optional, same as today. No session and a bad bearer both follow `optional_user`: signed out. Never 401.
- Flag off, 200:

```json
{
  "state": "offline",
  "last_sync_at": null,
  "message": "sign in to sync"
}
```

`devices` and `encrypted` are absent. `last_sync_at` is null for a signed-in caller too. `state` is `synced` when a session exists and `offline` otherwise. `message` is null when signed in.

- Flag on, signed out, 200:

```json
{
  "state": "offline",
  "last_sync_at": null,
  "message": "sign in to sync",
  "encrypted": false,
  "devices": []
}
```

- Flag on, signed in, no cursor rows, 200:

```json
{
  "state": "synced",
  "last_sync_at": null,
  "message": null,
  "encrypted": false,
  "devices": []
}
```

- Flag on, signed in, after push or pull, 200:

```json
{
  "state": "synced",
  "last_sync_at": "2026-11-21T12:00:00Z",
  "message": null,
  "encrypted": false,
  "devices": [
    {
      "device_id": "9b1c0a3e-7e2d-4f1a-9c0b-6d5e4f3a2b1c",
      "last_sync_at": "2026-11-21T12:00:00Z"
    }
  ]
}
```

`last_sync_at` on the status object is the maximum `last_sync_at` among that user's rows. `devices` is every row for that user, ordered by `last_sync_at` descending, then `device_id` ascending. Each item is `device_id` and `last_sync_at` only.

`encrypted` is the JSON boolean `false` on every flag-on response. There is no query, body, or environment variable that sets it to true in this ticket.

Errors: database failure while the flag is on returns `storage_error` (500) from `crates/api/src/error.rs`. Flag off does not touch the database, so this route still cannot 500 today.

Pagination: none. The array is the full set of cursor rows. Do not wrap it in the T-001 page envelope.

Idempotency: not used. GET has no body. Push and pull keep their current request bodies. No `Idempotency-Key` header.

Sync versus job: the handler reads rows and returns. No job.

`POST /sync/push` and `POST /sync/pull` keep their current success JSON. Flag on, after `Ok`, upsert the cursor row described below. Flag off, do not write. Empty `device_id`, or `device_id` longer than 128 characters, skips the upsert and still returns the current push or pull body. Do not add 400 for that case.

OpenAPI: extend the `SyncStatus` schema from T-004 with `encrypted` and `devices`. Document that those two fields are present only when `sync_status` is on. Regenerate `apps/web/src/lib/api-types.ts`. `api-client.ts` may gain the optional fields by hand; it does not have to import the generated file yet.

## Data model

No new table. `sync_cursors` already has the primary key `(user_id, device_id)`.

Flag row only. Next migration after `m20241121_006_foundations`, named `m20241121_007_sync_status_flag`. Insert `feature_flags` name `sync_status`, `enabled` 0. Add `sync_status` to the registry in `crates/api`. Down deletes that row. Do not put this insert into migration 006.

Upsert, flag on, successful push or pull:

| column | write |
|---|---|
| user_id | caller from `current_user` |
| device_id | request `device_id` when length is 1..=128 |
| last_sync_at | `Store::now()` (`clock.now_rfc3339()`), not `Utc::now()` and not the client clock |
| cursor | on insert, the pull request `cursor` or `""`; on pull update, replace `cursor` only when the request sent one; push never changes `cursor` |

No backfill of past syncs. Rows appear on the next push or pull after the flag is on. No tombstone. Deleting the user already cascades from migration 005 only where a foreign key exists; `sync_cursors.user_id` has no foreign key today. This ticket does not add one. Orphan cursor rows after account delete are acceptable.

Not part of sync pull payloads. Clients do not merge `sync_cursors`.

## Business logic

1. Resolve `sync_status` with `flags::enabled`.
2. Signed out: return `Offline`, message `"sign in to sync"`, null `last_sync_at`. Flag on adds `encrypted: false` and `devices: []`.
3. Signed in, flag off: return `Synced`, null `last_sync_at`, null message. Do not query cursors.
4. Signed in, flag on: load cursors for that `user_id` only. Zero rows: `Synced`, null `last_sync_at`, empty `devices`. One or more rows: `Synced`, max timestamp, full device list.
5. `state` is never `syncing` or `error` from this route. Those values stay client-side in `useSync` (`syncing` and `errored`).
6. `encrypted` is false because no storage path encrypts bytes. Do not read a config flag that could report true.

A signed-in user with no cursor still gets `state: synced` so `ShellTopBar` and `AccountSyncPanel` keep "Sync OK". The Library badge uses `last_sync_at`, not `state`, for "Up to date".

## Local-only vs synced behavior

Local-only (no session): `offline`, the sign-in message, no devices. Push and pull already require `current_user`, so no cursor row is written.

Signed-in: status reads that account's cursors. Device ids are the strings the web app stores in `localStorage` `study_device_id` and whatever id the desktop shell sends. Two clients produce two rows.

Paid cloud AI: no branch. Credits, providers, and usage events are untouched.

## AI and cost impact

None. No model call, no credit reserve, no `usage_events` row.

## Events and audit

No outbox event. Sync is not one of the five events in T-007. No audit row. IP stays on `auth_sessions.ip_hint` and, when T-006 is on, on `audit_log`. This payload has no IP and no user-agent.

## Security and privacy

Query cursors with the authenticated `user_id` only. Signed-out responses do not reveal whether any cursor exists. `device_id` is an opaque client id, not a secret, and is safe to show to that same account. Do not return the `cursor` column. Do not log device ids together with `x-forwarded-for`.

## Edge cases

- Flag flipped on with an empty `sync_cursors` table: status looks like "never synced" until the next push or pull.
- Push with `records: []`, which the Library "Sync now" button sends, still counts as a sync and updates `last_sync_at` when `device_id` length is valid.
- Two devices: two objects, `last_sync_at` is the later one.
- Same device syncs twice: one row, timestamp moves forward.
- `device_id` empty or longer than 128 characters: push or pull succeeds, row unchanged.
- Clock in tests is `FakeClock` via `Store::clock`. The timestamp in the response equals that clock.
- User A cannot see user B's device ids.

## Acceptance criteria

1. Given the flag off and a signed-in user, when `GET /sync/status` runs, then the JSON has no `devices` key, no `encrypted` key, and `last_sync_at` is null.
2. Given the flag off, when push succeeds, then `sync_cursors` has zero rows.
3. Given the flag on and no session, when `GET /sync/status` runs, then `state` is `offline`, `message` is `sign in to sync`, `encrypted` is false, and `devices` is empty.
4. Given the flag on, when push succeeds with a 36-character `device_id`, then one cursor row exists and a following status call lists that id and a `last_sync_at` equal to the fake clock.
5. Given two device ids have synced, when status runs, then `devices` has length 2 and the status `last_sync_at` equals the later row.
6. Given user B has a cursor row, when user A calls status, then A's `devices` does not contain B's id.
7. Given the flag on, when status returns, then `encrypted` is false.
8. Given push is called with `device_id` `""`, when it returns 200, then no cursor row is written.

## Test plan

Integration test next to `sync_pull_after_tenant_subject_create` in `crates/api/tests/auth_phase5.rs`, using the fake-clock helper pattern from `crates/api/tests/learning_phase4.rs`. Cover flag off, signed out, one device, two devices, empty `device_id`, and cross-user isolation. Assert the status JSON has no `cursor` and no `ip` key.

No Playwright. `apps/web` has no Playwright suite.

## Frontend wiring

Remove both `BACKEND_GAP(library-4)` comments in `apps/web/src/sections/SourcesSection.tsx`.

`useSync` exposes `last_sync_at`, `devices`, and `encrypted` from `GET /sync/status` when those fields are present.

`GET /flags`: when `sync_status` is false or the fields are absent, the Library card keeps today's placeholder sentences so a dark deploy does not blank the card. When the flag is true:

- Drop `encryption`, `encryptionDetail`, `devices`, and `devicesDetail` from the rendered card. Leave those keys in `apps/web/src/lib/placeholders/library.ts` only as the flag-off fallback.
- Badge label "Up to date" only when `last_sync_at` is a string. Otherwise do not show that badge.
- Show the server `last_sync_at`, not a new client-formatted slogan.
- Show the device count from `devices.length`. Zero devices and a null timestamp keep the existing "Not synced yet" line.

`AccountSyncPanel` "Last sync" uses the same `last_sync_at` when the flag is on. When the flag is off it keeps `getLastSyncAt()`. `study_last_sync_at` may still be written; it is not the source of the flag-on label.

`api-client.ts` `SyncStatus` gains optional `encrypted?: boolean` and `devices?: { device_id: string; last_sync_at: string }[]`.

No new settings panel. The "Sync & devices" nav item stays without a panel.

## Docs to update

`docs/ARCHITECTURE.md`: `GET /sync/status` field list, `sync_cursors` written on successful push and pull when `sync_status` is on, `encrypted` false until a storage encryption property exists.

## Out of scope

Pull, push, tombstones, and `recompute_card_states` behavior other than the cursor upsert. Device rename, revoke, and push notifications. A Settings "Sync & devices" panel. End-to-end or at-rest encryption. Returning `SyncDevice.cursor`. Changing `state` to `offline` for a signed-in user who has not synced yet. Foreign key from `sync_cursors.user_id` to `users`. Backfill of syncs that happened before the flag was on.

## Definition of done

- [x] Migration `007` applies and down removes only the `sync_status` flag row
- [x] `GET /sync/status` documented in the OpenAPI document, including the flag-gated fields
- [x] Auth-phase sync tests green, including the flag-off body and the isolation case
- [x] `BACKEND_GAP(library-4)` removed; flag-on Library card does not show the encryption placeholder
- [x] Gap `library-4` closed by this ticket
- [x] Flag `sync_status` default off

## Open questions

None. Signed-in with zero cursors stays `state: synced` so the existing top-bar chip does not flip to offline. The Library badge keys off `last_sync_at` instead.
