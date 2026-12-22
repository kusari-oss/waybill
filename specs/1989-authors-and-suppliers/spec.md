# Feature Specification: A package's authors are its authors, not its supplier; the scanned project's own package is not credited to a registry that did not supply it; and creators and authors carry their email in each format's own field (#2136, #2065, #1922)

**Feature Branch**: `1989-authors-and-suppliers`
**Created**: 2026-12-22
**Status**: Draft
**Input**: User description:
- **Readers:** the gem, npm and pip readers put a package's manifest authors in its supplier field.
- **The project's own package:** an npm, pypi, gem or nuget main module is credited to its public registry.
- **Creators:** `--creator` and `--metadata-file` creators keep an email inside the name string.

Scope: those three readers, the own package's supplier, and the SBOM's creators. The distro readers (alpm, apk, dpkg, rpm, opkg, ipk) are out of scope: a distribution's maintainer, packager or vendor is arguably its supplier.

## Measured starting point (main `09ebaea`, 2026-12-22, `--offline`, empty `HOME`)

Run on main before this spec was written, on synthetic `waybill-fixture-*` trees. The probe is `measurements/authors-probe.sh`; its output is in `measurements/specify-time.md`, and two runs gave byte-identical output. Re-derive at plan time.

| Tree | Component | CycloneDX `supplier.name` | SPDX 2.3 `supplier` | SPDX 3 `suppliedBy` | authors / originator |
|---|---|---|---|---|---|
| installed gemspec, `authors = ["Waybill Fixture Author", "Second Author"]` | `waybill-fixture-gem` | `Waybill Fixture Author, Second Author` | `Organization: Waybill Fixture Author, Second Author` | an `Organization` with that name | none |
| `node_modules/<name>/package.json` with `author` (an object; a string) | `waybill-fixture-npm`; `@waybill-fixture/scoped` | `Waybill Fixture Author <author@example.invalid>`; `Scoped Author <scoped@example.invalid>` | `Organization: <the same>` | an `Organization` | none |
| the same lock, no `node_modules/` (control) | the same two | `npmjs.com`; `@waybill-fixture` | `Organization: npmjs.com`; `Organization: @waybill-fixture` | an `Organization` | none |
| dist-info `Author` + `Author-email` | `waybill-fixture-pip` | `Waybill Fixture Author <author@example.invalid>` | `Organization: <the same>` | an `Organization` | none |
| dist-info `Author-email: First Author <…>, Second Author <…>`, plus `Maintainer-email` | `waybill-fixture-pip2` | `First Author <first@example.invalid>, Second Author <second@example.invalid>` | `Organization: <the same>` | one `Organization` | none |
| `package.json` + lock, `author` declared | the project's own `waybill-fixture-app` | `npmjs.com` | `Organization: npmjs.com` | an `Organization` | none |
| `pyproject.toml`, `authors` declared | the project's own | `PyPI` | `Organization: PyPI` | an `Organization` | none |
| gemspec, `authors` declared | the project's own | `RubyGems` | `Organization: RubyGems` | an `Organization` | none |
| csproj, `<Authors>` and `<Company>` declared | the project's own | `nuget.org` | `Organization: nuget.org` | an `Organization` | none |
| `Cargo.toml`, `authors` declared | the project's own | none | none | none | none |

What the code does (read, then confirmed by the rows):
- **Authors become the supplier.**
  - gem: `gem.rs::gemspec_to_entry` joins an installed gemspec's `authors` with `", "`.
  - npm: `npm/walk.rs` and `npm/enrich.rs::extract_author_string` take an installed `package.json`'s `author`, or else its first `maintainers` entry.
  - pip: `pip/dist_info.rs` concatenates `Author` and `Author-email`.

  All three put the result in `PackageDbEntry.maintainer`. `scan_fs/mod.rs` and `nix/closure/contents.rs` prefer `maintainer` over `supplier_from_purl`, so it becomes the supplier, written as an `Organization` in SPDX 2.3 and SPDX 3. People are therefore emitted as an organisation, and several authors become one agent named `A, B`.
- **The supplier depends on what was installed:** an npm package's supplier is the registry or a person depending on whether `node_modules/` was present when the scan ran.
- **The project's own package (#2065):** it carries no C1, so `supplier_from_purl`'s registry table credits it to `npmjs.com`, `PyPI`, `RubyGems` or `nuget.org`. A cargo main module gets none, because spec 1971 requires `from_crates_io`. No reader reads the project's own manifest authors.
- **Creators (#1922):** `--creator "Person: Waybill Fixture Creator <creator@example.invalid>"` is written as one name string in all three formats:
  - CycloneDX `metadata.authors[].name`;
  - SPDX 2.3 `creators`, as `Person: Waybill Fixture Creator <creator@example.invalid>`, where SPDX 2.3's form is `Person: name (email)`;
  - SPDX 3, a `Person` whose `name` holds the email, with no external identifier.

  `--creator "Organization: Waybill Fixture Org (https://example.invalid)"` becomes CycloneDX `metadata.manufacturer.name` with the URL inside it. `--metadata-file` `creators[]` uses the same parser (`binding/user_metadata/creator.rs`).
- **Spec 1988 is the precedent:**
  - a crate's manifest `authors` go to the internal key `waybill:manifest-authors`, `[{name, email?}]`;
  - the writers emit it as CycloneDX `authors[]`, SPDX 2.3 `originator` (the first author) and SPDX 3 `originatedBy` `Person`s (mapping row A5);
  - the supplier stays `crates.io`.
- **The committed public-corpus goldens:**
  - **Registry suppliers:** 6 of the projects' own packages carry one, in 4 targets: `npm-express` (`express`), `pants-example-javascript` (`demo`), and `python-flask` (`flask`, `flaskr`, `js-example`, `flask-example-celery`). Of all 195 own packages, 142 have no supplier and 47 a Go or Maven namespace.
  - **Author suppliers:** none of the 347 `pkg:npm` and `pkg:gem` components has an author as supplier. The corpus does not show #2136.

## Clarifications

### Session 2026-12-22

- Q: Where do an installed gem, npm or pip package's manifest authors go? → A: To `waybill:manifest-authors`, one `{name, email?}` per author, split from joined forms, and emitted as CycloneDX `authors[]`, SPDX 2.3 `originator` (first author) and SPDX 3 `originatedBy`. The supplier comes from `supplier_from_purl` (A1).
- Q: What happens to npm `maintainers` and pip `Maintainer`/`Maintainer-email`? → A: Both are dropped; only declared authors become authors, and npm's fallback from `author` to the first `maintainers` entry goes (A2).
- Q: What does the scanned project's own package (main module, workspace member, demoted main module) get? → A: No registry supplier for npm, pypi, gem or nuget, as for cargo since spec 1971. Its manifest authors become its authors: `package.json` `author`, `pyproject.toml` `[project].authors`, gemspec `authors`, csproj `<Authors>` and `Cargo.toml` `authors`. csproj `<Company>` is not read (A3).
- Q: How do `--creator` and `--metadata-file` creators carry an email or URL? → A: `Name <email>` and `Name (email)` are accepted for `Person:` and `Organization:`, and a URL for `Organization:`. An email goes to CycloneDX `metadata.authors[].email` / `metadata.manufacturer.contact[].email`, SPDX 2.3 `Type: Name (email)`, and an SPDX 3 `externalIdentifier` of type `email`. A URL goes to CycloneDX `metadata.manufacturer.url` and an SPDX 3 `externalIdentifier` of type `urlScheme`; SPDX 2.3, which has no slot, leaves it out (A4).
- Q: Does the PR close #1922? → A: No: "Refs #1922". It stays open under #1903; after the land, a comment records what remains (the distro readers' contact data, deps.dev `links[]`) (A5).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An installed package's authors are its authors (Priority: P1)

An operator scans an installed Python environment, a `node_modules` tree or a Ruby installation and reads each package's supplier. It names one or more people, often several joined into one name, typed as an organisation. The same packages scanned from the lockfile alone name the registry. A reader of the SBOM cannot tell who supplied the package from who wrote it.

**Why this priority**: the supplier is an NTIA and BSI minimum element. A false supplier on every installed npm, pip or gem package is the most widespread defect here.

**Independent Test**: the probe's gem, npm, npm-control and pip rows, every format.

**Acceptance Scenarios**:

1. **Given** an installed package whose metadata names authors, **When** it is scanned, **Then** its supplier is what the scan gives without the installed metadata (the npm control row), and each declared author appears as one of its authors (A1).
2. **Given** several authors, **Then** each is a separate author: CycloneDX one `authors[]` entry each, SPDX 3 one `Person` each, SPDX 2.3 `originator` the first.
3. **Given** an author with an email, **Then** the email is in each format's email slot, not in the name.
4. **Given** npm `maintainers` or pip `Maintainer`/`Maintainer-email`, **Then** they appear as neither authors nor supplier (A2).
5. **Given** the npm tree with and without `node_modules/`, **Then** the supplier is the same, and the documents differ only by the authors the installed metadata adds and by `waybill:file-inventory-skipped-build-dirs` (SC-002).

---

### User Story 2 - The scanned project's own package is not credited to a registry (Priority: P1)

An operator scans their own npm, Python, Ruby or .NET project. The document's subject package says its supplier is npmjs.com, PyPI, RubyGems or nuget.org. The registry supplied nothing: the tree is the project's own source.

**Why this priority**: the false supplier sits on the document's own subject, the one component every consumer reads first.

**Independent Test**: the probe's `main-*` rows, every format.

**Acceptance Scenarios**:

1. **Given** each of the probe's own-package trees, **Then** the own package's supplier follows A3: no registry supplier for npm, pypi, gem or nuget, as cargo already does.
2. **Given** an own package whose manifest declares authors, **Then** those authors appear as its authors (A3).
3. **Given** a dependency of the same project, from the registry, **Then** its supplier is unchanged.

---

### User Story 3 - Creators carry their email in the format's own field (Priority: P2)

An operator passes `--creator "Person: Name <email>"` to meet BSI TR-03183-2's requirement that the SBOM's creator be identified by an email address. The email is written inside the name string, which no consumer reads as an email, and SPDX 2.3's `creators` form says `(email)`.

**Why this priority**: the operator already gives the data. It is lost in every format, but only for operators who pass a creator.

**Independent Test**: the probe's creator rows, every format, plus schema validation.

**Acceptance Scenarios**:

1. **Given** `--creator "Person: Name <email>"` or `"Person: Name (email)"`, **Then**:
   - CycloneDX `metadata.authors[]` has `name` and `email`;
   - SPDX 2.3 has `Person: Name (email)`;
   - SPDX 3's `Person` has `name` and the email in its native slot (A4).
2. **Given** an `Organization:` creator with an email or URL, **Then** each format carries it as A4 says.
3. **Given** a creator with no email, **Then** the document is as today.
4. **Given** the same creators through `--metadata-file`, **Then** the same.

---

### Edge Cases

- **An author string with no email,** or only an email (pip `Author-email: a@x` with no `Author`). A name-only author has a name. An email-only author takes the email as its name and email, as spec 1988's parser does for any string.
- **pip `Author-email` with several comma-separated `Name <email>` entries** (core metadata 2.1+): one author each. A name containing a comma inside quotes is kept whole.
- **An npm `author` with a URL** (an object's `url`, or a string's trailing `(url)`): the URL is dropped and the name and email kept. A component author has no URL slot in any of the three formats as waybill writes them: CycloneDX `organizationalContact` has `name`, `email` and `phone` only (research R2).
- **An npm `contributors` array:** not read today. It stays unread (out of scope).
- **An installed package that is also in the lockfile:** one component, as today; the authors come from the installed metadata.
- **The nix closure path** (`nix/closure/contents.rs`): it takes `maintainer` the same way, so it follows the same rule.
- **An own package that is also published** (`express` in `npm-express`): still no registry supplier. The scanned tree is not the registry's copy (spec 1971's reasoning for cargo).
- **Workspace members and a demoted main module** (`waybill:demoted-from-main-module`, as in `python-flask`): readers emit workspace members as main modules, so US2 applies; a demoted main module was one when its supplier was decided. A synthetic `workspace-root` component (uv, bun) is `pkg:generic` and has never had a registry supplier (research R3).
- **`--annotator`:** it takes the same `Type: Name` form. Out of scope.

## Requirements *(mandatory)*

### Functional Requirements

**Installed packages (User Story 1)**
- **FR-001**: The gem, npm and pip readers MUST NOT put a package's manifest authors in its supplier.
- **FR-002**: Each author an installed package's metadata declares MUST appear as a separate author of that component, with its email (when declared) in each format's email field, not in the name (A1).
- **FR-003**: npm `maintainers` and pip `Maintainer`/`Maintainer-email` MUST NOT become a component's authors or supplier (A2).
- **FR-004**: An installed package's supplier MUST NOT depend on whether the installed metadata was present. It is what `supplier_from_purl` gives.

**The project's own package (User Story 2)**
- **FR-005**: A scanned project's own package (main module, workspace member, or demoted main module) MUST NOT be given a public registry as supplier. A namespace supplier (a maven group, a golang host and owner, an npm `@scope`) is kept (A3).
- **FR-006**: Where the own package's manifest declares authors, they MUST appear as its authors, each with its email (when declared) in each format's email field, for npm, pypi, gem, nuget and cargo (A3).

**Creators (User Story 3)**
- **FR-007**: `--creator` and `--metadata-file` creators MUST accept an email in `Name <email>` or `Name (email)` form, and MUST write it to each format's own email field. An `Organization:` creator's URL MUST go to CycloneDX's and SPDX 3's URL slots, and be left out of SPDX 2.3 (A4).
- **FR-008**: Every document this changes MUST validate against CycloneDX 1.6, SPDX 2.3 and SPDX 3. That includes documents with several authors, an author with no email, and a creator with an email.

**Scope and predictions**
- **FR-009**: Every committed document, corpus golden, invariant declaration, quality-corpus band and bench number that changes MUST be predicted before the change from the base binary's output against the head's, and verified by a whole-document comparison in every format. This covers every quality-corpus target.
- **FR-010**: The three formats MUST agree on each component's first author, name and email (mapping row A5's parity extractor), for the new readers too, and on the operator-supplied creators, name and email (new mapping row G5). No extractor read creators before this spec, so nothing would catch the formats disagreeing on a creator's email.

### Key Entities

- **An author:** a person (or entity) a package's own metadata names as having written it: `{name, email?}`, carried by `waybill:manifest-authors` (spec 1988).
- **A supplier:** who distributed the package. For a registry package, the registry. For the scanned project's own package, not a registry.
- **The project's own package:** a component its reader emits with `waybill:component-role` `main-module` (workspace members included), whether or not root selection later demotes it.
- **A creator:** who or what made the SBOM: `Tool`, `Organization` or `Person`, now with an optional email (and URL for an organisation).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (installed packages):** in the probe's gem, npm and pip rows:
  - no supplier names a person;
  - every declared author appears as its own author, in all three formats;
  - every declared email is in an email field.
- **SC-002 (`node_modules/` makes no difference):** the probe's npm rows, with and without `node_modules/`, give the same supplier for every package. Their whole documents differ only by the authors (CycloneDX `authors[]`, SPDX 2.3 `originator`, SPDX 3 `originatedBy` and its `Person` elements) and by the document property `waybill:file-inventory-skipped-build-dirs`, which a `node_modules/` directory sets to `1` on main already (`measurements/plan-time.md`).
- **SC-003 (own packages):** in the probe's `main-npm`, `main-pypi`, `main-gem` and `main-nuget` rows, no own package has a registry supplier, and each declared author is an author (A3). The 6 corpus own packages with a registry supplier lose it, and nothing else in those goldens changes beyond the authors (predicted).
- **SC-004 (creators):** in the probe's creator rows, the creator's email is in CycloneDX `metadata.authors[].email`, in SPDX 2.3 `Person: … (email)`, and in SPDX 3's email slot. All three documents validate.
- **SC-005 (predictions):** every changed committed document, corpus golden, invariant declaration, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions, all confirmed in clarify (2026-12-22):

- **A1 (installed packages' authors; confirmed in clarify):**
  - gem, npm and pip authors go to `waybill:manifest-authors`, one `{name, email?}` per author, split from the joined forms (gemspec arrays, pip's comma-separated `Author-email`);
  - the writers emit them as spec 1988 does: CycloneDX `authors[]`, SPDX 2.3 `originator` (first author), SPDX 3 `originatedBy`;
  - the supplier is left to `supplier_from_purl`, as for cargo.
- **A2 (maintainers; confirmed in clarify):** dropped, including npm's fallback to the first `maintainers` entry when `author` is absent.
  - **npm `maintainers`:** these are the registry accounts allowed to publish, not authors.
  - **pip `Maintainer`/`Maintainer-email`:** none of the three formats has a maintainer field, and calling a maintainer an author is a false statement.
- **A3 (the project's own package; confirmed in clarify):**
  - **Supplier:** none, for npm, pypi, gem and nuget, as for cargo since spec 1971. A manifest's authors are not its supplier (A1), and csproj `<Company>` is not read.
  - **Authors:** its manifest authors go to `waybill:manifest-authors`, from `package.json` `author`, `pyproject.toml` `[project].authors`, gemspec `authors`, csproj `<Authors>` and `Cargo.toml` `authors`.
  - **Namespace suppliers** are unchanged: a maven group, a golang host and owner, and an npm `@scope` name the project's own organisation, not a registry.
- **A4 (creator syntax; confirmed in clarify):**
  - **Accepted:** `Name <email>` and `Name (email)` for `Person:` and `Organization:`.
  - **CycloneDX** writes `metadata.authors[].email` for a person, and `metadata.manufacturer.contact[].email` for an organisation.
  - **SPDX 2.3** writes `Type: Name (email)`.
  - **SPDX 3** writes the agent's `externalIdentifier` of type `email`.
  - **A URL for an organisation** (#1922's fallback) goes to CycloneDX `manufacturer.url` and an SPDX 3 `externalIdentifier` of type `urlScheme`. SPDX 2.3's creator form has no URL, so there it is left out of the name; research confirms the slots.
- **A5 (#1922; confirmed in clarify):** referenced, not closed. Its distro readers' contact data and deps.dev `links[]` remain, and a comment after the land says so.

## Out of Scope

- **The distro readers' maintainer, packager and vendor** (alpm, apk, dpkg, rpm, opkg, ipk).
- **A description field** (#2057).
- **deps.dev `links[]`,** and any metadata from the network.
- **Own-package namespace suppliers** (maven, golang, npm `@scope`).
- **npm `contributors`,** and `--annotator`.

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Parity:** mapping row A5's parity extractor covers the new readers and the email; one new row, G5, covers operator-supplied creators (FR-010).
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR.

## Measure before changing

- **The probe,** on main and on the head, with every control row unchanged.
- **Committed documents** whose expected output names one of these values, by file, counted with `wc -l`:
  - gem, npm and pip components whose supplier is a person;
  - the projects' own packages with a registry supplier;
  - creators carrying an email.
- **The public corpus's npm, pip and gem targets and the quality corpus's,** so the spec says which goldens and bands move. Whether each target's tree holds installed metadata (`node_modules/`, dist-info, `specifications/`) is not yet measured.
- **Predictions from the base binary against the head:**
  - the full test suite (the census of byte-compared baselines);
  - `scripts/corpus-diff-local.sh`, with whole documents and both runs' failing tests;
  - **every** quality-corpus target;
  - the bench, with the local harness.
- **Validation:** schema validation of documents with several authors, an author with no email, and a creator with an email and with a URL.

## Iteration

- **Per step:** a build-time subset, plus `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace`, which is also the baseline census.
- **Before the PR:** `scripts/corpus-diff-local.sh`, and every quality-corpus target, base against head.
- **At the end:** the gate, once.
- **The PR** opens with the corpus dispatch: "Closes #2136", "Closes #2065", and "Refs #1922" per A5.
- **Mutations,** only on the decision points, after the PR opens:
  - each reader's authors going to the authors key, not to `maintainer`;
  - splitting multiple authors;
  - the own-package supplier rule;
  - the creator email split, for each format.
