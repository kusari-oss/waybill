# Implementation Plan: pip reads setuptools metadata and a Pipfile (#2076, #2125)

**Branch**: `2012-setuptools-and-pipfile` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

`pip/setuptools.rs` turns setup.cfg and the literal subset of setup.py into the PEP 621 table the pip reader already reads (`manifest_doc`, D1–D3). The four functions that read `pyproject.toml` read that table instead. `pip/pipfile.rs` reads a Pipfile's sections (D4) through `declared_entry`, the old declaration closure. `declared_attach.rs` makes each `Pipfile.lock` package a direct dependency of the project in its directory (FR-003a). `passed_over.rs` retires two kinds (D6).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`. **Dependencies**: existing only (`toml`). **Testing**: `cargo nextest run --workspace`; `waybill-cli/tests/setuptools_and_pipfile.rs`, a module of `it`. **Constraints**: documents change only as predicted (`measurements/predictions.md`); quality bands checked against `[targets.expect]`.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependencies; setup.py is tokenised, never run |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: C122 gains one open-enum value; reason strings name their manifest |
| VI. Three crates | Pass: `waybill-cli` only |
| VII. Test isolation | Pass: synthetic trees, `--offline` |
| VIII. Completeness | Pass, strengthened: setup.cfg no longer leaves a document `complete` with its dependencies unread |
| IX. Accuracy | Pass: a computed value is recorded, never guessed |
| X. Transparency | Pass, strengthened |

## Phases

Research is the probe (`measurements/`). Tasks are in [tasks.md](tasks.md). `update-agent-context.sh` is not run, per the project's rule.
