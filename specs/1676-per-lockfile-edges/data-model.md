# Data model: lock scope

In-process only. Nothing persists beyond the emitted document.

## LockScope

`(ecosystem, lockfile)`. The ecosystem is the dependency-lookup ecosystem (`dep_lookup_ecosystem`). The lockfile is the entry's `source_path` as the reader wrote it.

- A **lock entry** has the lock scope of its `source_path`.
- A **main module** whose `source_path` is a directory has the lock scope of the single lockfile of its ecosystem whose entries came from that directory, or none (research R3).
- An entry whose `source_path` is neither a lockfile nor a directory with exactly one lockfile has **no** lock scope, and resolves as today.

## Indexes

Alongside the existing `name_to_purl` (flat) and `scoped_name_to_purl` (#910):

- `lock_scoped_name_to_purl: (ecosystem, lockfile, normalized name) → PURL`;
- `folded_lock_scoped_name_to_purl`: the spec 1669 lowercase twin, read only after an exact miss.

Built from `db_entries` before dedup, in the same loop and order as the others, with the same maven `groupId:artifactId` extra key.

## Lookup order (per dependency name)

1. exact PURL;
2. #910 resolve-scoped (exact, folded);
3. **lock-scoped (exact, folded)**;
4. flat (exact, folded);
5. m218 cross-ecosystem.

## Invariants

- A name the lock scope holds can resolve to that lockfile's entry only (FR-003).
- A name it does not hold resolves exactly as before (FR-003, FR-005).
- With one lockfile per ecosystem, the lock-scoped and flat indexes agree on every key, so the output is byte-identical (SC-003).
