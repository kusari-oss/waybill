# Contract: JavaScript dependencies not from the registry (#2037)

**Readers:** `package_lock.rs`, `yarn_lock.rs` (v1 and Berry), `pnpm_lock.rs`, `bun_lock.rs` classify each lock entry into `npm::source::Source` (classification table: research R6). `npm::source::name_entry` names it.

| Source | Identity | Registry facts |
|---|---|---|
| Registry | `pkg:npm/<name>@<version>` (unchanged) | yes |
| Git | `pkg:npm/<name>[@<lock version>]?vcs_url=git+<sanitised url>@<commit>`; `vcs` reference | no |
| Local, target under root with `package.json` | `pkg:npm/<target name>@<target version>`, the same identity as that project's main module, so one component | no |
| Local, otherwise | `pkg:npm/<lock name>`, versionless | no |
| Tarball | `pkg:npm/<name>@<lock version>?download_url=<sanitised url>` | no |
| Patched (`patch:`) | `pkg:npm/<base name>@<base version>` | yes (the base is a registry package) |

**Never a version:** a specifier (`file:…`, `github:…`, `link:…`, a URL), `0.0.0-use.local`, or a protocol inside the purl.

**Measured expectations,** the same `package.json` per tool (`measurements/js_lockfiles_probe.sh`):

| Manager | git dep before | git dep after |
|---|---|---|
| npm | `@5.0.0`, registry URL | `@5.0.0?vcs_url=git+…/escape-string-regexp.git@ba9a4473…`, no registry URL or supplier |
| yarn 1 | the same as npm | the same as npm after |
| pnpm | `@https://codeload…` | the same as npm after |
| bun | `@github:…#ba9a447` | `?vcs_url=git+https://github.com/sindresorhus/escape-string-regexp.git@ba9a447`, versionless |

`file:` dependency: one component per tool (pnpm and bun lose their `@file:local-thing` duplicate).

**The committed yarn Berry fixture** (`tests/fixtures/yarn_lock/dev_scope_protocols`):

| Entry | After |
|---|---|
| `filed` (`file:…tgz`) | `pkg:npm/waybill-fixture-filed@1.0.0`, no registry URL or supplier |
| `linked`, `portal` | versionless (targets outside the fixture), no registry facts |
| `sibling` | merged with its main module `@1.0.0` |
| `patched` | `pkg:npm/waybill-fixture-patched@1.0.0` |
| `runtime` | unchanged |
