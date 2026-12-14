//! Spec 1958 (FR-018, SC-004): every doc that mentions
//! `--import-catalogers` carries the trust warning or links to it.
//!
//! The warning lives in `docs/reference/cataloger-documents.md#trust`:
//! the plugin system is not stabilized; a plugin is arbitrary code that ran
//! with its user's permissions; waybill accepts its document as written;
//! run only plugins you trust completely and have verified yourself.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

const OPTION: &str = "--import-catalogers";
const LINK: &str = "cataloger-documents.md#trust";

/// Whether a doc's text complies: it does not mention the option, or it
/// holds the warning section itself, or it links to it.
fn complies(text: &str) -> bool {
    !text.contains(OPTION) || text.contains("\n## Trust\n") || text.contains(LINK)
}

#[test]
fn s1958_us4_the_checker_tells_the_cases_apart() {
    assert!(complies("A page about something else.\n"));
    assert!(complies("Use `--import-catalogers`; read [Trust](../reference/cataloger-documents.md#trust) first.\n"));
    assert!(complies("# Page\n\nUse `--import-catalogers`.\n\n## Trust\n\n- A plugin is arbitrary code.\n"));
    // The control: a mention with neither the section nor the link.
    assert!(!complies("Use `--import-catalogers` to add a plugin's components.\n"));
    assert!(!complies("Use `--import-catalogers`; see [the docs](cataloger-documents.md).\n"));
}

fn markdown_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_under(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

#[test]
fn s1958_us4_every_doc_that_mentions_the_option_carries_the_warning() {
    let root = common::workspace_root();
    let mut files = vec![root.join("README.md"), root.join("CHANGELOG.md")];
    markdown_under(&root.join("docs"), &mut files);
    markdown_under(&root.join("examples"), &mut files);
    let mut mentioning = 0;
    let mut missing = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        if text.contains(OPTION) {
            mentioning += 1;
        }
        if !complies(&text) {
            missing.push(f.strip_prefix(&root).unwrap_or(f).display().to_string());
        }
    }
    // Control: the reference page, the CLI reference, the example's README
    // and the CHANGELOG all mention it, so the scan found real files.
    assert!(mentioning >= 4, "only {mentioning} files mention {OPTION}; the scan looked in the wrong place");
    assert!(missing.is_empty(), "these mention {OPTION} without the trust warning or a link to {LINK}:\n{}", missing.join("\n"));
}

#[test]
fn s1958_us4_the_help_points_at_the_warning() {
    let o = Command::new(common::bin()).args(["sbom", "scan", "--help"]).output().unwrap();
    let help = String::from_utf8_lossy(&o.stdout);
    let at = help.find(OPTION).unwrap_or_else(|| panic!("no {OPTION} in --help"));
    let paragraph: String = help[at..].lines().take_while(|l| !l.trim_start().starts_with("--") || l.contains(OPTION)).collect::<Vec<_>>().join(" ");
    assert!(paragraph.contains(LINK), "{paragraph}");
    assert!(paragraph.contains("[unstable]") && paragraph.contains("arbitrary code"), "{paragraph}");
}
