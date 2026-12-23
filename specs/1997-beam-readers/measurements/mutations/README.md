# Mutations (T017)

Spec 1996's runner, 9 decision points. `results.tsv` is the run in order. R2 (a profile dependency the lock already holds is emitted again) survived twice: the deduplicator merges the duplicate into the lock entry, so the component count, PURL, scope and tier are unchanged. A hand-applied R2 and a whole-document diff showed what does change: the merged entry gains `rebar.config` as a source and a requirement range. `s1997_us3_a_locked_profile_dependency_keeps_the_lock_entry` now asserts neither appears, and the rerun killed it. Final: 9 of 9 killed.
