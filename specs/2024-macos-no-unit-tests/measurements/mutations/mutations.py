# Spec 2024: the macOS lane's test command, against waybill-cli/tests/macos_lane.rs.
W = ".github/workflows/ci.yml"
T = ["-p", "waybill", "--test", "it", "-E", "test(=macos_lane::only_macos_skips_the_binarys_unit_tests)"]
M = [
    ("macos-all: macOS builds every test again", W, "run: cargo nextest run --workspace --lib --test '*' --no-fail-fast", "run: cargo nextest run --workspace --no-fail-fast", T),
    ("linux-skips: Linux skips the binary's unit tests too", W,
     'run: cargo nextest run --workspace --no-fail-fast --color never --partition "hash:${PART}/3"\n\n      - name: Doctests\n        if: matrix.part == 1\n        run: cargo test --workspace --doc\n\n  # #1952: clippy runs',
     'run: cargo nextest run --workspace --lib --test \'*\' --no-fail-fast --color never --partition "hash:${PART}/3"\n\n      - name: Doctests\n        if: matrix.part == 1\n        run: cargo test --workspace --doc\n\n  # #1952: clippy runs', T),
]
