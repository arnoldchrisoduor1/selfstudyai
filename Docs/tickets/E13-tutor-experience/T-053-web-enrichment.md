---
id: T-053
title: Web enrichment of essential missing concepts
epic: E13-tutor-experience
priority: P2
size: L
phase: 6
status: todo
blocked_by: [T-046]
screens: [Tutor, Settings]
crates: [api, core]
feature_flag: web_enrichment
---

## Summary

For each section, the AI lists 1-3 essential things the material omits, a search tool fetches them, and they appear as labelled "From the web" cards with source URLs.

## Design

- Setting, off by default; disabled when offline.
- Fetch through a server-side allow-listed search/fetch adapter; summarise, never copy long passages; store URL and retrieval date.
- Cache per section and prompt version.
- Cost and credits follow the existing AI cost path.
- Web facts are tagged `web` and excluded from graded must-know unless the user adds them.

## Security

Treat fetched content as untrusted: strip scripts, cap size, defend against prompt injection (fetched text never acts as instructions).

## Acceptance criteria

1. Flag off makes no network calls.
2. A web card shows a URL and date.
3. Fetch failure leaves the lesson intact.

## Test plan

Fake fetch adapter; injection fixture test.
