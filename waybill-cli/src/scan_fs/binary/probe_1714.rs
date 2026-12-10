//! Spec 1714 (FR-015): what the binary reader finds in a list of files.
//!
//! A measurement aid, not a test of behaviour, so it is ignored by default:
//!
//! ```sh
//! S1714_FILES=<file of paths> S1714_SUBMODULES=<comma list> S1714_OUT=<out.tsv> \
//!   [S1714_NAMES=<comma list>] \
//!   cargo nextest run -p waybill --run-ignored only -E 'test(/s1714_probe/)'
//! ```
//!
//! It runs the reader's own `scan_binary` and `extract_with` on each file,
//! so its output is what a scan sees, with nothing re-implemented.

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;

    use super::super::embedded_paths::{extract_with, Lookup};
    use super::super::scan::scan_binary;

    fn list(var: &str) -> BTreeSet<String> {
        std::env::var(var)
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    #[ignore = "measurement aid: run with S1714_FILES, S1714_SUBMODULES and S1714_OUT"]
    fn s1714_probe() {
        let files = std::fs::read_to_string(std::env::var("S1714_FILES").unwrap()).unwrap();
        let submodules = list("S1714_SUBMODULES");
        let names = list("S1714_NAMES");
        let lookup = Lookup { names: &names, submodules: &submodules };
        let mut out =
            String::from("file\tscanned\thas_paths\ttoolchain_only\theader_only\tsubmodule\tpackages\tupper_cxx_paths\tsole_tree\tsysdeps_dir\n");
        for f in files.lines().filter(|l| !l.is_empty()) {
            let bytes = std::fs::read(f).unwrap();
            let Some(scan) = scan_binary(std::path::Path::new(f), &bytes) else {
                writeln!(out, "{f}\tno\t\t\t\t\t\t\t\t").unwrap();
                continue;
            };
            let found = extract_with(&scan.string_region, lookup);
            // Spec 1714 R11: absolute paths in the reader's region ending in a
            // C++ suffix the reader did not know (`.C`, `.cp`, `.CPP`).
            let upper_cxx = scan
                .string_region
                .split(|b| *b == 0)
                .filter_map(|s| std::str::from_utf8(s).ok())
                .filter(|s| s.starts_with('/'))
                .filter(|s| matches!(s.rsplit_once('.').map(|(_, e)| e), Some("C" | "cp" | "CPP")))
                .count();
            writeln!(
                out,
                "{f}\tyes\t{}\t{}\t{}\t{}\t{}\t{upper_cxx}\t{}\t{}",
                found.has_paths,
                found.toolchain_only,
                found.header_only,
                found.submodule.as_deref().unwrap_or(""),
                found.packages.iter().cloned().collect::<Vec<_>>().join(","),
                found.sole_tree.as_deref().map(|c| c.join(">")).unwrap_or_default(),
                found.sysdeps_dir.as_deref().unwrap_or(""),
            )
            .unwrap();
        }
        std::fs::write(std::env::var("S1714_OUT").unwrap(), out).unwrap();
    }
}
