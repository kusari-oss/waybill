# Probe output at specify time

Main `24eb73c` (waybill 0.22.1-dev, debug build), macOS arm64, 2026-12-23. `./probe.sh <waybill> <out>`: each tree is scanned `--offline --include-declared-deps --no-deep-hash` with a fresh `HOME`, in all three formats; the rows below are read from the CycloneDX document, and `LOG` lines from the scan's log. Two runs gave byte-identical output.

## Corpus reach

No committed corpus golden (28 targets, `waybill-cli/tests/fixtures/public_corpus/*/cdx.json`) holds any of these package URLs:
- a `__PLACEHOLDER_` component;
- a `pkg:helm/` component;
- a gem version with a platform suffix;
- a pypi `@unresolved` component;
- a pypi name with a dot;
- a numbered `pkg:generic/<n>@` module.

The same filter, run over this probe's documents, finds each of them (`gem-platform` 2, `pip-pyproject` 2 and 1, `pip-requirements` 1, `helm-placeholder` 2 and 1, `archive-gem-bare` 1), so the zero is not a broken filter.

## Output

```text
== archive-gem-bare
  C104=partial  reason=orphaned-components-detected: 2 component(s) not reachable from root; transitive-edges-unresolvable: generic; declarations-unread: 1 gem
  pkg:generic/2@0.0.0-unknown  tier=source  src=["pkg/waybill-fixture-app.gem!/data.tar.gz!"]
  pkg:generic/data.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["pkg/waybill-fixture-app.gem!/data.tar.gz"]
  Gemfile  tier=  src=["pkg/waybill-fixture-app.gem!/data.tar.gz!/Gemfile"]
  pkg:generic/waybill-fixture-app.gem?file-sha256=4a1f4f5dbf64fc981f75f75e7f4d0523d2d2d19843355876aa71ac1f1dea3e0d  tier=analyzed  orphan=unowned-archive  src=["pkg/waybill-fixture-app.gem"]
== archive-gem-meta
  C104=partial  reason=transitive-edges-unresolvable: gem
  pkg:generic/archive-gem-meta@0.0.0  tier=  src=
  pkg:gem/waybill-fixture-app@1.2.3  tier=analyzed  src=["pkg/waybill-fixture-app.gem"]
  edge archive-gem-meta@0.0.0 -> pkg:gem/waybill-fixture-app@1.2.3
== archive-npm-noname
  C104=partial  reason=transitive-edges-unresolvable: generic, npm
  pkg:generic/archive-npm-noname@0.0.0  tier=  src=
  pkg:generic/waybill-fixture-js-1.0.0.tar.gz?file-sha256=97a6767a2ddd6e54e847c7bbd1fbc8089aa7e90daee89e6f871542628bf7b5cb  tier=analyzed  src=["waybill-fixture-js-1.0.0.tar.gz"]
  pkg:npm/waybill-fixture-dep@1.0.0  tier=design  unresolved=workspace member; no lockfile-resolved version  src=["waybill-fixture-js-1.0.0.tar.gz!/package.json"]
  edge archive-npm-noname@0.0.0 -> pkg:generic/waybill-fixture-js-1.0.0.tar.gz?file-sha256=97a6767a2ddd6e54e847c7bbd1fbc8089aa7e90daee89e6f871542628bf7b5cb, pkg:npm/waybill-fixture-dep@1.0.0
== archive-requirements
  C104=partial  reason=transitive-edges-unresolvable: generic, pypi
  pkg:generic/archive-requirements@0.0.0  tier=  src=
  pkg:generic/waybill-fixture-py-1.0.0.tar.gz?file-sha256=6dc533ce35541aab75b5ba51f86ed20db6df5d643880d9d32a7802c1381fab08  tier=analyzed  src=["waybill-fixture-py-1.0.0.tar.gz"]
  pkg:pypi/waybill-fixture-dep@1.0.0  tier=source  src=["waybill-fixture-py-1.0.0.tar.gz!/requirements.txt"]
  edge archive-requirements@0.0.0 -> pkg:generic/waybill-fixture-py-1.0.0.tar.gz?file-sha256=6dc533ce35541aab75b5ba51f86ed20db6df5d643880d9d32a7802c1381fab08, pkg:pypi/waybill-fixture-dep@1.0.0
== archive-three
  C104=partial  reason=orphaned-components-detected: 3 component(s) not reachable from root; transitive-edges-unresolvable: generic; declarations-unread: 3 gem
  pkg:generic/1@0.0.0-unknown  tier=source  src=["waybill-fixture-0-0.1.0.tar.gz!"]
  pkg:generic/2@0.0.0-unknown  tier=source  src=["waybill-fixture-a-1.0.0.tar.gz!"]
  pkg:generic/3@0.0.0-unknown  tier=source  src=["waybill-fixture-b-2.0.0.tar.gz!"]
  Gemfile  tier=  src=["waybill-fixture-0-0.1.0.tar.gz!/Gemfile","waybill-fixture-a-1.0.0.tar.gz!/Gemfile","waybill-fixture-b-2.0.0.tar.gz!/Gemfile"]
  pkg:generic/waybill-fixture-0-0.1.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["waybill-fixture-0-0.1.0.tar.gz"]
  pkg:generic/waybill-fixture-a-1.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["waybill-fixture-a-1.0.0.tar.gz"]
  pkg:generic/waybill-fixture-b-2.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["waybill-fixture-b-2.0.0.tar.gz"]
  edge pkg:generic/1@0.0.0-unknown -> pkg:generic/2@0.0.0-unknown, pkg:generic/3@0.0.0-unknown
== archive-two
  C104=partial  reason=orphaned-components-detected: 2 component(s) not reachable from root; transitive-edges-unresolvable: generic; declarations-unread: 2 gem
  pkg:generic/1@0.0.0-unknown  tier=source  src=["waybill-fixture-a-1.0.0.tar.gz!"]
  pkg:generic/2@0.0.0-unknown  tier=source  src=["waybill-fixture-b-2.0.0.tar.gz!"]
  Gemfile  tier=  src=["waybill-fixture-a-1.0.0.tar.gz!/Gemfile","waybill-fixture-b-2.0.0.tar.gz!/Gemfile"]
  pkg:generic/waybill-fixture-a-1.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["waybill-fixture-a-1.0.0.tar.gz"]
  pkg:generic/waybill-fixture-b-2.0.0.tar.gz?file-sha256=1d9762076b74128a79f4d3c821fe4c6a5c80d39bfca1daaf941c35f49404c171  tier=analyzed  orphan=unowned-archive  src=["waybill-fixture-b-2.0.0.tar.gz"]
  edge pkg:generic/1@0.0.0-unknown -> pkg:generic/2@0.0.0-unknown
== gem-plain
  C104=complete  reason=-
  pkg:generic/gem-plain@0.0.0-unknown  tier=source  src=["."]
  pkg:gem/waybill-fixture-native@1.17.2  tier=source  src=["Gemfile.lock"]
  pkg:gem/waybill-fixture-user@1.0.0  tier=source  src=["Gemfile.lock"]
  edge pkg:gem/waybill-fixture-user@1.0.0 -> pkg:gem/waybill-fixture-native@1.17.2
  edge pkg:generic/gem-plain@0.0.0-unknown -> pkg:gem/waybill-fixture-user@1.0.0
== gem-platform
  C104=partial  reason=multi-ecosystem-partial-root: gem
  pkg:generic/gem-platform@0.0.0-unknown  tier=source  src=["."]
  pkg:gem/waybill-fixture-native@1.17.2  tier=source  orphan=dead-lockfile-entry  src=["Gemfile.lock"]
  pkg:gem/waybill-fixture-native@1.17.2-arm64-darwin  tier=source  orphan=dead-lockfile-entry  src=["Gemfile.lock"]
  pkg:gem/waybill-fixture-native@1.17.2-x86_64-linux  tier=source  src=["Gemfile.lock"]
  pkg:gem/waybill-fixture-user@1.0.0  tier=source  src=["Gemfile.lock"]
  edge pkg:gem/waybill-fixture-user@1.0.0 -> pkg:gem/waybill-fixture-native@1.17.2-x86_64-linux
  edge pkg:generic/gem-platform@0.0.0-unknown -> pkg:gem/waybill-fixture-user@1.0.0
== helm-literal
  C104=partial  reason=transitive-edges-unresolvable: docker, helm
  pkg:generic/helm-literal@0.0.0  tier=  src=
  pkg:docker/docker.io/waybill-fixture/literal@3.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["templates/deploy.yaml"]
  pkg:helm/local/waybill-fixture-chart@1.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["Chart.yaml"]
  edge helm-literal@0.0.0 -> pkg:docker/docker.io/waybill-fixture/literal@3.0.0, pkg:helm/local/waybill-fixture-chart@1.0.0
== helm-nover
  C104=unknown  reason=cataloger-failed: helm
  pkg:generic/helm-nover@0.0.0  tier=  src=
  LOG cataloger failed; its results are not in the document cataloger="helm" error=the Helm chart could not be read: failed to parse Chart.yaml at <trees>/helm-nover/Chart.yaml: dependencies[0]: missing field `version` at line 5 column 5
== helm-placeholder
  C104=partial  reason=transitive-edges-unresolvable: docker, generic, helm
  pkg:generic/helm-placeholder@0.0.0  tier=  src=
  pkg:docker/docker.io/waybill-fixture/literal@3.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["templates/deploy.yaml"]
  pkg:generic/__PLACEHOLDER_0__@sha256___PLACEHOLDER_1__  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["templates/deploy.yaml"]
  pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1_____PLACEHOLDER_2__  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["templates/deploy.yaml"]
  pkg:helm/local/waybill-fixture-chart@1.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["Chart.yaml"]
  edge helm-placeholder@0.0.0 -> pkg:docker/docker.io/waybill-fixture/literal@3.0.0, pkg:generic/__PLACEHOLDER_0__@sha256___PLACEHOLDER_1__, pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1_____PLACEHOLDER_2__, pkg:helm/local/waybill-fixture-chart@1.0.0
== helm-withver
  C104=partial  reason=transitive-edges-unresolvable: docker, helm
  pkg:generic/helm-withver@0.0.0  tier=  src=
  pkg:docker/docker.io/waybill-fixture/literal@3.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["templates/deploy.yaml"]
  pkg:helm/example.invalid/waybill-fixture-withver@2.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=[""]
  pkg:helm/local/waybill-fixture-chart@1.0.0  tier=design  unresolved=unrendered Chart.yaml dependency; --helm-render subprocess disabled or unavailable  src=["Chart.yaml"]
  edge helm-withver@0.0.0 -> pkg:docker/docker.io/waybill-fixture/literal@3.0.0, pkg:helm/example.invalid/waybill-fixture-withver@2.0.0, pkg:helm/local/waybill-fixture-chart@1.0.0
== pip-plain
  C104=complete  reason=-
  pkg:pypi/waybill-fixture-app@0.1.0  tier=source  src=[".","uv.lock"]
  pkg:pypi/waybill-fixture-dotted@5.0  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-mixed@2.1  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-plain@3.0  tier=source  src=["uv.lock"]
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-dotted@5.0, pkg:pypi/waybill-fixture-mixed@2.1, pkg:pypi/waybill-fixture-plain@3.0
== pip-pyproject
  C104=partial  reason=orphaned-components-detected: 2 component(s) not reachable from root; transitive-edges-unresolvable: pypi
  pkg:pypi/waybill-fixture-app@0.1.0  tier=source  src=[".","uv.lock"]
  pkg:pypi/waybill-fixture-dotted@5.0  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-mixed@2.1  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-mixed@unresolved  tier=design  unresolved=declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback  src=["."]
  pkg:pypi/waybill-fixture-plain@3.0  tier=source  src=["uv.lock"]
  pkg:pypi/waybill.fixture.dotted@unresolved  tier=design  unresolved=declared in pyproject.toml; no uv.lock / poetry.lock / Pipfile.lock fallback  src=["."]
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-dotted@5.0, pkg:pypi/waybill-fixture-mixed@2.1, pkg:pypi/waybill-fixture-plain@3.0
== pip-requirements
  C104=partial  reason=transitive-edges-unresolvable: pypi
  pkg:generic/pip-requirements@0.0.0  tier=  src=
  pkg:pypi/waybill-fixture-app@0.1.0  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-dotted@5.0  tier=source  src=["uv.lock"]
  pkg:pypi/waybill-fixture-mixed@2.1  tier=source  src=["requirements.txt","uv.lock"]
  pkg:pypi/waybill-fixture-plain@3.0  tier=source  src=["requirements.txt","uv.lock"]
  pkg:pypi/waybill.fixture.dotted@5.0  tier=source  src=["requirements.txt"]
  edge pip-requirements@0.0.0 -> pkg:pypi/waybill-fixture-app@0.1.0, pkg:pypi/waybill-fixture-mixed@2.1, pkg:pypi/waybill-fixture-plain@3.0, pkg:pypi/waybill.fixture.dotted@5.0
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-dotted@5.0, pkg:pypi/waybill-fixture-mixed@2.1, pkg:pypi/waybill-fixture-plain@3.0
```
