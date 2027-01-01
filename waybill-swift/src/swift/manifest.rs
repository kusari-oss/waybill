//! Swift Package Manager manifest detection.
//!
//! v0.1 detects `Package.swift` PRESENCE; the file is never parsed as
//! Swift, because `Package.swift` is executable Swift code, and a safe
//! parser requires either a Swift parser dependency (Constitution Principle
//! I violation) or shelling out to the host's `swift` toolchain (Strict
//! Boundary 3 + scan-time dependency violation). Per FR-002 + clarification
//! Q3, dependency discovery flows exclusively through the sibling
//! `Package.resolved` lockfile.
//!
//! Spec 1986 (US2): without a `Package.resolved`, a lexical scan names each
//! `.package(` call for C341 — its first string literal, as written. It
//! evaluates nothing and gives no component.

use std::path::Path;

/// Returns `true` iff a regular file exists at `path`. Used by the reader
/// to detect `Package.swift` so we can emit a `tracing::warn!` when the
/// manifest is present but its sibling `Package.resolved` is missing
/// (FR-002 fail-closed signal: "run `swift package resolve` first").
pub(super) fn detect(path: &Path) -> bool {
    path.is_file()
}

/// Spec 1986 (US2, research R5): each `.package(` call's URL, path or
/// registry id, the string literal after `url:`, `path:` or `id:`, or the
/// call's text when that argument is not a literal. Lexical only: comment lines are skipped, nothing is
/// evaluated.
pub(super) fn package_declarations(text: &str) -> Vec<String> {
    let code: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut out = Vec::new();
    let mut rest = code.as_str();
    while let Some(i) = rest.find(".package(") {
        let after = &rest[i + ".package(".len()..];
        let (mut depth, mut in_string, mut escaped, mut end) = (1usize, false, false, after.len());
        for (j, ch) in after.char_indices() {
            if in_string {
                match (escaped, ch) {
                    (true, _) => escaped = false,
                    (false, '\\') => escaped = true,
                    (false, '"') => in_string = false,
                    _ => {}
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = j;
                        break;
                    }
                }
                _ => {}
            }
        }
        let call = &after[..end];
        // The package's own argument: `url:`, `path:` or `id:`, when its
        // value is a string literal.
        let literal = ["url:", "path:", "id:"].iter().find_map(|label| {
            let value = call[call.find(label)? + label.len()..].trim_start().strip_prefix('"')?;
            Some(value[..value.find('"')?].to_string())
        });
        out.push(literal.unwrap_or_else(|| call.split_whitespace().collect::<Vec<_>>().join(" ")));
        rest = &after[end..];
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::tempdir;

    #[test]
    fn detects_present_package_swift() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("Package.swift");
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"// swift-tools-version:5.9\n").unwrap();
        assert!(detect(&path));
    }

    #[test]
    fn spec1986_package_declarations_name_each_package_argument() {
        let text = r#"// swift-tools-version:5.9
import PackageDescription
// .package(url: "https://example.invalid/commented.git", from: "1.0.0")
let package = Package(
    name: "App",
    dependencies: [
        .package(url: "https://github.com/waybill-fixture/a.git", exact: "1.0.0"),
        .package(path: "../local"),
        .package(id: "waybill.fixture-b", from: "2.0.0"),
        .package(url: someVariable, .upToNextMajor(from: "1.0.0")),
    ]
)"#;
        assert_eq!(
            package_declarations(text),
            vec![
                "https://github.com/waybill-fixture/a.git".to_string(),
                "../local".to_string(),
                "waybill.fixture-b".to_string(),
                "url: someVariable, .upToNextMajor(from: \"1.0.0\")".to_string(),
            ]
        );
    }

    #[test]
    fn returns_false_when_absent() {
        let dir = tempdir().unwrap();
        assert!(!detect(&dir.path().join("Package.swift")));
    }

    #[test]
    fn returns_false_when_path_is_directory() {
        let dir = tempdir().unwrap();
        let nested = dir.path().join("Package.swift");
        std::fs::create_dir_all(&nested).unwrap();
        // A directory named `Package.swift` (pathological case) is NOT a file.
        assert!(!detect(&nested));
    }
}
