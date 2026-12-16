# Contract: identity technique and confidence (spec 1964)

| Component | CycloneDX `evidence.identity[0]` | SPDX 2.3 and SPDX 3 D1 annotation |
|---|---|---|
| file-level (`?file-sha256=` package URL): binary, device code, static library, archive, contained copy | `confidence: 1.0`, `methods: [{technique: "hash-comparison", confidence: 1.0}]` | `{"technique": "hash-match", "confidence": 1.0}` |
| file tier (no package URL) | unchanged: `hash-comparison`, 1.0 | unchanged |
| banner, symbol fingerprint, linkage stand-in, embedded source path | unchanged: `binary-analysis` | unchanged |
| package records, cargo-auditable, ELF package notes, Go BuildInfo | unchanged: `manifest-analysis` / `package-database`, 0.85 | unchanged |

Everything else in every document is unchanged, which the masked diff (`measurements/check_diff.py`) checks.
