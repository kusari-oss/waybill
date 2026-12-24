# Probe on the head

## Gate

With the SPDX 3 validator required (`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`, CONTRIBUTING.md; `spdx3-validate` 0.0.5 in `.venv/spdx3-validate`) on the tree committed as this spec's first commit: `GATE_RESULT=pass`, `>>> all pre-PR checks passed.`, `Summary [ 174.998s] 11682 tests run: 11682 passed, 63 skipped`.

## Probe

`measurements/probe.sh target/debug/waybill <work>` on the uncommitted head (WARN lines removed; each tree names its WARN once). Against `base.txt`:

- The skipped-directory trees name their files in C255 (`directory-skipped`) and are `unknown` (nothing else was read), not `complete`. The crate under `build/` is named too.
- The no-reader trees list their files in C348 and are `unknown`; the conda file beside a read `requirements.txt` gives `partial`, with `inputs-without-reader: python-conda` added to C105.
- `-e git+…` gives the same components as the line without `-e`.
- Controls unchanged: `ctl-tools-npm` `complete`, both Helm trees as on the base.

```
== skip-build-npm (exit 0)
  subject: pkg:generic/skip-build-npm@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-in-skipped-directories: npm
  cataloger-failures=[{"cataloger":"npm","file":"build/app/package-lock.json","reason":"directory-skipped"},{"cataloger":"npm","file":"build/app/package.json","reason":"directory-skipped"}]
  file-inventory-skipped-build-dirs=1
== skip-dist-pip (exit 0)
  subject: pkg:generic/skip-dist-pip@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-in-skipped-directories: pip
  cataloger-failures=[{"cataloger":"pip","file":"dist/app/requirements.txt","reason":"directory-skipped"}]
  file-inventory-skipped-build-dirs=1
== skip-target-pip (exit 0)
  subject: pkg:generic/skip-target-pip@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-in-skipped-directories: pip
  cataloger-failures=[{"cataloger":"pip","file":"target/app/requirements.txt","reason":"directory-skipped"}]
  file-inventory-skipped-build-dirs=1
== ctl-tools-npm (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/is-number@7.0.0']
  graph-completeness=complete
== ctl-build-cargo (exit 0)
  subject: pkg:generic/ctl-build-cargo@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-in-skipped-directories: cargo
  cataloger-failures=[{"cataloger":"cargo","file":"build/x/Cargo.toml","reason":"directory-skipped"}]
  file-inventory-skipped-build-dirs=1
== nr-deno (exit 0)
  subject: pkg:generic/nr-deno@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-without-reader: deno
  inputs-without-reader=[{"file":"deno.json","kind":"deno"},{"file":"deno.lock","kind":"deno"}]
== nr-conda (exit 0)
  subject: pkg:generic/nr-conda@0.0.0
  components: ['pkg:pypi/requests@2.32.3']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi; inputs-without-reader: python-conda
  inputs-without-reader=[{"file":"environment.yml","kind":"python-conda"}]
== nr-setuppy (exit 0)
  subject: pkg:generic/nr-setuppy@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-without-reader: python-setuptools
  inputs-without-reader=[{"file":"setup.py","kind":"python-setuptools"}]
== nr-pipfile (exit 0)
  subject: pkg:generic/nr-pipfile@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-without-reader: python-pipenv
  inputs-without-reader=[{"file":"Pipfile","kind":"python-pipenv"}]
== nr-autotools (exit 0)
  subject: pkg:generic/nr-autotools@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-without-reader: autotools
  inputs-without-reader=[{"file":"configure.ac","kind":"autotools"}]
== nr-compose (exit 0)
  subject: pkg:generic/nr-compose@0.0.0
  components: []
  graph-completeness=unknown
  graph-completeness-reason=inputs-without-reader: compose
  inputs-without-reader=[{"file":"docker-compose.yml","kind":"compose"}]
== pip-e-vcs (exit 0)
  subject: pkg:generic/pip-e-vcs@0.0.0
  components: ['pkg:pypi/requests@2.32.3', 'pkg:pypi/waybill-fixture-vcs?vcs_url=git+https://github.com/example/waybill-fixture-vcs.git']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi
== pip-plain-vcs (exit 0)
  subject: pkg:generic/pip-plain-vcs@0.0.0
  components: ['pkg:pypi/requests@2.32.3', 'pkg:pypi/waybill-fixture-vcs?vcs_url=git+https://github.com/example/waybill-fixture-vcs.git']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi
== helm-unreadable (exit 0)
  subject: pkg:generic/helm-unreadable@0.0.0
  components: ['pkg:helm/local/waybill-fixture-chart@0.1.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: helm; cataloger-input-partial: helm
  cataloger-failures=[{"cataloger":"helm","file":"templates/pod.yaml","reason":"unreadable-entry"}]
== helm-readable (exit 0)
  subject: pkg:generic/helm-readable@0.0.0
  components: ['pkg:docker/docker.io/library/busybox@1.36', 'pkg:helm/local/waybill-fixture-chart@0.1.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: docker, helm
```
