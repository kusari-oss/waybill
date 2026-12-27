# Predictions: spec 2019

Written before the gate ran, from the code change.

- **Default output (no profile):** unchanged everywhere. `make verify-local`'s corpus diff, fixture diff and quality diff are all PASS, with nothing differing. The pass returns before doing anything without the profile.
- **The profile's committed baselines** (`bsi_sha512_deployable_hash`, `installed_tree_licences`' `doc_text.bsi`): unchanged. None of their trees has an OS package database, so none is an installed tree.
- **The suite:** one existing test changes, `command_passes::tests`' pass list and count (27 → 28). Nothing else.
- **The public corpus** scans without the profile: no golden changes.
