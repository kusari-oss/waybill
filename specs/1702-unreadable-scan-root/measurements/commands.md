# Commands that take a directory to read (FR-003)

Searched `waybill-cli/src/cli/` for options that take a directory to scan or read. Each was measured with the base release binary on a mode-000 directory, against a readable control.

| Command / option | Today | Verdict | Fix |
|---|---|---|---|
| `sbom scan --path` | `is_dir`; mode 000 → status 0, 0 components, `complete` (`modes.md`) | **gap** | refused after the existing check: "--path must be a readable directory: {path} ({reason})", status 1 |
| `repo report --path` | `canonicalize`; mode 000 → status 0, `files_walked: 0` | **gap** | refused before `canonicalize`, in its existing wording ("cannot read --path {path}: {reason}"), status 1 |
| `sbom scan --helm-chart <dir>` | exists and is a directory; a mode-000 chart gives status 0 and 0 components (a readable chart gives 1) | **gap** | refused in `resolve_helm_chart_input`: "--helm-chart path {path} is not readable ({reason})", status 1 |
| `sbom scan --cmake-build-tree <dir>` | clap `existing_dir`; a mode-000 build tree gives status 0 and the document, silently without the build tree | **gap** | refused in `existing_dir`. Spec 1653's contract makes its errors clap errors, so this one exits **2**, as that option's missing-directory error does |
| `sbom scan --image` | extracted into a directory the scan creates | no gap (read: created with default permissions by `tempfile`) | none |
| archive members | extracted into directories the scan creates (`archive::level`) | no gap (read: `create_dir` in the scratch directory) | none |

The wording differs between commands on purpose: each keeps its own existing message style (FR-004).
