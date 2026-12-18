# Contract: pip requirement lines that are not registry requirements (#2049)

**Input:** one line of a requirements file (after `--hash` flags are split off), its file (root-relative) and the scan root.

| Line | Output |
|---|---|
| `./x`, `../x`, `/x`, `file:…`, `.` | Target directory resolved from the file's directory. Under the root with a `pyproject.toml`: entry named by `build_pip_main_module_entry`, which merges with that project's main module. The owner's own directory: nothing. Otherwise: C341 `path-not-a-project` or `path-outside-scan-root`. |
| `https://…/<wheel or sdist>` (no name) | `pkg:pypi/<filename name>@<filename version>?download_url=<sanitised URL>`; download location = URL |
| `https://…/<other>` (no name) | C341 `url-not-a-distribution` |
| `name @ https://…/<wheel or sdist>` | `pkg:pypi/<name>@<filename version>?download_url=…` |
| `name @ https://…/<other>` | `pkg:pypi/<name>?download_url=…`, versionless |
| `git+<url>[@ref]` (no `#egg=`) | repository identity (`git_submodule::identity`): `pkg:github/<o>/<r>@<ref>` or `pkg:generic/<r>?vcs_url=…`, versionless without a ref; C151 `distribution name not in the requirement` |
| `git+<url>[@ref]#egg=<name>`, `<name> @ git+<url>[@ref]` | `pkg:pypi/<name>?vcs_url=git+<sanitised url>[@ref]`, versionless |
| any registry requirement | unchanged |

**Invariants:**
- No entry is ever named `unknown`, or given any other fallback name.
- No entry from this table carries the `PyPI` supplier, a registry reference, or a deps.dev / ClearlyDefined lookup (the gate is false).
- `waybill:direct-url-source` (C154) and `waybill:requirement-ranges` keep their current content.
