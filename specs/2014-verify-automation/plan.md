# Implementation Plan: `make verify-local` and `make verify-pr`

**Branch**: `verify-automation` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Summary

The new files:
- `scripts/verify-local.sh` and `scripts/verify-pr.sh`;
- `scripts/verify/`: `mutate.py`, `fixture-diff.py` and `quality-diff.sh`, the copies each spec made;
- a `Makefile` with three targets;
- `docs/development/verify.md`.

## Constitution Check

Constitution 4.2.0. Principles I to VI cover waybill's code, and this adds none.

| Principle | Status |
|---|---|
| Pre-PR verification (4.1.0) | Pass: `verify-local` runs the gate as CLAUDE.md gives it, with both `--expect` signals |
| X. Transparency | Pass: each step quotes its tool's output |

## Phases

The research is this spec's measured problem. The tasks are in [tasks.md](tasks.md).
