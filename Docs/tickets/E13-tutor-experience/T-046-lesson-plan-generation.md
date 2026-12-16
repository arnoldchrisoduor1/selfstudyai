---
id: T-046
title: Section-level lesson plan generation
epic: E13-tutor-experience
priority: P0
size: L
phase: 5
status: todo
blocked_by: [T-004]
screens: [Tutor]
crates: [core, api, storage]
feature_flag: tutor_lesson_plan
---

## Summary

At session start, group a topic's chunks into sections and have the AI write a structured lesson per section from the full chunk text. This replaces the 125-word "Chunk N" steps.

## User-visible behavior

Each step is a titled section showing: summary, key points, a "Did you know?" fact, a real-world example, a common pitfall, and 2-3 must-know facts. Flag off keeps today's steps.

## Current state

`build_outline` in `crates/api/src/tutor_flow.rs` makes one step per chunk and truncates to `chunk_words` (125).

## Design

- Group 1-3 consecutive chunks per section by token budget and heading boundaries.
- One model call per section, full text in, JSON out. Validate against a schema; retry once; on failure mark the section `unavailable` (no canned text).
- Persist the plan per (topic, prompt_version) and reuse it for later sessions. Regenerate on "Explain differently".
- The `must_know` list is the single source for tutor checks (T-047) and quiz topic coverage.
- Generation is lazy: first section on start, others in the background.

## Data model

`tutor_lessons(id, topic_id, section_index, title, body_json, prompt_version, chunk_ids, created_at)`.

## Acceptance criteria

1. A 500-word chunk's lesson draws on facts from the whole chunk.
2. Every section has title, summary, key points, example and must_know.
3. Second session on the same topic reuses the stored plan without a model call.
4. Model failure shows an honest unavailable state, not template text.

## Test plan

API tests with a fake model: shape, reuse, failure. Unit test for section grouping.

## Out of scope

Callout rendering (T-049), checks (T-047).
