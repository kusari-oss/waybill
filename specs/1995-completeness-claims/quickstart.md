# Quickstart: spec 1995

    specs/1995-completeness-claims/measurements/probe.sh target/debug/waybill "$(mktemp -d)"

Expected on the head: `gem-c115` and `cargo-scripts` read C104 `partial` with `declared-dependencies-unresolved: 2 gem` and `file-components-unattached: 2`; in `vcpkg-root` and `conan-root` the root depends on the native package; every other tree reads as in `measurements/specify-time.md`.
