//! Spec 2024: ci.yml's macOS test parts skip the waybill binary's unit tests,
//! whose build made the 7 GB runner swap, and no other lane does.
#![allow(clippy::unwrap_used)]

use crate::common;

#[test]
fn only_macos_skips_the_binarys_unit_tests() {
    let ci = std::fs::read_to_string(common::workspace_root().join(".github/workflows/ci.yml")).unwrap();
    let macos = "        run: cargo nextest run --workspace --lib --test '*' --no-fail-fast --color never --partition \"hash:${PART}/3\"\n";
    let linux = "        run: cargo nextest run --workspace --no-fail-fast --color never --partition \"hash:${PART}/3\"\n";
    let job = |name: &str| {
        let start = ci.find(&format!("\n  {name}:\n")).unwrap_or_else(|| panic!("no job {name}"));
        let rest = &ci[start + 1..];
        let end = rest[1..].find("\n  lint").map_or(rest.len(), |i| i + 1);
        rest[..end].to_string()
    };
    assert!(job("lint-and-test-macos").contains(macos), "macOS runs the libraries' unit tests and the integration tests");
    assert!(job("lint-and-test").contains(linux), "Linux runs every test, the binary's unit tests included");
    assert_eq!(ci.matches("--lib --test '*'").count(), 1, "no other lane skips them");
}
