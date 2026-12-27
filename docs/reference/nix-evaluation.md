# Nix evaluation options (waybill sbom scan)

Milestone 1034 (issue #971) adds three flags to `waybill sbom scan` that
resolve a Nix-built project's package versions by evaluating Nix instead
of parsing nixpkgs files. All three are opt-in — the default behavior
(fetch and parse `hackage-packages.nix` at the pinned revision) is
unchanged, and with the flag absent no `nix` process is started at all.

| Flag | Purpose | Repeat? |
|---|---|---|
| `--nix-eval` | Resolve versions by evaluating nixpkgs at the revision `flake.lock` pins. **Executes code.** | no (boolean) |
| `--nix-eval-system <SYSTEM>` | Platform to evaluate for, e.g. `x86_64-linux`. Defaults to the host's. Requires `--nix-eval`. | no |
| `--nix-eval-timeout-secs <N>` | Wall-clock budget for evaluation. `0` is rejected. Requires `--nix-eval`. | no |
| `--nix-closure` | Read the **derivation closure** — everything Nix builds the project from, including the C toolchain and the patches applied to it. **Executes code.** | no (boolean) |
| `--nix-closure-attr <ATTR>` | Which flake attribute's closure to take. Defaults to `default`. Requires `--nix-closure`. | no |
| `--nix-closure-timeout-secs <N>` | Wall-clock budget for acquiring and querying the closure. Defaults to 300. `0` is rejected. Requires `--nix-closure`. | no |

> **`--nix-eval` executes code.** Every other `sbom scan` flag reads
> files. Run it inside a sandbox, or only against a flake you trust.

Complements — does not replace — the default nixpkgs resolution
controlled by `--no-nixpkgs-haskell` and `--no-nixpkgs-haskell-closure`.

## When to use it

| Situation | Flag |
|---|---|
| You need versions that match what Nix actually builds, and can run `nix` in a sandbox or trust the flake | `--nix-eval` |
| You are producing an SBOM for a platform other than the scan host | `--nix-eval-system <system>` |
| Evaluation is being killed by the default budget on a large flake | `--nix-eval-timeout-secs <n>` |
| You want the components and patches Nix actually builds with, not only the ones the language manifest declares | `--nix-closure` |
| The flake exposes several outputs and you want a specific one | `--nix-closure-attr <attr>` |
| `--nix-closure` degrades with `budget-exceeded` on a large closure, or on a first run with `--nix-allow-ifd` | `--nix-closure-timeout-secs <n>` |
| You cannot execute code from the scanned tree, or `nix` is unavailable | no flags — file parsing is the default |

`--nix-eval` and `--offline` are mutually exclusive in effect. Evaluation
resolves the pinned revision through `getFlake`, which fetches it when the
Nix store does not already hold it, so the tier cannot honour a promise of
no outbound network calls. `--offline` wins: the tier is skipped and
`waybill:nix-eval-degraded` records `offline-requested`.

Parsing nixpkgs files reconstructs what Nix *would* compute. Evaluating
asks Nix what it *does* compute. Issue #1033 shipped two wrong versions
because `configuration-common.nix` — a file that supersedes the
generated package set — was not being read. Evaluation does not have
that failure mode.

Four things only evaluation can establish:

| | Why file parsing cannot see it |
|---|---|
| Package-set overrides | Spread across files that override each other in evaluation order |
| The compiler a flake selects | Chosen by expressions, not declared |
| `meta.knownVulnerabilities` | An attribute on the derivation, absent from the version tables |
| The derivation closure | Does not exist until something is evaluated |

## Worked examples

### Resolve against the pinned revision

```sh
waybill sbom scan --path ./my-haskell-project --nix-eval \
  --format cyclonedx-json --output cyclonedx-json=out.cdx.json

jq '.metadata.properties[] | select(.name | startswith("waybill:nix-eval"))' out.cdx.json
# waybill:nix-eval-tier   = {"degraded-reason":null,"evaluated":21,"revision":"a799d3e3…","superseded":0,"system":"aarch64-darwin"}
# waybill:nix-eval-system = aarch64-darwin
```

### Produce an SBOM for a different platform

Results are platform-specific: `hinotify` is 0.4.2 on `x86_64-linux`
and 0.1.8 on `aarch64-darwin` at the same nixpkgs revision. The
document records which platform it describes.

```sh
waybill sbom scan --path ./my-haskell-project --nix-eval \
  --nix-eval-system x86_64-linux --output out.cdx.json
```

### Find which versions were checked against Nix

```sh
jq -r '.components[]
       | select(.purl | startswith("pkg:hackage/"))
       | [.name, (.properties[]? | select(.name=="waybill:nix-eval-origin") | .value)]
       | @tsv' out.cdx.json
# text        evaluated
# QuickCheck  file-parsed
```

## What runs

Three `nix` invocations per scan, and no others:

```sh
nix config show --option allow-import-from-derivation false   # verify the refusal
nix eval --impure --raw --expr builtins.currentSystem         # host platform
nix eval --json  --option allow-import-from-derivation false --expr '<versions>'
```

The expression evaluates
`(builtins.getFlake "github:NixOS/nixpkgs/<rev>").legacyPackages.<system>`.
The project's **own** flake is not evaluated, so expressions the scanned
repository authors do not run.

> **This is true of `--nix-eval` only.** `--nix-closure` (milestone 1035) takes
> a derivation closure, which cannot be obtained without instantiating the
> project's flake — so under that flag, repository-authored expressions *do*
> run. The defences below apply to both paths and become load-bearing rather
> than precautionary under `--nix-closure`. The code that does run is nixpkgs —
third-party, and not audited by waybill. The repository chooses which
revision of it; that revision must be a 40-character hex object id or
the tier declines to use it.

## Failure diagnostics

Every failure degrades to file parsing and the scan still succeeds. The
reason appears at document scope in `waybill:nix-eval-degraded`.

### Case 1 — `offline-requested`

`--offline` was set. The tier cannot guarantee it will not fetch the pinned
revision, so it does not run. Drop `--offline` if you want evaluation.

### Case 2 — `tool-absent`

No `nix` on `PATH`. Install Nix, or drop the flag.

### Case 3 — `tool-unusable`

`nix` is present but the daemon or store is not. Check the daemon.

### Case 4 — `ifd-refusal-unverified`

This `nix` will not honour `allow-import-from-derivation`. waybill
declines to evaluate rather than evaluate unprotected. Upgrade Nix.

### Case 4a — `ifd-allowance-unverified`

`--nix-allow-ifd` was passed and `nix config show` did not report
`allow-import-from-derivation = true`. waybill does not assume an opt-in
applied any more than it assumes a refusal did, so nothing was evaluated.
See [Import-from-derivation](#import-from-derivation---nix-allow-ifd).

### Case 4b — `import-from-derivation-build-failed`

`--nix-allow-ifd` allowed import-from-derivation and a derivation nix built
during evaluation failed. The `detail` names the derivation. Distinct from
`import-from-derivation-required`, where the policy refused: this flake's
generated expression did not build on this host.

### Case 5 — `revision-unfetchable`

The pinned revision could not be acquired, or `flake.lock` does not
pin a 40-character hex revision. Check network access and the lockfile.

### Case 6 — `no-evaluable-attribute`

The flake exposes nothing the tier can use. Expected for some flakes:
haskell-language-server exposes no `default` package, only `docs` and
devShells.

### Case 7 — `evaluation-failed`

`nix` exited non-zero. The scan log carries its stderr.

### Case 8 — `budget-exceeded`

Evaluation outlasted its budget. Raise `--nix-eval-timeout-secs`, or, for `--nix-closure`, `--nix-closure-timeout-secs`.

### Case 9 — `package-set-unavailable`

The nixpkgs Haskell package set for the pinned revision could not be
acquired, so the scan stopped before the evaluation tier was reached.
`waybill:nixpkgs-haskell-degraded` says why the set was unavailable.
Under `--offline` the same situation records `offline-requested`, the
refusal the tier records anyway (#1418).

`waybill:nix-eval-tier` records what the tier did whenever it ran,
degradation included — so "ran and got nothing" stays distinguishable
from "never ran".

## Coverage

The tier evaluates in two passes: declared dependencies first, so the
transitive walk starts from corrected data, then the packages that walk
reached. Measured coverage on two real Haskell libraries is 51 of 53 and
190 of 190 components.

What stays `file-parsed` is the scanned project itself. Asking nixpkgs
about it would be meaningless at best and wrong at worst — a project
shares its name with whatever nixpkgs publishes under that name, and
those are different artifacts. One measured case: the local source is
2.2.2.0 while nixpkgs carries 2.2.0.0 under the same name.

Every component carries `waybill:nix-eval-origin`, so which is which is
visible in the document rather than inferred.

On every project tested so far, file parsing and evaluation agreed on
every component. The tier has not yet corrected a version outside the
case that motivated it. It closes a gap in checking, and that value is
prospective.

## Cost

Measured on a warm Nix store:

| | |
|---|---|
| Evaluating 21 names | ~0.5s |
| Evaluating 423 names | ~0.5s |
| nixpkgs source in the store | 300–335 MB per revision |
| The file-parsing path, for comparison | 16 MB per revision |

The first scan on a machine that has never fetched the pinned revision
pays that 300 MB, and it is paid **inside** the evaluation budget: the
fetch happens within the `nix eval` call, so `--nix-eval-timeout-secs`
has to cover both. On a cold store the budget is therefore partly a
bandwidth allowance, which is why the default is generous. Raise it, or
warm the store first with `nix flake prefetch`, if a first scan degrades
with `budget-exceeded`.

## The derivation closure (`--nix-closure`)

`--nix-eval` corrects versions of packages the project's manifest already
declares. `--nix-closure` answers a different question: what does Nix
actually build this from? It runs `nix derivation show -r` on the selected
attribute and reads the result.

Measured on two Haskell projects, that is 1,275 and 1,535 derivations,
emitting 348 and 486 components after merging build variants. Almost none
of them appear in the cabal files. They are the C toolchain, the build
tooling, and the libraries those link against.

### What it adds

Closure components **supplement** the manifest-derived set; they never
replace it. The two answer different questions, and neither is a subset of
the other. A manifest covers every stanza the project declares, while a
closure covers only what the selected attribute builds — measured, one
project's executable-stanza dependencies and its entire GHC boot library
set are absent from its library's closure, so treating closure-absence as
evidence of spuriousness would discard the Haskell standard distribution.

Each component carries `waybill:closure-role`:

| Role | Meaning |
|---|---|
| `artifact-input` | Reached through `buildInputs` — goes into the artifact |
| `build-tooling` | Reached through `nativeBuildInputs` — builds it, is not part of it |
| `both` | Referenced both ways |

A closure member that the manifest readers already found contributes its
role and patches to that component rather than becoming a second entry —
the closure identifies members as `pkg:generic/<name>@<version>`, since
`pkg:nix` is not a purl-spec type, and a generic twin beside an existing
`pkg:hackage/…` would leave the document asserting two identities for one
package. Measured on one project: 32 members merged that way and 316 were
genuinely new.

One residue is left deliberately. Matching is on name *and* version, so a
component whose version never resolved does not absorb a closure member of
the same name — measured, one of 370 components appears as both
`pkg:hackage/os-string` (design tier, no version) and
`pkg:generic/os-string@2.0.10` (build tier). Those are two different
observations, what the manifest declares and what the build used, and
collapsing them would assert the manifest resolved something it did not.

Members referenced by neither are not emitted, with one exception: those
that apply a patch are. Measured, `jq` and `lua` are unreferenced in one
project's closure and carry 6 of its 18 CVEs, so dropping them would leave
those patches with no component to attach to.

### What ships, and a runtime-only document (milestone 1423)

Members outside the runtime closure of the outputs the evaluated attribute
installs (its selected output, else `meta.outputsToInstall`, else its
default output; C216 `outputs` says which) carry the not-in-artifact mark: CycloneDX `scope: excluded`, SPDX 2.3 `BUILD_TOOL_OF`,
SPDX 3 `usesTool` with `scope: build`. The document-scope
`waybill:closure-scope-method` (C216) says whether the marks came from the
runtime closure (`nix path-info -r`, exact for what the output references) or
from an approximation. Vulnerability scanners ignore the mark, so to scan only
what ships, drop the marked members first with
`waybill sbom edit closure.cdx.json --drop 'scope=excluded' -o runtime.cdx.json`.
See [Runtime-only view of a Nix closure](../user-guide/sbom-edit.md#runtime-only-view-of-a-nix-closure).

A statically linked Haskell library is kept as runtime even though no output
references its path. The walk starts at the root's declared Haskell
dependencies; a declared target binds to the Haskell build of that name, so
Haskell `zlib` is never confused with C `zlib`. Below the root, each
library's `propagatedBuildInputs` is followed too. Those carry no test
dependencies, and they hold the platform-conditional ones (`hfsevents` on
darwin) that the Linux-resolved package-set relations lack (#1459).

A declared target never binds to a closure member that declares no `pname`
(C206), whatever that member is called. A live-bootstrap fragment named
`time` is not the boot library `time`: a boot library the closure holds no
Haskell component for binds to its compiler-supplied `pkg:hackage/<name>`
component, and any other such target gets no edge. Those members are also
never merged into another reader's component of the same name (#1466).

### GHC boot-library versions (milestone 966)

GHC ships `base`, `process`, `bytestring`, `Cabal` and about 40 more
libraries inside the compiler. nixpkgs binds them to `null`, so the package
set has no version for them. Without a closure they stay versionless and
`compiler-supplied` (C170). Their versions change between patch releases:
`base` and `process` differ in every GHC series with more than one release.
So the version can only be known from the exact compiler.

The closure names that compiler. Each Haskell member's `nativeBuildInputs`
holds a `ghc-X.Y.Z` (or bootstrap `ghc-binary-X.Y.Z`) store path. waybill
looks the release up in a committed, dated table
(`haskell_packages/ghc_boot_libraries.tsv`, produced by
`scripts/ghc-boot-libraries.py`):

- **Primary source:** GHC's release notes ("Included libraries").
- **Gap filler:** Stack's `global-hints.yaml`, for the libraries the notes
  omit.
- **Disagreements:** settled from GHC's own release tag.

A test checks the table against every GHC package database it can find, and
CI requires it on Linux.

- **Declared by the project:** the version shipped by the compiler that
  built the evaluated output. The tier stays `design`.
- **Declared by a closure member:** the version shipped by the compiler that
  built that member. A member built once by the bootstrap GHC and once by
  the project's GHC depends on both versions. Where the two compilers ship
  different versions, the document holds one component per version.
- **Provenance:** C218 `waybill:boot-library-compiler` on each such
  component names the compiler. Document row C219
  `waybill:ghc-boot-libraries` lists every compiler found, whether the table
  had it, the system, and the table's date.
- **Compiler not in the table:** a release newer than the table leaves
  today's `compiler-supplied` behaviour, and C219 records it as
  `absent-from-table`.
- **Windows-only libraries:** `Win32` is never versioned on a non-Windows
  system.

```sh
jq -r '.metadata.properties[] | select(.name=="waybill:ghc-boot-libraries") | .value' app.cdx.json
# {"compilers":{"ghc-9.10.3":"in-table","ghc-binary-9.8.4":"in-table"},"project":"ghc-9.10.3",
#  "schema":1,"system":"x86_64-linux","table":"2026-11-12"}
```

### Boot-library dependency edges (spec 1653)

Under `--nix-closure`, a boot library depends on the boot libraries its
compiler release records: `base` of GHC 9.10.3 on `ghc-internal` and
`ghc-prim`, `base` of 9.6.6 on `ghc-bignum`, `ghc-prim` and `rts`. Before
spec 1653 every boot library was a leaf.

- **Source:** a second committed table, `ghc_boot_dependencies.tsv`, built by
  `scripts/ghc-boot-dependencies.py` from each release's own x86_64 Linux
  bindist (`depends:` in `package.conf.d`, or `_DEP_NAMES` in the make-built
  9.0 and 9.2). It covers the same 36 releases as the version table, and a
  test fails if the two differ in releases, libraries or versions. No scan
  reads a package database, from the network or the store, so the same
  closure gets the same edges on any machine.
- **Checked:** the bindists' dependencies equal nixpkgs' installed package
  databases in 5 of 5 releases checked, including every compiler output the
  closure corpus has present in CI.
- **Edges:** to the component holding the version the depending library's
  release ships, whatever its C218 label (one version is one component).
  Since spec 1655 (#1696) every boot library a present one reaches is added,
  at the version milestone 966's table gives its release.
- **Provenance:** C247 `waybill:boot-library-dependencies` on each boot
  library names the table and its date, and lists any dependency the version
  table lacks, so it could not be added. No Linux closure measured has one.
- **Verdict:** a boot library with absent dependencies, or one the table does
  not cover, is counted by the completeness reason
  `boot-library-edges-incomplete`. Since spec 1655 no closure on the corpus
  carries it.

```sh
jq -r '.components[] | select(.name=="ghc-prim") | .properties[] | select(.name=="waybill:boot-library-dependencies") | .value' app.cdx.json
# {"source":"ghc-boot-dependencies/2026-11-24"}
```

This is what lets a vulnerability scanner see them. On the five Haskell
closure corpus targets, osv-scanner 2.7.0 newly reports HSEC-2023-0007 on
`base` and HSEC-2026-0006 on the `Cabal` GHC ships, and loses no finding.
On openai it also reports HSEC-2024-0003, which affects `process` on
Windows only. That match is correct for the version; whether it applies is
a VEX question.

### Overlays: one component, and a Hackage identity (#1046)

When an overlay pins a Haskell package at a version the pinned nixpkgs set
does not carry, the manifest's dependency and the closure's build used to be
two components:

- a versionless design-tier `pkg:hackage/<name>`, because the set's version
  violates the declared range;
- the build-tier closure member, often `pkg:generic`.

Now they are one.

**The merge.** The build-tier member survives, keeping its PURL, version,
tier and scope, and gains the declared ranges (`waybill:requirement-ranges`)
and source-file evidence. Edges that named the design-tier component name it
instead.
- **Only Haskell packages merge.** A build-tier member merges only if it is a
  Haskell package: `pkg:hackage` already, or built by a GHC. A same-named C
  library never merges.
- **Build variants.** With several build variants, the one the ranges admit
  merges, if exactly one does.
- **Relaxed bounds.** nixpkgs routinely builds outside a package's declared
  bounds. When every declared range rejects the built version, the merged
  component records `waybill:requirement-unsatisfied` (C221).

**The Hackage check.** A GHC-built member whose name the pinned set carries,
at a version it does not, is checked against Hackage with one request:
`GET /package/<name>-<version>/<name>.cabal`.
- **Published (200):** the member becomes `pkg:hackage/<name>@<version>`, so a
  Haskell advisory can match it. When its `src` is a git checkout, a
  `vcs_url` qualifier names the repository and revision
  (`pkg:hackage/<name>@<v>?vcs_url=git+https://…%40<rev>`). The qualifier
  changes no OSV answer
  (`specs/1046-haskell-overlay-identity/measurements/qualifier-match-probe-2026-11-13.txt`).
- **Not published (404):** it stays `pkg:generic`, as for a fork's own version
  number.
- **Not checked or no answer:** it stays `pkg:generic`.

`waybill:closure-identity` (C201) says which of these applied.
- **Only public names are sent.** A name the pinned set does not carry may be
  a private package, so it is never sent.
- **`--no-hackage-lookup`** disables the check alone.
- **Under `--offline`** the closure tier does not run at all.

**The source.** A git-fetched source member carries a `vcs` external reference
(`git+<url>@<rev>`), and so does the package whose `src` it is. Where it
lands: CycloneDX `externalReferences`, SPDX 2.3 `externalRefs` `OTHER`/`vcs`,
SPDX 3 `software_sourceInfo`. nixpkgs' `fetchgit` records its URL and revision
under structured attributes, which the closure reader now reads.

### The document's subject (milestone 1377)

When the closure resolves, the derivation the evaluated attribute built is
the document's subject: CycloneDX `metadata.component`, SPDX 2.3
`documentDescribes` and SPDX 3 `rootElement`. That derivation is the
closure's root, the one no other member consumes. Measured on six wrapper
flakes, the subject is `openssh 10.3p1`, `curl 8.20.0`, `httpie 3.2.4`,
`gh 2.93.0`, `ripgrep 15.1.0` and `moat 0.1`. Before this, each was
`filesystem-scan 0.0.0` with a `waybill`-vendor placeholder CPE.

- **The heuristic.** It is recorded as `nix-evaluated-package` (confidence
  0.99) in `waybill:root-selection-heuristic` when it outranked a manifest
  main-module. A main-module it outranked stays in the document as an
  ordinary component.
- **An override wins.** `--root-name` / `--root-purl` still decide the
  subject, as they do for every scan.
- **No subject is guessed.** If the closure degrades, or has more than one
  unconsumed derivation (it then does not say which one was evaluated), the
  subject is chosen exactly as without `--nix-closure`.
- **Identity, and no placeholder.** When the evaluated package is also the
  project's manifest main-module (moat's cabal package), it is one
  component with the manifest reader's identity, `pkg:hackage/moat@0.1`.
  A subject with no CPE carries none: its PURL is the identifier, which
  meets CISA's and ENISA's "at least one" (`specs/1377-nix-subject-identity/measurements/identifier-requirements.md`).

### CPEs nixpkgs declares (milestone 1377)

nixpkgs records a CPE in `meta.identifiers.cpe` for packages whose vendor
its maintainers know. The closure tier reads it from the same pure
evaluation that supplies licenses, so it adds no evaluation and no network
access. Each closure member is joined to that metadata in two steps:

1. **by `.drv` store path**, the same evidence the licenses use;
2. otherwise **by `pname` and version**. A CPE names a product and a
   version, not a build, so stdenv's `bash 5.3p9` takes the CPE nixpkgs
   declares for `pkgs.bash 5.3p9`, though the two are different
   derivations.

Rows that disagree give no declared CPE, and the disagreement is counted.
A declared value that is not a valid CPE 2.3 name is not emitted.

**Precedence.** A declared CPE becomes the component's only CPE. waybill's
curated table applies where nixpkgs declares none. The two disagree on
bash: the curated table writes `gnu:bash:5.3p9`, nixpkgs writes
`gnu:bash:5.3:9` (update `9`). The NVD dictionary keeps a bash patch level
in the update field, and grype matches the curated form to nothing
(`specs/1377-nix-subject-identity/measurements/bash-cpe-encoding/`).
nixpkgs gives no vendor for some packages (python3, httpie, gh), and
nothing is synthesised from the parts it does give.

**When a closure member merges into another reader's component**, its
declared CPE replaces that component's CPE only if the component had none,
or exactly the curated value. A CPE the operator supplied with
`--supplement-cdx`, or one another reader found in the artifact, is kept,
and gets no nixpkgs provenance.

**Where each CPE came from** is recorded natively in each format:

| format | carrier | declared | curated |
| --- | --- | --- | --- |
| CycloneDX | `evidence.identity[]`, `field: "cpe"` | technique `manifest-analysis`, value `nixpkgs meta.identifiers.cpe`, confidence 0.9 | technique `other`, value `waybill curated CPE table`, confidence 0.7 |
| SPDX 2.3 | CPE `externalRefs[].comment` | `CPE declared by nixpkgs meta.identifiers.cpe` | `CPE from waybill's curated CPE table` |
| SPDX 3 | `cpe23` `ExternalIdentifier.comment` | the same | the same |

For a declared CPE, `waybill:cpe-provenance` (C212) adds what no format has
a field for: the join basis, and the curated CPE it overrode.

```sh
jq -c '.components[]|select(.name=="bash")
       |{cpe, p: [.properties[]|select(.name=="waybill:cpe-provenance").value]}' sbom.json
# {"cpe":"cpe:2.3:a:gnu:bash:5.3:9:*:*:*:*:*:*",
#  "p":["{\"basis\":\"name-version\",\"overrode\":\"cpe:2.3:a:gnu:bash:5.3p9:*:*:*:*:*:*:*\"}"]}
```

**Coverage.** The evaluation reaches members by attribute name, and not
all of them. The `waybill:nix-closure` record counts how far it got:

```sh
jq -c '.metadata.properties[]|select(.name=="waybill:nix-closure").value|fromjson|.identifiers' sbom.json
# {"by-drv":80,"by-name-version":109,"declared":39,"received":189,"rejected":0,"wanted":670}
```

That is openssh's buildtime closure. 481 of 670 members were not reached,
so a missing nixpkgs CPE on one of them is a coverage gap, not evidence
that nixpkgs declares none. `wanted` is the same population as
`licenses.wanted`, and includes the subject.

Measured with grype 0.120.0 on the openssh wrapper flake: 28 findings on
`openssh 10.3p1`, the same 28 sbomnix's document yields. Before, there
were none.

### Members that declare no `pname` (milestone 1282)

The rule above held for every member until milestone 1282, and it hid most of
the closure. Measured on the pinned target: **1,145 of 1,749 derivations
declare no `pname`**, all of them `unreferenced`, none applying a patch — so
65% of the closure was emitted as nothing at all.

**It was never a `pname` test that hid them.** `RawDerivation::pname()` falls
back to the derivation's own `name`, so it returns a value for all 1,145; the
gate was the C182 role filter above. The evidence is in the golden: 1,315
`unreferenced` derivations yielded **11** components. Anyone "fixing" the
`pname` test will change nothing and the build will stay green.

These members now become components, each carrying
`waybill:closure-member-role` — a **second, independent vocabulary**. Counts
are components on the regenerated moat golden (C184 `member-roles`,
2026-11-14, after spec 1503):

| Role | Count | What it is |
|---|---|---|
| `source` | 511 | a fixed-output fetch (a tarball or patch the build consumed), a source tree, or a patch another derivation lists in `patches` |
| `package` | 38 | a built member that is none of the others: a version-bearing bootstrap package (`mes-libc-mini-0.27.1`), a setup-hook package, a program (`nuke-refs`), data (`mirrors-list`) or a stdenv stage |
| `check` | 46 | a version check or test program (`bash-get-version-5.3`), since spec 1380 |
| `scaffolding` | 277 | a build script: `writeText` output (`itoa-builder`) or a hook or helper script (`setup-hook.sh`, `utils.bash`) |
| `fragment` | 215 | built by live-bootstrap's `kaem`: C functions (`strncpy`, `memcpy`), libraries (`libc.a`) and tools (`mes`) |

**Do not confuse this with `waybill:closure-role`.** The two have been
confused once already, and it falsified a clarification before measurement
caught it. The distinction:

| | `waybill:closure-role` (C182) | `waybill:closure-member-role` (C206) |
|---|---|---|
| classifies | **derivations** | the things that become **components** |
| covers | all 1,749, including every member below | only members declaring no `pname` |
| answers | how nix *referenced* this | what this *is* |
| census totals | 1,749 derivations | the components added |

A component can carry both; neither is derived from the other, and summing
one against the other reconciles nothing.

Classification reads the closure alone — no network, no second evaluation, no
maintained name list — in a **fixed evidence order**: a content hash makes it
`source`, else a listing in another closure derivation's `patches` makes it
`source` (spec 1492), else `env.text` makes it `scaffolding`, else a
version-shaped name makes it `package`, else a `kaem` builder makes it
`fragment`, else a `makeSetupHook` output is `package`, else a `.sh`, `.bash`
or `.pl` name makes it `scaffolding`, else `package` (spec 1503). The order is
load-bearing; swapping the middle two describes a different classifier
producing different counts.

**Spec 1380 (#1374) splits the version-name rung.** It is the only rung that
read nothing but a name, and on the moat golden 50 of its 73 members were not
packages: version checks, test programs and source trees. Within that rung:

- **By evidence:** a member whose `phases` are nixpkgs `srcOnly`'s
  (`unpackPhase patchPhase installPhase`) is `source`.
- **By name**, for the groups nothing in a derivation records: a name ending
  `-source`, `-src-<v>` or `-vendor` is `source`, and a `-get-version-<v>`
  or `-simple-program-<v>` is `check`.
- **Everything else** stays `package`, including environments (`-env`).

The measurements are in `specs/1380-closure-package-role/`.

**Spec 1492 (#1502) lifts the `patches` evidence out of that rung**, ahead of
`env.text`. A patch built locally carries no version token: it is a
`replaceVars` output with `dontUnpack` and a local `.patch` as `src`. So it fell
through to `fragment` and the graph walked through it. It is `source` now,
whatever its name, and so is a generated patch that carries `env.text`.

**Unlike spec 1380, this moves edges.** The patch is an edge target of the
package it patches, and its own inputs are its edges. Measured on the moat
closure:
- **Roles:** 5 members moved.
- **Edges:** 6,875 → 6,891. All 16 new edges involve one of the 5, and none
  was removed.

The other closure goldens moved 5 or 6 members each. On openai and slack-web
each patch gained about 38 edges, because there `stdenv-linux` was itself
walked through to its toolchain. See
`specs/1492-patch-member-source/measurements/`.

**Spec 1503 (#1511) gives `fragment` evidence.** The last rung used to be
"else `fragment`", so `fragment` took every member no earlier rung claimed:
- on moat, 25 of the 240 were stdenv-built setup hooks and utilities;
- on openai and slack-web, which pin a bootstrap with no live-bootstrap stage,
  all of them were, `stdenv-linux` included.

A member is now `fragment` only if its builder is live-bootstrap's shell
`kaem`. Otherwise:
- **a `makeSetupHook` output**, whose `buildCommand` installs
  `nix-support/setup-hook`, is `package` whatever its name. The same hooks
  declare a `pname` on moat, where they are package components;
- **a single-file script** named `.sh`, `.bash` or `.pl` is `scaffolding`;
- **anything else is `package`**, the conservative default, because the walk
  stops there.

**This moves edges in both directions.** Measured on the captured closures of
all five closure goldens:
- every changed member left `fragment`, and nothing else moved;
- on moat, shellcheck and slacklinker, shipped edges rose (moat 6,891 →
  7,489), because consumers now reach `nuke-refs`, `mirrors-list` and the
  other new endpoints directly;
- on openai and slack-web they fell, from 48,336 to 9,478 and from 44,426 to
  8,956, because the walk now stops at `stdenv-linux` instead of fanning each
  consumer out to the toolchain.

See `specs/1503-fragment-positive-evidence/measurements/`.

A fetched patch is untouched by this rung. It is a fixed-output derivation,
which records no output path for a `patches` listing to match, and its
content hash makes it `source` first. The
content hash is read from **both** `outputs[<name>].hash` and the older
`env.outputHash`, because the second alone carries 139 of the 549 and reading
only it undercounts the population fourfold.

Identity is the content hash where one exists — which correctly merges 549
members into 502 components, the same content fetched twice being one
artifact — and the derivation's own store-path hash otherwise. It lives in the
PURL's **name segment**, not a qualifier: some tooling compares PURLs without
qualifiers, and under such a comparison the 56 distinct artifacts named
`source` would collapse into one. The component's `name` field keeps the
derivation's own name unmodified, so no reader has to read a digest to learn
what something is.

Only `source`, `package` and `check` members are dependency-edge endpoints.
`check` is split out of `package`, so the endpoint set is the one it was. The
projection walks *through* scaffolding and fragments, so an edge names the
source a package was built from rather than the build script between them.
**This reshapes the graph rather than growing it** — stopping earlier replaces
wide transitive fan-outs with direct edges — and leaves 492 components on the
moat golden (2026-11-14, after spec 1503) as orphans by construction, each carrying
`waybill:orphan-reason = closure-member-not-an-edge-endpoint`. An orphan
*without* a reason is the defect; this population is not one.

### Backported patches

This is the part no other tier can reach. nixpkgs backports security fixes
without moving a version string. `unzip` is 6.0 in both measured closures —
unchanged since 2009 — and carries 11 CVEs across its patch set. A
version-keyed SBOM cannot say "this build is patched", and cannot say "this
version was considered vulnerable" either.

CycloneDX has a native carrier and gets one:

```json
"pedigree": { "patches": [
  { "type": "backport",
    "resolves": [ { "type": "security", "id": "CVE-2019-13232" } ] }
] }
```

Neither SPDX version has an equivalent, so both carry the same array in a
`waybill:closure-patches` annotation. That is the one place the three
formats differ in capability rather than in spelling.

A backport also produces **one** VEX statement per CVE it resolves: status
`fixed`, whose product is the patched component's own PURL with a
build-identity qualifier (milestone 1436, #1436).

### The `nix_drv` qualifier

A component whose patches resolve a CVE carries
`?nix_drv=<hash>[,<hash>…]` on its PURL:

```
pkg:generic/unzip@6.0?nix_drv=l3jnrx992av3mhj5fna6064jfhncas5k,pfs456lvwjqfb35s5ypvnbkrdy01v3i6
```

- **What it identifies.** The value is the store hash of every derivation
  (`.drv`) merged into the component that applies patches, sorted and
  comma-joined. nixpkgs often builds one `(name, version)` more than once —
  `unzip 6.0` is two derivations in a real closure — and waybill emits them
  as one component, so the identity names each build it stands for. The
  same derivations always give the same value. It is the derivation's hash,
  not a checksum of an artifact, which is why the key is not PURL's
  `checksum`.
- **Why it exists.** Scanners apply a VEX statement only when its product is
  the scanned package's own PURL; grype never reads a subcomponent or the
  document's subject. A claim on plain `pkg:generic/unzip@6.0` would cover
  every unzip 6.0 anywhere, patched or not. The qualifier scopes the claim
  to these builds. Measured with grype 0.120.0: it suppresses every patched
  finding, and none on an unqualified unzip 6.0.
- **It does not change matching.** grype and osv-scanner ignore qualifiers
  when matching advisories, so a qualified document reports the same
  findings as an unqualified one when no VEX is supplied (measured: grype
  0.120.0, osv-scanner 2.7.0). Every other advisory still matches.
- **Only where a claim needs it.** A component with no CVE-resolving patch —
  including one whose patches name no CVE — keeps its PURL byte-identical.
  The qualified PURL is the same string in CycloneDX `purl` and `bom-ref`,
  SPDX 2.3 `externalRefs`, SPDX 3 `software_packageUrl` and the OpenVEX
  product.

A CVE is claimed only when **every** patching build of the component
resolves it, because a claim true of one build is false of the component.
One that only some builds resolve gets no statement, stays in
`pedigree.patches[].resolves`, and is counted at document scope in
`waybill:vex-claims-unscoped` (emitted only when greater than zero).

The version-level claim — "this version as published is affected" — is not
a VEX statement. It is what `pedigree.patches[].resolves` already says.
Milestone 1035 emitted it as an `affected` beside a build-scoped
`not_affected` that named the build as product and the component as a
subcomponent. That pair suppressed nothing in grype, which never reads a
subcomponent; and an `affected` and a `not_affected` that both match one
PURL are honoured by at most one of grype and Trivy, which break the tie in
opposite directions. So the pair was replaced.

### Where the VEX appears

Only in the OpenVEX sidecar, for every format (spec 2018, #1921: BSI
TR-03183-2 §8.1.14 requires an SBOM not to carry vulnerability information).
The sidecar is written beside the document and named after it
(`out.cdx.json` → `out.openvex.json`), and each document references it:

- **CycloneDX**: a top-level `externalReferences[]` entry of type
  `exploitability-statement`, with the sidecar's relative path and SHA-256.
  Milestone 1068 also put the statements in `vulnerabilities[]`; that key is
  no longer written.
- **SPDX 2.3**: `externalDocumentRefs[]` `DocumentRef-OpenVEX`, with its
  SHA-256.
- **SPDX 3**: an `externalRef` of type `vulnerabilityExploitabilityAssessment`
  on the `SpdxDocument`.

In the sidecar:

- **Backport.** One `fixed` statement per (component, CVE), on the
  component's qualified PURL. No statement marks a patched component
  `affected` for a CVE its own patches resolve.
- **nixpkgs declaration.** `affected`, with the build as the product and the
  declared component as its subcomponent (see below).
- **Evidence grade.** `impact_statement` carries it.

A document that does not contain a statement's component (a `--split`
document, a root override that drops it) counts that claim in
`waybill:vex-claims-omitted`. The sidecar still names it by PURL.

```sh
jq -c '.externalReferences[] | select(.type=="exploitability-statement") | .url' out.cdx.json
jq -c '.statements[] | {cve: .vulnerability.name, status, products: [.products[]."@id"]}' out.openvex.json
grype sbom:out.cdx.json --vex out.openvex.json   # backported CVEs drop out
```

**No sidecar is not a claim that nothing is vulnerable.**
It holds only what waybill could observe at scan time. waybill does not match
components against advisory databases; run a vulnerability scanner over the
SBOM for that, and use these statements to filter its findings.

### Coverage, and its limit

The CVE is read out of the patch filename. That is evidence the maintainers
believed the version vulnerable; it is not proof the patch fully resolves
the issue, and a backport whose filename names no CVE is invisible to it.
Every CVE association therefore carries
`waybill:patch-evidence-grade = filename-derived`, and a future stronger
provenance will be distinguishable from it rather than indistinguishable.

**Most backports name no CVE.** Measured, 167 of 187 patches on one project
and 153 of 169 on the other — 89% and 91%. The counts are emitted at
document scope in `waybill:nix-closure` precisely so that absence of a VEX
statement does not read as absence of a backport:

```sh
waybill sbom scan --path . --nix-closure --format cyclonedx-json --output sbom.json
jq -r '.metadata.properties[]|select(.name=="waybill:nix-closure").value' sbom.json
# {"attribute":"default","components-emitted":348,"derivations":1275,
#  "distinct-cves":18,"patches":187,"patches-without-cve":167,
#  "roles":{"artifact-input":264,"both":52,"build-tooling":134,
#           "unreferenced":825}}
```

The attribute is in that record because it is load-bearing: two attributes
of one flake yield different closures, so the counts cannot be read without
knowing which was taken.

### Finding the patched components

```sh
jq -r '.components[]|select(.pedigree)
       |"\(.name)@\(.version) \([.pedigree.patches[].resolves[]?.id]|unique|join(","))"' \
  sbom.json | grep CVE
# unzip@6.0 CVE-2014-8139,CVE-2014-8140,…,CVE-2019-13232,CVE-2021-4217
```

### Cost and failure

`--nix-closure` degrades with the same reason codes as `--nix-eval` (see
**Failure diagnostics** above) and refuses outright under `--offline`:
resolving a flake reference fetches, and Nix's own `--offline` governs
substituters rather than flake inputs, so the tier declines rather than
reaching the network behind the flag. With the flag absent, no `nix`
process starts and none of the closure annotations is emitted.

## What nixpkgs itself declares

`--nix-closure` also reads `meta.knownVulnerabilities` — the security
metadata the package set carries about its own packages — and emits it
beside the patch evidence. No extra flag to switch it on; the operator
already consented to evaluation.

It is not free. Measured warm on a 1,275-derivation project, the pass costs
**~935 ms against a 387 ms closure query** — it roughly doubles the scan
rather than disappearing into it. Pass `--no-nixpkgs-security` to skip it;
components, patch attribution and the patch-derived VEX are unchanged. Both
phases log an `elapsed_ms`, so the figure is available from any scan:

```sh
waybill sbom scan --path . --nix-closure 2>&1 | grep elapsed_ms
```

### Read the coverage first

It bounds everything else, and the common case is finding nothing:

```sh
jq -r '.metadata.properties[]
       | select(.name=="waybill:nixpkgs-security").value' sbom.json
```

**Expect an empty result on most projects.** A project that builds has
already permitted whatever insecure packages it contains — Nix refuses to
*evaluate* one otherwise. So silence means "this build accepted no policy
exceptions", not "the check did not run". The coverage record is what
distinguishes those.

**Expect partial coverage.** Measured on one real project: 280 of 376
members confirmed (74%), 96 unchecked. Declarations are read from plain
nixpkgs at the revision `flake.lock` pins, so two kinds of member never
resolve:

- **packages the project defines itself** — not in nixpkgs, so there is no
  maintainer statement to read;
- **packages the project overlays or overrides** — the override changes the
  output path, the verification rejects the candidate, and the member is
  recorded unchecked.

Both are safe: nothing is attached to the wrong build. A heavily-overlaid
project simply sees a higher unchecked count. Reaching the project's actual
package set would require `--impure`, which would restore access to the host
environment, and the narrower reach is the price of keeping the evaluation
pure.

Some members are rejected because an attribute of that name builds
something else: moat's closure holds the Haskell library `lens`, while
top-level `pkgs.lens` is `lens-desktop`, an unrelated application. Those are
false attributions the output-path check prevents — a security claim on a
component that was never in the build. waybill tries every package set and
takes the first whose output path matches, so a wrong name in an earlier set
no longer hides a right one in a later set.

### Two kinds of declaration, two destinations

About 72% of entries name a CVE and 28% do not, and the split is not a matter
of strength — it is a matter of what they describe.

**CVE-bearing entries become VEX**, never SBOM content:

```sh
jq -r '.statements[]
       | select(.impact_statement // "" | test("nixpkgs declares"))
       | "\(.vulnerability.name)  \(.products[0].subcomponents[0]["@id"])"' \
  sbom.openvex.json
```

Each names the build as its product with the declared component as a
subcomponent — "this artifact is affected, via this component" — and carries
`nixpkgs-declared` as its evidence grade, distinct from the
`filename-derived` grade a patch earns.

**Entries naming no CVE become a per-component annotation** on the SBOM:

```sh
jq -r '.components[]
       | select(.properties[]?.name=="waybill:nixpkgs-declaration")
       | .name' sbom.json
```

These are the ones no advisory feed carries: `googleearth-pro` declaring it
bundles vulnerable openssl, ffmpeg, gdal and proj; four packages declaring a
vendored end-of-life Electron; `minio` declaring upstream abandonment. An
SBOM of such a package lists the package, not the OpenSSL inside it — so no
version matcher can reach it. They are in the SBOM rather than in VEX because
each is a *composition* fact: it says there are components inside this one
that the document does not list.

**Not everything nixpkgs writes here is published.** A declaration whose
subject is a party rather than the software — "… was acquired by \<company\>,
a company distrusted by the community" — is withheld. It is still read and
counted, and the withholding is logged, so it stays distinguishable from
nixpkgs having said nothing; it simply does not go into a document that
every consumer of the artifact will read. Two of the 27 distinct prose
declarations in one revision fall in this class. Composition and lifecycle
declarations are unaffected.

### When nixpkgs and a patch disagree

If nixpkgs declares a CVE that a patch on the same component also names, the
declaration wins: the `affected` is emitted and the patch-derived `fixed` is
withheld. A maintainer stating a version is vulnerable outranks a CVE read out
of a filename, and a `fixed` against an explicit contrary declaration would
let a consumer dismiss a real finding on the weaker evidence. The two are
matched on the component's PURL with qualifiers removed, and the claim is
withheld even when the declaration itself cannot be emitted for want of a
document subject.

Nothing is lost. The patch stays in the component's `pedigree.patches[]`, so
the build's patching is still visible; what is withheld is the suppression,
not the evidence. `reconciliations-withheld` in the coverage record counts
them, so silence stays distinguishable from suppression.

### Why not just use an advisory database

For language ecosystems, do — OSV has them, and this adds nothing. For system
packages OSV is complete *per distro*, and Nix is not one of the distros.
Measured: Alpine files `ALPINE-CVE-2014-8139`, `-8140` and `-8141` against
`unzip`, and Nix builds that same upstream 6.0 with patches named for those
same three CVEs. Borrowing a neighbouring distro's advisories gives a
confidently wrong answer. `pkg:generic/unzip@6.0`, which is what waybill
emits for a closure member, matches nothing in OSV at all.

## Asking what the reader sees (`waybill debug closure-dump`)

Questions of the form *"does waybill see this derivation, and what does it
call it?"* are answered by the reader, not by reading a closure JSON by hand:

```sh
nix derivation show --recursive <flakeref> > closure.json
waybill debug closure-dump --closure-json closure.json --summary-only
waybill debug closure-dump --closure-json closure.json --filter cups-headers
```

Per derivation it reports the declared `pname` **and which carrier holds it**,
the name with the `pname()` fallback applied, the C182 role, whether
`emits_as_component` admits it, the milestone-1282 member role, edge
eligibility and the identity hash. It calls the same functions the emitter
does, so an answer here cannot disagree with what a scan emits.

**Why it exists.** Four wrong findings in one session came from modelling the
reader in a throwaway script instead of asking it. Two distinctions did the
damage, and both are a column in this output:

- **`pname` has two carriers.** It is read from the flat `env` map *and* from
  the typed `structuredAttrs` object. On one real closure 66 of 1,275
  derivations keep it in the typed carrier; a script reading `env` alone
  called them nameless and reported ten as a coverage gap. They declare a
  `pname` and are suppressed for a documented reason.
- **A derivation's name is not its component's name.** nix names a derivation
  `python3.13-urllib3`; the component is `urllib3`, from `pname`. Comparing
  raw derivation names against another tool's component names counted 74
  packages as missing that were present under a different spelling.

Neither was a knowledge problem — both rules are documented above and were
quoted while being violated. A diagnostic that shares the reader's code is a
control that does not depend on remembering them.

## Import-from-derivation (`--nix-allow-ifd`)

**What it is.** Many Haskell flakes describe their package with cabal2nix at
evaluation time (`callCabal2nix`, `developPackage`,
`packageSourceOverrides`). To evaluate them, nix first **builds** a small
derivation — the generated Nix expression — and imports its output, all
during evaluation. That is import-from-derivation (IFD).

**Why waybill refuses it by default.** A build during evaluation runs code
from the scanned repository. waybill passes
`allow-import-from-derivation false` to every Nix invocation and checks
that nix applied it. Such a flake therefore degrades with
`import-from-derivation-required`, and the WARN says so and names the
opt-in. Measured on three of the four public project flakes in the recall
corpus (`specs/1283-nix-allow-ifd/measurements/`): no closure, and 7% and
12% recall of real vulnerabilities on the two measurable on macOS. Building
the output beforehand does not help: slack-web's output was already in the
store and evaluation was still refused.

**The opt-in.** `--nix-allow-ifd`, with `--nix-closure` or `--nix-eval`
(clap rejects it alone), passes `allow-import-from-derivation true` to
every Nix evaluation those tiers make: the closure, the attribute listing,
the output selection, the version, licence and declaration evaluations. It
verifies the allowance exactly as it verifies the refusal; if nix does not
report `= true`, nothing is evaluated (`ifd-allowance-unverified`). If an
IFD build fails, the reason is `import-from-derivation-build-failed`. If
it outlasts the budget, the reason is `budget-exceeded`.

> **Do not use it on an untrusted flake.** Nix will build derivations while
> evaluating it, running code the repository supplies.

**The sandbox caveat.** Where nix's sandbox is off, those builds run
unsandboxed with your user's access. Off is nix's macOS default. waybill
reads `sandbox` from the same `nix config show` listing, and with the opt-in
and `sandbox = false` it logs one WARN per scan:

```text
WARN --nix-allow-ifd: nix's sandbox is off; derivations built during evaluation run unsandboxed with your user's access.
```

It still proceeds. waybill records the sandbox setting and never changes it.

**Nothing else is relaxed.** `--accept-flake-config` and `--impure` stay
refused, so a flake's `nixConfig` substituters and keys are still ignored
(slack-web's and slacklinker's request extra substituters). IFD derivations
build from your configured substituters, or locally. They may fetch through
nix, as any nix build does; that is the exposure the caution above
describes.

**The document says which.** Every scan that admits a Nix tier carries
`waybill:nix-evaluation-policy` (C217) at document scope, on success and on
degradation alike:

```text
{"import-from-derivation":"allowed","sandbox":"false","schema":1,"verified":true}
```

`import-from-derivation` is what was requested, `verified` whether a
pre-flight confirmed nix applied it, and `sandbox` nix's own value, or
`null` when nix reported none. Without the opt-in it reads `"refused"`.
Two documents of one flake, with and without the opt-in, can differ
greatly, so the record is how a reader tells which one they hold.

**sbomnix differs.** sbomnix 1.9.0 never passes the setting, so it inherits
nix's default, `allow-import-from-derivation = true`, and performs IFD
silently (`specs/1283-nix-allow-ifd/measurements/sbomnix-and-host.txt`:
no occurrence of the setting in its source, and `nix config show` reporting
`true` and `sandbox = false` on the measured host). That is why it reads
these flakes and waybill, by default, does not.

## Security guidance

**Prefer a sandbox.** Either flag starts an evaluator on a tree you are
analyzing. Treat it the way you would treat running the project's build.

The two differ in what they evaluate, and it matters:

- `--nix-eval` evaluates **nixpkgs** at the revision `flake.lock` pins. It
  reads the scanned repository's lockfile but does not evaluate the
  repository's own expressions.
- `--nix-closure` evaluates the **project's own flake**, because
  instantiating a derivation requires it. Expressions authored in the
  repository run.

Defences are on by default. The one that can be relaxed is the
import-from-derivation refusal, and only by `--nix-allow-ifd` (see
[above](#import-from-derivation---nix-allow-ifd)); the rest are not
configurable:

- **Pure mode.** No `--impure` on the resolving call, so the host
  environment is unreadable (`builtins.getEnv "HOME"` returns `""`).
  Passing the platform explicitly is what makes this possible;
  `builtins.currentSystem` does not exist in pure mode.
- **Import-from-derivation refused**, so evaluation cannot build
  anything or run a builder.
- **The refusal is verified, not assumed.** A `nix` that does not
  support the setting accepts the flag, warns, and exits 0 — asking is
  not evidence of getting. waybill checks `nix config show` reflects it.
- **A wall-clock budget.** Nix bounds recursion depth but not time.
- **No writes** outside the Nix store and waybill's own cache.
- **The flake is never allowed to configure Nix.** A flake can request
  settings of its own through `nixConfig`, including
  `allow-import-from-derivation` — real ones do; `slack-web` sets it.
  Nix ignores such requests as untrusted unless `--accept-flake-config`
  is passed, which waybill never passes. Measured: a flake carrying that
  setting is refused by waybill's invocation and builds its derivation
  once `--accept-flake-config` is added.

Those defences apply to both flags. Import-from-derivation is refused on
the closure call too, so the project's flake can be evaluated but cannot
build anything or run a builder during evaluation — unless
`--nix-allow-ifd` is passed, in which case it can, and the document says so
(C217).

An earlier version of this section described taking the derivation closure
as a possible future step, and said that if it landed, repository-authored
expressions would run. It landed, in milestone 1035, and they do. The
sandbox advice above is no longer precautionary for `--nix-closure`; it
describes the actual exposure. `--nix-eval` remains the narrower of the
two, and nixpkgs is still code waybill does not audit.

## Related

- [SBOM format mapping](./sbom-format-mapping.md) — rows C177 through C185,
  and C217 (`waybill:nix-evaluation-policy`)
- [Reading a Waybill SBOM](./reading-a-waybill-sbom.md)
