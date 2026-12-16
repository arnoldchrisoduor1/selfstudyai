---
id: T-050
title: Source pages panel with full-page viewer
epic: E13-tutor-experience
priority: P1
size: L
phase: 5
status: todo
blocked_by: [T-046]
screens: [Tutor]
crates: [ingest, storage, api, web]
---

## Summary

The right panel shows the source pages for the current section, with previous/next page buttons and a full-screen viewer for diagrams.

## Design

- Ingestion records page number and page image (or render on demand) per chunk. Audit what is stored today; add a migration and backfill if missing.
- `GET /materials/{id}/pages/{n}` returns the page image; `GET /tutor/sessions/{id}/pages` returns pages for the current section.
- Panel: thumbnail strip, up/down arrows to walk to adjacent pages beyond the section, full-screen modal with zoom and keyboard navigation.
- Non-paged sources (web, markdown) show the original text excerpt instead.

## Acceptance criteria

1. Opening a section shows its pages.
2. Prev/next moves outside the section range.
3. Full-screen shows a diagram legibly and closes with Esc.
4. Non-PDF source degrades to text excerpt.

## Test plan

Ingest a PDF fixture, assert chunk-to-page mapping; Playwright for viewer navigation.
