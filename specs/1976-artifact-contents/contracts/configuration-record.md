# Contract: C338 `waybill:cargo-build-configurations`

**Scope:** document. Present only when at least one `--cargo-build-args` was given. CycloneDX writes it as a `metadata.properties` entry (compact JSON string); SPDX 2.3 and SPDX 3 write it as a document annotation. `SymmetricEqual`. It is a `DocumentFact` (spec 1722), `ParentOnly`: an archive member's scan runs no configuration.

```json
[
  {
    "args": "-p caliptra-rom --target riscv32imc-unknown-none-elf --no-default-features --features riscv,cfi",
    "package": "caliptra-rom",
    "target": "riscv32imc-unknown-none-elf",
    "features": ["cfi", "riscv"],
    "no-default-features": true,
    "all-features": false,
    "results": [
      {"crate": "pkg:cargo/caliptra-rom@0.1.0", "status": "applied", "runtime": 29, "build": 38, "development": 153, "unmatched": 0}
    ]
  },
  {
    "args": "-p waybill-fixture-missing",
    "package": "waybill-fixture-missing",
    "features": [],
    "no-default-features": false,
    "all-features": false,
    "results": [],
    "reason": "package-not-found"
  }
]
```

**Fields:**
- **Configurations** appear in command-line order, and features are sorted.
- **`target`** is absent when not given.
- **`results`:** one per crate of that name, sorted by package URL.
  - An applied result carries the counts of cargo's sets that matched components: `runtime`, `build` (proc-macro + build), `development`, and `unmatched` (cargo lines matching no component, R3).
  - A result that was not applied has `"status": "not-applied"` and `reason`, one of `cargo-not-found`, `toolchain-not-installed`, `cache-incomplete`, `timed-out`, `cargo-failed`.
- **Top-level `reason`** appears only when `results` is empty (`package-not-found`).

**Never written:** cargo's stderr, host paths, timings. Cargo's stderr is logged at WARN with the crate and reason.
