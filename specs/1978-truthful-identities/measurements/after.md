# After (branch, 2026-12-18)

Same trees (`fetch_trees.sh`) and the same scan as `before.md` (`real_trees.sh`: offline, empty `HOME`, `GOMODCACHE` and `GOPATH`), with the branch's debug binary.

## Defect counts (SC-001, SC-002): every one is 0

```
android-coroutines.cdx.json components=36 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
bitwarden.cdx.json components=344 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
bun-lock.cdx.json components=45 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
flutter-pokedex.cdx.json components=142 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
octoprint.cdx.json components=80 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
pnpm-vue-core.cdx.json components=658 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
solr.cdx.json components=1207 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
tauri.cdx.json components=2063 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
wasm-pack-template.cdx.json components=2 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
yarn-guac-visualizer.cdx.json components=901 pypi-unknown=0 pypi-direct-claims-pypi=0 version-variable=0 pub-sdk-mismatch=0 npm-specifier-version=0 placeholder-name=0
```

## What changed per tree, against `before.md`

| Tree | Removed | Added |
|---|---|---|
| OctoPrint | `pkg:pypi/unknown` | nothing: its bare `.` names its own project, so no component and no self-edge |
| Kotlin-Coroutines-and-Flow-UseCases-on-Android | the 13 `@$variable` versions | the same 13 at their literal versions: lifecycle 2.8.6 (4), room 2.8.4 (3), work 2.9.1 (2), coroutines 1.10.2 (3), kotlin-stdlib-jdk7 2.2.21 (`buildscript { ext }`) |
| flutter_pokedex | `pkg:pub/_macros@0.0.0` | `pkg:pub/_macros@0.3.3` |
| tauri | `pkg:cocoapods/{{app.name}}_iOS`, `pkg:cocoapods/{{this.name}}@unspecified`, `pkg:npm/tauri-plugin-{{ plugin_name }}-api@0.1.0` | nothing. C342 lists `crates/tauri-cli/templates/mobile/ios/Podfile` and `crates/tauri-cli/templates/plugin/package.json` |
| wasm-pack-template | the subject `pkg:cargo/{{project-name}}@0.1.0` | the subject `pkg:github/rustwasm/wasm-pack-template@a6a6658b…`. With the template set aside, the clean checkout is named by spec 1977's repository rule; C342 lists `Cargo.toml` |
| bitwarden, solr, vue-core, guac-visualizer, bun's root lockfile | nothing | nothing |

## JavaScript lockfiles written by the tools (`js_lockfiles_probe.sh`)

```
== npm
  pkg:npm/escape-string-regexp@5.0.0?vcs_url=git+ssh://github.com/sindresorhus/escape-string-regexp.git%40ba9a4473850cb367936417e97f1f2191b7cc67dd | v=5.0.0 | cpe=yes | sup= |  | source-type=git
  pkg:npm/is-number@7.0.0 | v=7.0.0 | cpe=yes | sup=npmjs.com | distribution=https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz… | 
  pkg:npm/waybill-fixture-local@0.3.0 | v=0.3.0 | cpe=yes | sup=npmjs.com |  | component-role=main-module
== yarn
  pkg:npm/escape-string-regexp@5.0.0?vcs_url=git+https://github.com/sindresorhus/escape-string-regexp.git%40ba9a4473850cb367936417e97f1f2191b7cc67dd | v=5.0.0 | cpe=yes | sup= |  | source-type=git
  pkg:npm/is-number@7.0.0 | v=7.0.0 | cpe=yes | sup=npmjs.com | distribution=https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz… | 
  pkg:npm/waybill-fixture-local@0.3.0 | v=0.3.0 | cpe=yes | sup=npmjs.com |  | component-role=main-module
== pnpm
  pkg:npm/escape-string-regexp@5.0.0?vcs_url=git+https://github.com/sindresorhus/escape-string-regexp.git%40ba9a4473850cb367936417e97f1f2191b7cc67dd | v=5.0.0 | cpe=yes | sup= |  | source-type=git
  pkg:npm/is-number@7.0.0 | v=7.0.0 | cpe=yes | sup=npmjs.com | distribution=https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz… | 
  pkg:npm/waybill-fixture-local@0.3.0 | v=0.3.0 | cpe=yes | sup=npmjs.com |  | component-role=main-module
== bun
  pkg:npm/escape-string-regexp?vcs_url=git+https://github.com/sindresorhus/escape-string-regexp.git%40ba9a447 | v=None | cpe=no | sup= |  | source-type=git
  pkg:npm/is-number@7.0.0 | v=7.0.0 | cpe=yes | sup=npmjs.com | distribution=https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz… | 
  pkg:npm/waybill-fixture-local@0.3.0 | v=0.3.0 | cpe=yes | sup=npmjs.com |  | component-role=main-module
```

- **Git dependency:** all four managers name it `vcs_url=git+<url>@<commit>`. Its version is the lock's (`5.0.0`), except for bun, which records none. No registry URL or supplier.
- **npm's `git+ssh` URL:** loses its bare `git@` user through spec 1640's credential stripping.
- **`file:` dependency:** one component per tool, the project itself; pnpm and bun listed it twice before.

## Nightly quality corpus on the branch (T041)

Run 50360770165 (`quality-corpus.yml`, branch `1978-truthful-identities`, scanned commit `04f4e96a9`, as the log's "scanned commit" line says): "No violations. Every measured value is inside its authored range", 18 of 18 targets, no band re-authored. The later commit `c734b55be` changes no behaviour: three clippy rewrites, plus tests and baselines.

```
target                         wall  sbomqs   pkgs  files  edges  depth  flat  waybill-says
gradle-apache-solr           1111ms    6.74   1127     79   1389      8    no  partial
gradle-bitwarden-android      656ms    6.61    339      6    151      6    no  partial
pnpm-vue-core                 170ms    7.31    637     20    940      8    no  partial
yarn-guac-visualizer          105ms    5.89    901      0   1926      9    no  partial
python-flask                   72ms    7.51    108      0    216      5    no  complete
```
(The five targets this spec's readers touch. The full table is in the run's log.)

**Rerun after the mutation follow-ups** (the Gradle order fix): run 50370612829, scanned commit `331497005`. Again "No violations", 18 of 18; the five targets above give the same pkgs, files, edges and depth.
