---
title: "ADR 0003 — Riverpup replaces the Hecaton rebrand"
---

# ADR 0003 — Riverpup replaces the Hecaton rebrand

- **Status:** accepted
- **Date:** 2026-12-15
- **Supersedes:** the rebrand on `feat/hecaton-blue-mint`, which was never merged

## Decision

The product's new name is **Riverpup**, and its mascot is a river otter pup.
The owner chose it on 2026-12-15. The Hecaton rebrand on
`feat/hecaton-blue-mint` stops there and will not be merged.

One part of Hecaton is kept: the **Hecaton** and **Hecaton Light** themes.
They ship as two optional themes, under their own names, and neither becomes
the default (#814).

## What is not carried forward from `feat/hecaton-blue-mint`

- The app's visible name "Hecaton" (4059d7fc).
- The Guardian mark, its icon and brand tokens (e4621335, 64b8d762, fc6d1e46).
- "Arm" in place of "Place" in the app's text (5b186698, b27b2979, bb0f215c).
- Grouping the older themes as "Classic" in the theme picker (part of 621e196c).

Riverpup has its own name, theme and icon. The words the app uses for places,
lanes and the rest are being chosen for Riverpup, not taken from Hecaton.

Those words were settled later: see [ADR 0004](0004-lanes-replace-dens.html)
(lane, worker, nest).

## For later readers

- `feat/hecaton-blue-mint` stays on the remote for reference. Nothing on
  `main` depends on it.
- "Arm" is not a pending rename. The reminder to settle place → arm in the CLI
  and MCP before Hecaton merged no longer applies.
