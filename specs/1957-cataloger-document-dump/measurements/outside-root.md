# Paths outside the scan root (T008a), measured with the dump

`sbom scan --offline --dump-catalogers` on three trees, at the US1 commit (`c1133275`):

| Tree | Documents | Entries | `outside-scan-root:` markers | Host paths (`$HOME`, `/Users/`, `/private/`) |
|---|---|---|---|---|
| the suite's mixed tree (cargo, pip, dpkg, an ELF library) | 45 | 5 | 0 | 0 |
| cached corpus tree `562b282d…/a655097f` | 45 | 8 | 0 | 0 |
| cached corpus tree `f1702466…/4dc0b9b9` | 45 | 100 | 0 | 0 |

**What this shows:** on these trees, every path a cataloger recorded is under the scan root, in either spelling, so `relative` never takes its outside-root branch. That branch is pinned by `document::tests::s1957_relative_paths`.

**Where it is expected to fire:** spec 1697 found a packaged Helm subchart's random temporary directory recorded by the Helm reader; such a path would now be written `outside-scan-root:<file name>` instead of leaking the host path. No tree above has one.
