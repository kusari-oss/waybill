# After: spec 2020, measured

## SC-001: the flattened images (`base-head.txt`)

- **`ruby:3.3-slim`:** main reports 714 host components (711 Go modules from host binaries, 3 npm packages from a host app); the head reports 0. Nothing else changed, and nothing was added.
- **`node:22-slim`:** main reports the same 711; the head reports 0.

## Tests

`tests/scan_root_containment.rs`, 5 tests:
- **Binary tier:** `safe_walk` yields no file link out of the root.
- **Go reader:** a real Go binary reached through `var/run -> <host>`, or through an absolute file link to a host file, gives no Go component. Its control: the same binary inside the root does.
- **Links inside the root:** a link that resolves inside the root keeps its location. A `.pc` in a pkgconfig directory, linking elsewhere in the root, is still read.
- **Updated:** `binary_symlink_identity::us1_links_out_of_the_root…` (FR-003 reversed); `installed_lib_us1::a_symlink_resolves_inside_the_root…` (the absolute link's target now sits in a pkgconfig directory under the root).

## Not predicted

- **Found by the dry-run review:** FR-003 said every skip is counted in the census. `safe_walk` has no census, so it only logs. FR-003 now says which walker does what.

- **Three of four mutations survived the first `make verify-local`** (W1, W2, W3). The first test file exercised only the binary tier's walk: its fake ELF host files are read by no shared-walker reader. The Go-binary tests and the location test kill all three.
- **The CHANGELOG** gained a second `### Fixed` heading under `[Unreleased]` (`release_gates::unreleased_has_each_heading_once`). The entry was moved under the existing heading.
