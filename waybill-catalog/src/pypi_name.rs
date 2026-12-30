//! The PEP 503 form of a Python package name, which a `pkg:pypi` package
//! URL names it by. Shared by the pip, Pants and Nix readers.

/// Normalise a pypi package name into its PEP 503 form, which the
/// package-URL `pypi` type definition requires: lowercase, and each run of
/// `-`, `_` and `.` one `-` (`purl-spec` `types/pypi-definition.json`).
/// Spec 1993 (#1781) supersedes spec 002's SC-004 here: that followed the
/// reference implementation, which keeps dots (packageurl-python 0.17.6
/// measured, `specs/1993-component-names/research.md` R4), so a dotted
/// declaration and its lock entry were two package URLs.
///
/// `component.name` (what we store on `ResolvedComponent` for CycloneDX
/// display) keeps the declared form from the source (e.g. `Flask`,
/// `MarkupSafe`); only the PURL goes through this transform.
pub fn normalize_pypi_name_for_purl(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut in_separator_run = false;
    for c in name.chars() {
        if matches!(c, '-' | '_' | '.') {
            if !in_separator_run {
                out.push('-');
            }
            in_separator_run = true;
        } else {
            out.extend(c.to_lowercase());
            in_separator_run = false;
        }
    }
    out
}
