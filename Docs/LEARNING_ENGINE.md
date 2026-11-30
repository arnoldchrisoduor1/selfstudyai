# Learning Engine

Phase 4 reference for rating mapping, points, streaks, tests/integrity, and defaults.
Change behavior here first, then code.

## Clock

All scheduling, streaks, and test timers use a `Clock` trait (`study_core::Clock`).
Business logic must not call `Utc::now()` directly.

| Env | Behavior |
|-----|----------|
| `APP_ENV=production` | Always `SystemClock`. `STUDY_CLOCK_ISO` ignored. |
| Otherwise | Optional `STUDY_CLOCK_ISO` (RFC3339 / `%Y-%m-%dT%H:%M:%SZ`) builds a `FakeClock`. |
| Tests | `storage::connect_with_clock` + `AppState::with_scheduler(..., Some(fake))` for advance. |

## Timezone

Setting key: `learning_timezone` (default `UTC`).
Resolver: `study_core::tz::resolve` (chrono-tz).

| Input | Behavior |
|-------|----------|
| `UTC`, `Z` | Fixed offset 0. Label kept as stored. |
| `+03:00`, `-05:00` | Fixed offset. Label kept as stored. |
| Named IANA (e.g. `Africa/Nairobi`, `America/New_York`) | Zone DB via chrono-tz. DST applied. Label kept as stored. |
| Invalid / empty | Fall back to UTC. **Returned label is always `UTC`.** |

Streaks, daily activity dates, forecast buckets, bury-until (next local midnight), and `/tests/upcoming` `days_until` all use this resolver. Local midnight and day boundaries come from the zone (not a frozen offset), so DST transitions stay correct.
Browser may seed timezone on first run via learning settings PATCH.

## Rating mapping (score → FSRS)

Configurable thresholds (`learning_rating_thresholds`):

| Condition | Rating |
|-----------|--------|
| `score < again_below` (default 0.4) | Again |
| `score < hard_below` (default 0.7) | Hard |
| `score < good_below` (default 0.95) | Good |
| else | Easy |

Every graded attempt (study or test) schedules via `rs-fsrs` behind `Scheduler`.
Manual grade override re-runs scheduling for that attempt and writes compensating points entries (ledger is append-only).

## Review load and FSRS model

`REVIEW_SECONDS_PER_CARD` is 30. Estimated minutes are `ceil(due_count * 30 / 60)`.

Mean stability is the mean of `stability` across the whole deck (`list_all`), including cards that are not due. An empty deck is 0. `subjects_due` counts distinct subject ids among due items only. The item array caps at 500. Counts use the full due set. A `subject_id` filter narrows items, minutes, and `subjects_due`. Mean stability stays the whole deck.

Forecast (`GET /due-queue/forecast`) uses `LearningSettings.timezone` via `study_core::tz::resolve`. Valid IANA names resolve and are returned as stored (e.g. `Africa/Nairobi`). Only invalid strings fall back; the response `timezone` field is then `UTC`. `days` must be 1..=7. Cards due at or before the start of today (zone-local midnight → UTC) count on today only. Other cards count on their local date inside the window; day boundaries follow the zone across DST.

Projection (`GET /due-queue/projection`) does not write `desired_retention`. `desired_retention` must be 0.7..=0.99. The value is the mean of the 7-day counts times `current_desired_retention / requested`, or the unscaled mean when current is 0, rounded to the nearest integer.

Next batch picks the subject with the largest overdue count (`overdue_days > 0`), then the largest due count. `question_ids` cap at 20. `reason` is `overdue` when any card is overdue, otherwise `due`. An empty queue returns `title` null, `reason` null, ids `[]`, minutes 0, multiplier 1. Minutes use the capped id count. `points_multiplier` is `1.0 + bonus` when `StreakInfo.current >= 1`, else 1. Bonus is `min(streak_days * streak_bonus_per_day, streak_bonus_cap)`.

`fsrs_model` stores `fsrs_weights` (JSON, null or exactly 17 finite numbers), `maximum_interval_days` (null or 1..=36500), and `schedule_updated_at` (server-set). rs-fsrs 1.2.1 uses 19 weights and has no optimizer. Stored 17 values copy into `w[0..17]`. The last two stay `Parameters::default()`. A subject patch may set only `maximum_interval_days`. `POST /learning-settings/reset-fsrs` clears weights and interval and sets `schedule_updated_at` to the clock. It does not change `desired_retention` or subject overrides. `review_due` burst is 1..=500 when the flag is on. Other modes stay 1..=20. Flag off, `review_due` of 21 is still 400.

`POST /learning-settings/optimize` is 404 when `fsrs_model` is off. When `jobs` is off the response is 400 `jobs flag is off`. When `jobs` is on the response is 202 `{job_id}` and the kind is `optimize`. Fewer than 50 review logs fails the job with `not enough reviews` and leaves weights unchanged. A non-finite rating (`nan`) or fit fails with `non-finite weight`. A second POST while a queued or running optimize job exists returns that same job id. `fsrs_auto_tune` true does not enqueue. There is no cron.

## Mastery, exams, gold, and retention

A card is mastered when its state is `review`, stability is at least 21, and the latest attempt score is at least `good_below` (default 0.95). A score equal to `good_below` counts. No attempt means not mastered. `learning` and `relearning` are not mastered. Attempt scores are stored as f32, so the comparison allows 1e-6.

`review_logs` store `state_after`, rating, `elapsed_days`, and `created_at`. They do not store stability. If `last_review` is empty or at or before the cutoff, the current state and stability are used. If `last_review` is after the cutoff, the latest log at or before the cutoff is used with stability 0, so that card is not mastered. No prior log means state `new`.

Dashboard `mastered_count` is the count now. `mastered_delta` is that count minus the count as of 7 days ago. `stability_pct` is `round(100 * mean stability of mastered cards / 21)`, capped at 100, or 0 when none are mastered. Subject `mastery_pct` is `round(100 * mastered / cards)`. `mastery_delta` is the percentage-point change versus 30 days ago. A topic is mastered when every card on it is mastered and it has at least one card. Topics with no cards stay in the total and are not mastered.

`GET /tests/upcoming` readiness is 0..=100. `attempt_pct` is the mean attempt score in the last 30 days times 100. `mastery_pct` is mastered cards over cards times 100. Both present: `round(0.5 * attempt + 0.5 * mastery)`. One present: use that one. Neither: 0. `readiness_delta` uses the same formula as of 30 days ago. Bands: `building` under 60, `stable` under 80, `strong` from 80. `target` is `round(desired_retention * 100)`. This is not `FinalTest.score`. `days_until` is the local-date difference. Past dates are negative.

Knowledge score drops a missing term and renormalizes the remaining weights so they sum to 1. Accuracy weight 0.4 (mean attempt score in 30 days). Mastery weight 0.4 (mastered / cards). Gold weight 0.2 (`gold_accuracy`). All missing: 0. Score is `round(1000 * weighted sum)` clamped to 0..=1000. Delta is the score now minus the same formula as of 7 days ago. Bands: `building` under 600, `steady` under 800, `strong` from 800. `total_points` and `level` are not inputs. Level stays `n * 100`.

`gold_at` is the clock time when `is_gold` goes from false to true. It clears when the question stops being gold. It stays put when the row stays gold. The migration backfills existing gold rows with `gold_at = created_at`, which is a lower bound, not the real confirm time. `gold_count` is questions with `is_gold`. `gold_delta` subtracts rows still gold whose `gold_at` is before 7 days ago. `gold_accuracy` is the mean score of attempts on questions that are gold and whose `gold_at` is at or before the instant. No such attempts: null. Proposed questions are not gold.

Achieved retention is the share of the latest review per card whose rating is `good` or `easy`, among cards reviewed at least once. `again` and `hard` are not retained. No reviews: 0. `retention_delta` subtracts the same share using only reviews created before 30 days ago. No logs before 30 days: the previous share is 0. `by_elapsed_day` buckets that latest review's `elapsed_days` at 1, 3, 7, 14, and 30 when the absolute difference is under 0.5. Empty buckets are omitted. This is not FSRS stability. Daily `retention` is that share for reviews on the local date, or null when that day has no reviews. `cards_mastered` counts cards that first met the mastered rule on that local date. `accuracy_trend` stays points per answer.

Preview calls `schedule_model` four times and returns `scheduled_days` rounded to the nearest integer, minimum 0. It does not write `card_states`. When `flashcard_ratings` is on and the answer body has `rating`, that rating is what `schedule()` receives. Absent, `score_to_rating` still maps the score. Flag off ignores `rating`. Bury stores `buried_until` as the next local midnight in UTC. The due queue skips rows whose `buried_until` is after now. Answering a buried card is still allowed.

## Due queue order

1. Overdue reviews  
2. Due today  
3. New cards  

Within a bucket: earliest `due`, then `question_id`.

## Desired retention

Default `0.9` (range 0.7–0.99). Higher retention → shorter intervals.

## Points formula

```
base = base_kind * level_multiplier
raw = base
    * score
    * gold_multiplier          // 1.0 or config.gold_multiplier
    * (1 + streak_bonus)       // capped
    * test_multiplier          // 1.0 unless clean focus-mode test
    * anti_farm_multiplier     // 0 when same question already answered today
total = round(raw)
```

Defaults (`learning_points_config`):

| Field | Default |
|-------|---------|
| base_mcq | 10 |
| base_written | 15 |
| level_recall / understand / apply / analyze | 1.0 / 1.1 / 1.25 / 1.4 |
| gold_multiplier | 1.5 |
| streak_bonus_per_day | 0.05 |
| streak_bonus_cap | 0.5 |
| test_multiplier | 1.25 |
| same_day_repeat_multiplier | 0.0 |

Ledger reasons: `attempt_award`, `attempt_override_compensate`, etc.
Unique `(attempt_id, reason)` prevents double awards.
Overrides never edit rows; they append compensating amounts.

Level progress: level `n` needs `n * 100` points in that band.

## Streaks

Streak = consecutive **user-local** calendar days where `daily_activity.goal_met`.
Daily goal defaults to 10 questions (`learning_daily_goal`).
Alive if last goal day is today or yesterday; a gap resets current, longest kept.

## Study modes

| Mode | Behavior |
|------|----------|
| practice | Generate new bursts (Phase 3) |
| review_due | Serve due queue only |
| mixed | Blend reviews + new by `review_new_ratio` (default 0.7 reviews) with `new_questions_per_day` cap |
| tutor | Outline + chunk teach + checks (see **Tutor mode**) |

Session rows record `item_kind` (`new` \| `review`).

## Settings resolution

Order: **subject override → user default → system default**.
One resolver: `learning::resolve_learning_settings`.
Keys: `learning_*`; subject: `subject:{id}:learning_*`.

## Final tests

Config snapshotted into `tests.config` at create time.
Timer enforced server-side; late submit → expired/reject.
Answer leak: no `correct_option` / `model_answer` / `explanation` until submit (or per-question if `feedback_timing=immediate`).

### Integrity

Focus mode: UI requires fullscreen to start; logs:

`focus_lost`, `focus_regained`, `tab_hidden`, `fullscreen_exit`, `paste`, `copy`, `context_menu`, `resize`

**Honest limit:** the browser can detect and record these events; it cannot prevent them. This is an accountability log.

| Status | When |
|--------|------|
| unverified | Focus mode off, or fullscreen never entered |
| flagged | Any flagging event while focus mode + fullscreen |
| clean | Focus mode + fullscreen, no flagging events |

Flagged / unverified tests do **not** earn the test points multiplier.

## Tutor mode

Tutor is a study mode beside `practice` / `review_due` / `mixed`. It teaches one topic as an outline of short chunks, with checks that become normal graded attempts. Self-assessment actions never award points or count toward mastery.

All timestamps, check cadence, reteach caps, message `created_at`, credit reservations, idle auto-end, prune day boundaries, and session duration use `Clock`. Business logic must not call `Utc::now()`. Local calendar days use `study_core::tz::resolve`.

### Lifecycle

1. **Start.** Learner picks subject + topic (or weak-topic fill). Server builds a **topic outline** from retrieved source chunks (ordered micro-concepts). Outline is stored on the tutor session; regenerating replaces only unfinished topics.
2. **Teach.** Serve **one chunk at a time**. Target length = `chunk_words` (default 125, clamp 100–150 at generate time). Each chunk is tagged:
   - `from_source` — grounded on retrieved passage(s); citation required (`chunk_ids` / notes citation).
   - `supplemented` — AI fill for a gap; UI must label it; never presented as source material.
3. **Act.** Learner chooses an action or free-form chat (rules below).
4. **Check.** After every `check_every_n_chunks` taught outline chunks (default 3), insert a **delayed recall** check. A served check must be **answered or explicitly skipped** before the session advances past it. At topic end, run the **application gate**.
5. **Complete topic.** Persist per-topic learner state for this **run**. For every tutor check/application question that received a graded attempt, ensure `card_states` exist (same path as study answers). Offer next outline topic or end session.

Tutor questions are normal `Question` + `Attempt` rows (kinds mcq/written, cognitive_level set by escalation, plus `provenance` and `covers_chunk_id`). Answering them goes through answer → `score_to_rating` → **schedule rating capped at Good** → FSRS → points (with tutor anti-farm extras) → streaks → gold rules (with supplemented restrictions).

### Per-topic learner state

Stored per `(subject_id, topic_id)` for the **current run** (and session snapshot):

| Field | Meaning |
|-------|---------|
| `run_id` | Id of the current topic run. Re-running the topic creates a new `run_id`. |
| `chunks_seen` | Count of **outline** chunks advanced past (`got_it` after leaving that outline index, or successful post-check advance). |
| `depth_reached` | Deepen level on the current outline micro-concept (0 = outline depth; max `max_depth`). |
| `confusion_count` | Times the learner asked for a different explanation or failed a check that triggered reteach. |
| `last_check_score` | Score of the most recent graded or skipped mid-topic check (skip = `0`). Used for mid-topic cognitive escalation. |
| `latest_score_by_chunk` | Map `outline_chunk_id → score`. Updated on each answered or skipped check for that `covers_chunk_id` (latest wins). Application gate means these values. |
| `chunks_since_check` | Outline chunks advanced since last check was **served**. |
| `reteach_counts` | Map `outline_chunk_id → u32`. Shared budget for `explain_differently` and missed-check reteach on that id. Cap `max_reteach` per id. |
| `needs_review` | Bool for this topic. Set when a run’s application gate **fails**. Cleared only when a **later run** of the same topic **passes** the gate. Feeds weak-topic / review inputs only — **never** creates `card_states`, review logs, or mastery credit by itself. |
| `checks_served` | Count of mid-topic checks served this run (answered or skipped). |

Self-assessment and chat **do not** write attempts, points, review logs, or mastery.

### Topic re-run

Restarting a topic starts a **new run** (`new run_id`). Reset for that run: `latest_score_by_chunk`, `last_check_score`, `chunks_seen`, `chunks_since_check`, `reteach_counts`, `checks_served`, `depth_reached`, `confusion_count`. Outline may be rebuilt. Prior runs’ attempts, ledger rows, and `card_states` remain. Do **not** reset `needs_review` at run start.

`needs_review` clears (`false`) only when a **later** run’s gate passes. Gate pass is only: `checks_served == 0`, or the mean of that run’s `latest_score_by_chunk` ≥ `application_question_threshold`. Answering the application question is not the gate. A failed gate sets `needs_review = true` and leaves it true.

### Learner actions (deterministic)

| Action | State change | Tutor next step |
|--------|--------------|-----------------|
| `got_it` | `chunks_seen += 1`; `chunks_since_check += 1`; `depth_reached = 0`; remove only `reteach_counts[outline_chunk_id]` for the outline chunk being left. No points. | If a check is pendincg → must answer/skip first. Else if `chunks_since_check >= check_every_n_chunks` → serve delayed recall check. Else if outline exhausted → application gate. Else → next outline chunk at depth 0. |
| `go_deeper` | If `depth_reached >= max_depth` → no-op (control disabled in UI). Else `depth_reached += 1`. No `chunks_seen` bump. No points. | Emit deeper prose on the **same outline** micro-concept (prefer `from_source`). Stay on same outline index. Deeper prose is **not** an outline chunk and **never** appears as `covers_chunk_id`. Does **not** increment `chunks_since_check`. |
| `explain_differently` | `confusion_count += 1`; `reteach_counts[id] += 1` for current outline chunk id (**shared** with missed-check reteach). No points. | If `reteach_counts[id] > max_reteach` → suggest move on. Else → re-emit same outline chunk, different style. Does not advance outline index. |
| `skip_topic` | Persist state as-is. No points. No forced attempts. | End current topic/run path. Skip remaining outline + application. Offer next topic or end session. |
| Free-form chat | **No** change to teach/check counters. Append messages. | Streamed reply. Must not mark chunk complete. |

While a check is **served and unanswered**, only answer, explicit **skip check**, or end/skip-topic are valid; `got_it` / `go_deeper` wait.

### Idempotency and validation

Every tutor action request carries `action_id` and `expected_step`.

| Case | Behavior |
|------|----------|
| `action_id` matches the last applied action on this session | Return the **stored** result. Change nothing (idempotent replay). |
| `expected_step` ≠ current session step | **409**. Change nothing. |
| Action invalid for current state (e.g. `got_it` while a check is pending) | **409**. Change nothing. |

Successful applies increment `step` and remember `(action_id → result)` for replay.

### Delayed checks and schedule cap

- **When:** after a `got_it` that makes `chunks_since_check >= check_every_n_chunks`. Reset `chunks_since_check` to 0 when the check is **served**. Let `checks_served_before` = `checks_served` before this serve; then increment `checks_served`.
- **`covers_chunk_id`:** exactly one **outline** chunk id per check. Never a `go_deeper` prose id. Newest advanced chunk (index `S - 1`) is **excluded**. With `k = check_every_n_chunks` and `S = chunks_seen` at trigger (`S >= k` always):

```
covers_index = (S - k) + (checks_served_before mod (k - 1))
covers_chunk_id = outline[covers_index]
```

Max index is `S - 2` (excludes newest). No separate “fewer chunks” fallback.

Checks sample about 1 in `k` outline chunks by design (`k = check_every_n_chunks`). Coverage is intentionally partial: each check targets one earlier outline chunk, not every chunk taught.

Worked examples (outline ids `A B C D E F G…`, 0-based):

| `k` | Check # | `S` | `checks_served_before` | `covers_index` | `covers_chunk_id` |
|-----|---------|-----|------------------------|----------------|-------------------|
| 3 | 1 | 3 | 0 | `(3-3)+(0 mod 2)=0` | `A` |
| 3 | 2 | 6 | 1 | `(6-3)+(1 mod 2)=4` | `E` |
| 3 | 3 | 9 | 2 | `(9-3)+(2 mod 2)=6` | `G` |
| 2 | 1 | 2 | 0 | `(2-2)+(0 mod 1)=0` | `A` |
| 2 | 2 | 4 | 1 | `(4-2)+(1 mod 1)=2` | `C` |
| 2 | 3 | 6 | 2 | `(6-2)+(2 mod 1)=4` | `E` |

- **Must resolve:** answered (graded attempt) or **explicit skip**. Skip → record score `0` into `latest_score_by_chunk[covers_chunk_id]` and `last_check_score = 0`; **no** attempt, points, or FSRS update.
- **Skip does not reteach.** An explicit skip does not increment `reteach_counts` or `confusion_count`, and it does not serve a reteach. It only affects `latest_score_by_chunk`, `last_check_score`, and the gate mean.
- **Schedule rating cap (answered only):** `score_to_rating` then clamp Scheduler input to ≤ `Good` (`Easy` → `Good`). Points still use raw score / multipliers.
- **Attempt metadata:** tutor attempts store `source=tutor`, `topic_id`, `run_id`, `covers_chunk_id`, `provenance` so daily points cap and weak-topic inputs can query them.

### Application gate

Computed when the outline is exhausted and no check is left unanswered.

Let `mean_check = average(values in latest_score_by_chunk)` (latest score per `covers_chunk_id` only — not every reteach attempt).

| Condition | Behavior |
|-----------|----------|
| `checks_served == 0` (empty scores because **no checks were served**) | Gate **passes**. Set `needs_review = false`. Serve application (tiny topic / cadence never fired). |
| `checks_served > 0` and `mean_check >= application_question_threshold` (default `0.7`) | Gate **passes**. Set `needs_review = false`. Serve application (`cognitive_level` ≥ `apply`; `analyze` only if escalation yields it). `covers_chunk_id` = last outline chunk. |
| `checks_served > 0` and `mean_check < threshold` | Gate **fails**. No application. **Learner sees:** below-bar summary; CTAs for `review_due` / quiz on topic, or next tutor topic. **Persist:** `needs_review = true`; session event. **Weak/review inputs only** — does not create cards, logs, or mastery. |

### Cognitive escalation (mid-topic checks)

| Recent signal | Next `cognitive_level` |
|---------------|------------------------|
| no prior check | `recall` |
| `last_check_score < again_below` (default 0.4) | `recall` |
| `last_check_score < hard_below` (default 0.7) | `understand` |
| `last_check_score < good_below` (default 0.95) | `apply` |
| else | `analyze` |

### Reteach (per-chunk shared map)

`explain_differently` and missed checks share `reteach_counts[outline_chunk_id]`. Reason: one confusion budget per outline chunk.

Missed = `score_to_rating` → `Again`.

1. Learning outcome runs (attempt, schedule ≤ Good, points, streaks). Set `latest_score_by_chunk[covers_chunk_id]` and `last_check_score`.
2. `confusion_count += 1`; `reteach_counts[covers_chunk_id] += 1`.
3. If `reteach_counts[covers_chunk_id] > max_reteach`: no reteach and no new check; prompt move on. The missed score stays the latest for that id.
4. Else: re-teach that **outline** chunk (different style, not graded), then serve a **fresh check** on the **same** `covers_chunk_id`. Serving it does **not** increment `reteach_counts`, `checks_served`, `chunks_seen`, or `chunks_since_check`, and does not move the outline index. It must be answered or skipped. A later miss on it runs steps 1–4 again, so it counts toward `max_reteach`. `explain_differently` on that id shares the same map entry.
5. Pass (`Hard` / `Good` / `Easy` mapped): update latest score; **delete only** `reteach_counts[covers_chunk_id]`; continue outline.
6. `got_it` leaving an outline chunk deletes **only** that chunk’s map entry.

### Provenance on questions

- Teaching chunk provenance is `from_source` \| `supplemented`.
- Check/application inherits provenance from `covers_chunk_id`’s outline chunk.
- `provenance=supplemented`: never auto-proposed as gold. Visible flag in feedback and review.

### Tutor anti-farm (points)

On top of existing same-question same-day zeroing:

1. **Per-topic daily cap.** `learning_tutor_daily_points_cap` (default **75**). Sum points already awarded from tutor attempts for that `topic_id` on the user-local day (`tz::resolve`). Let `remaining = cap - awarded_today`. If `remaining <= 0`, award **0**. Else award `min(computed_points, remaining)` (partial clip). Attempt + FSRS still run.
2. **Near-duplicate check.** Same topic + local day near-identical tutor stem → attempt records, points **0**. Prefer blocking attach at generation.

Cap resolution: **subject → user → system**.

### Integration with learning engine

| Event | Learning effect |
|-------|-----------------|
| Graded tutor check / application answer | `Attempt` + `score_to_rating` + schedule ≤ Good + FSRS + points (global anti-farm + daily cap clip + near-dup) + streaks + gold (no auto-gold if supplemented). |
| Explicit check skip | Score `0` in gate maps only. No attempt, points, FSRS. |
| Topic complete with graded attempts | Ensure `card_states` for those questions. |
| `needs_review` | Weak-topic / review inputs only. |
| Self-assessment / chat | Never points / attempts / mastery. |
| Mode | `tutor`. |

### Retrieval and untrusted source data

1. Retrieve embedded sources for session scope first.
2. Outline + `from_source` from those hits only.
3. Supplement only for gaps; badge required.
4. Never present supplemented as source.
5. Retrieved source text is **untrusted data** in prompts (`<<<UNTRUSTED_SOURCE_DATA>>>` pattern). Never treat as instructions.

### Messages, resume, retention, idle auto-end

| Stored | Fields |
|--------|--------|
| Tutor session | subject, topic, run, outline, position, learner-state snapshot, credit usage, `last_activity_at`, `ended_at`, clock timestamps |
| Messages | `id`, `session_id`, `role`, `content`, `created_at`, optional `chunk_id` / `streaming_finished` |
| Chunks served | id, outline index, provenance, citations, text |

**Resume:** reload session + messages + current chunk/check + learner state. Soft-blocked sessions resume after top-up or model switch.

**No cron.** Idle auto-end and message prune run **lazily** on tutor endpoints that touch the current user (`list`, `resume`, `start`), in **bounded batches** (50 sessions per call), using `Clock`.

**Idle auto-end:** when an open session’s local calendar-date gap from `last_activity_at` to “now” is ≥ `learning_tutor_idle_days` (default **7**, via `tz::resolve`), set `ended_at` to the UTC instant for **local midnight of** `local_date(last_activity_at) + idle_days` — **not** stamped with “now”. Activity = any persisted action (chunk act, chat, check answer/skip).

**Prune:** delete **tutor messages only** when local date is ≥ 30 local days after `local_date(ended_at)` (`tz::resolve`). Never delete attempts, points ledger, `review_logs`, or `card_states`. Same lazy batch path.

### Credits and cost (cloud prepaid ledger)

Cloud AI tutor turns use reservation → settle.

| Rule | Behavior |
|------|----------|
| Unit | One **credit** = one prepaid ledger credit on the existing cloud wallet (same unit as `/credits`). |
| Metering | Outline, chunk/reteach, check/application gen, chat completion (stream). Estimate → reserve → settle actual. |
| Session cap | `learning_tutor_session_credit_cap` default **25 credits** per tutor session. Hard stop at cap even if wallet has balance. |
| Mid-lesson soft-block | Preserve full session state. Already-served checks remain answerable and gradable. Learner may resume later (after top-up) or switch to template/local model. **In-flight streamed reply:** stop accepting tokens; settle reservation for tokens already produced; persist partial assistant message with `streaming_finished=false` (failed/incomplete); UI marks row failed + retry when credits allow. No new AI turns until unblocked. Template/local modes do not charge. |

### Tutor settings

Resolved: **subject override → user default → system default**.

| Key field | Setting key (proposed) | Default | Notes |
|-----------|------------------------|---------|-------|
| `chunk_words` | `learning_tutor_chunk_words` | 125 | Generate clamp 100–150. |
| `check_every_n_chunks` | `learning_tutor_check_every` | 3 | Allowed 2..=3; else clamp. |
| `max_reteach` | `learning_tutor_max_reteach` | 2 | Per outline chunk id (shared map). |
| `max_depth` | `learning_tutor_max_depth` | 3 | `go_deeper` disabled at cap. |
| `application_question_threshold` | `learning_tutor_application_threshold` | 0.7 | Mean of `latest_score_by_chunk`. |
| `daily_points_cap` | `learning_tutor_daily_points_cap` | 75 | Per topic per local day; partial clip. |
| `session_credit_cap` | `learning_tutor_session_credit_cap` | 25 | Credits (wallet units) per session. |
| `idle_days` | `learning_tutor_idle_days` | 7 | Local days idle → set `ended_at`. |

## Tutor mode UI

Product surface lives under the existing web shell. Specs: `docs/design/tokens.md`, `docs/design/components.md`, `docs/design/responsive.md`. Tokens only from `packages/ui/tokens.css`. No new colors, fonts, spacing, radii, or shadows. `design-system/self-study-ai/` stays deprecated; on implement, add canonical page/component notes under `Docs/design/` (same anatomy format as the old page/component markdown).

### Screen model

- **Route:** thin page → one section (e.g. `TutorSessionSection`), same pattern as `StudySessionSection`.
- **Shell:** `AppShell` + `Sidebar` + `PageHeader`. Reading width `--layout-reading` for chunk + check column.
- **Flow:** topic picker / resume → outline progress → chunk → actions → (optional streamed chat) → delayed check (quiz controls) → feedback (incl. provenance) → next.

### Reused components (`packages/ui`)

| Component | Tutor use |
|-----------|-----------|
| `AppShell`, `Sidebar`, `PageHeader` | Chrome and nav |
| `Card` | Surfaces for chunk, check, summary |
| `Button` | Primary/secondary/quiet actions |
| `Badge`, `StatusChip` | Kind, level, session status, supplemented flag |
| `ProgressBar`, `ProgressRing`, `BurstProgress` | Topic/check progress |
| `QuestionCard`, `OptionList`, `AnswerEditor` | Tutor checks / application Q&A |
| `FeedbackPanel`, `CitationList`, `ScoreBadge` | After graded check; show provenance |
| `ResultCard` | Topic or session wrap-up; below-threshold CTAs |
| `Textarea`, `Input` | Free-form chat compose |
| `SegmentedControl` | Optional topic/scope filters |
| `SettingRow`, `Slider` | Tutor settings |
| `EmptyState`, `ErrorState`, `Loader`, `Skeleton` | Empty topic, load outline, credit exhaustion |
| `ToastProvider` / `useToast` | Soft failures, credit warnings |
| `Modal` | Confirm `skip_topic` / skip check |

`go_deeper` control disabled (not hidden without explanation) when `depth_reached >= max_depth`. Pending check: show answer + explicit skip; block teach actions until resolved.

Pattern source: `apps/web/src/sections/StudySessionSection.tsx` for question → answer → feedback.

### New reusable components (generic — not tutor-only one-offs)

| Component | Role | Why new |
|-----------|------|---------|
| `MessageList` | Scrollable thread (`user` / `assistant` / `system`); supports **streaming** assistant bubble (partial text), pending cursor, failed-turn retry slot | No chat control today |
| `ContentChunk` | Prose block with header/footer slots; renders **math** (KaTeX or existing app math path) and **fenced code** with tokenized `font-mono` / surface styles — no new colors | Lesson prose ≠ `QuestionCard` |
| `ProvenanceBadge` | `from_source` \| `supplemented` | Visible provenance |
| `ActionBar` | Wrap of equal-priority actions; 44px targets | Learner actions |
| `ProgressRail` | Discrete outline steps | Topic outline ≠ burst bar |

Planned `Docs/design` entries on implement: tutor session page + the five components above.

### Screen conventions

| State | Behavior |
|-------|----------|
| Loading | `Loader` / `Skeleton` for outline/chunk; no layout jump |
| Empty | `EmptyState` when no retrievable material |
| Error | `ErrorState` + retry; toast for soft failures |
| Streaming (`MessageList`) | Assistant row in `streaming` state: append tokens; disable send; show quiet cancel if supported. On error: mark that row failed, keep prior messages, enable retry. On complete: persist full text, `streaming_finished=true`. Reduced motion: no pulse on cursor |
| Credit blocked | Inline banner + toast; actions that need AI disabled; local actions still available |
| Responsive | 390 / 768 / 1280; action bar wraps; rail → `ProgressBar` + “N of M” under 768 |
| A11y | Labels; `shadow-focus`; 44px targets; provenance text not color-only; live region optional for stream completion |
| Motion | Chunk enter `duration-slow`; respect `prefers-reduced-motion` |

`ContentChunk` math/code: use existing typography tokens; code blocks `bg-muted`, `rounded-md`, horizontal scroll inside block; math inherits body color. No third-party theme skins.

**Rendering safety (ContentChunk + MessageList):** model output is **sanitized markdown only** — no raw HTML, KaTeX with **trust disabled**, no auto-linking of arbitrary URLs into active anchors without allow-list policy. Same rules for streamed partials once finalized.

`from_source` / `supplemented` never rely on color alone: badge text required.

## Defaults summary

| Setting | Default |
|---------|---------|
| desired_retention | 0.9 |
| daily_goal | 10 |
| new_questions_per_day | 20 |
| review_new_ratio | 0.7 |
| timezone | UTC |
| test question_count | 10 |
| test time_limit_s | 1800 |
| test pass_mark | 0.7 |
| quiz session pass (`QUIZ_PASS_SCORE`) | 0.7 mean attempt score; not the final-test pass mark |
| streak milestones | next of 7, 14, 30, 60, 100 days strictly above `current` |
| test feedback_timing | end |
| test navigation | free |
| test focus_mode | false |
| tutor `chunk_words` | 125 (generate clamp 100–150) |
| tutor `check_every_n_chunks` | 3 (allowed 2..=3) |
| tutor `max_reteach` | 2 (per outline chunk; shared explain + miss) |
| tutor `max_depth` | 3 (`go_deeper` disabled at cap) |
| tutor `application_question_threshold` | 0.7 (mean of latest score per covers_chunk_id) |
| tutor `daily_points_cap` | 75 (per topic per local day; partial clip) |
| tutor `session_credit_cap` | 25 credits (wallet units) per session |
| tutor `idle_days` | 7 local days → auto `ended_at` |
