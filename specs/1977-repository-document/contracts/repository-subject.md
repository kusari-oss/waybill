# Contract: the repository subject and C339

## When the rule is consulted

`pass:repository-subject` runs on every scan. It consults the rule only when all of these hold:
1. the scan is a `--path` scan (`ScanTargetKind::Path`);
2. no `--root-*` override is active;
3. `select_root` with no repository returns `SyntheticPlaceholder`.

Otherwise the pass does nothing, inserts no fact, and the document is unchanged.

## What the rule decides

| Situation | Subject | C339 |
|---|---|---|
| `--repo <url>` and `--git-ref <ref>` | identity of `<url>` at `<ref>` | `{"state": "operator"}` |
| scan root is not its repository's top, or has no `.git` | the placeholder (today's) | none |
| clean checkout at its top (research R1) | identity of the chosen remote (or `--repo`) at the HEAD commit | `{"commit": "<sha>", "state": "clean"}` |
| modified checkout at its top | the placeholder | `{"commit": "<sha>", "state": "modified", "differences": {"<kind>": n, …}}` |
| git could not answer | the placeholder | `{"state": "unverified", "reason": "<reason>"}` |

**Identity** follows spec 1530's submodule identity (research R2):
- a GitHub, GitLab, Bitbucket or Codeberg remote gives `pkg:<forge>/<owner>/<repo>@<v>` (lowercased where purl-spec requires it);
- any other remote gives `pkg:generic/<repo>@<v>?vcs_url=git+<url>`;
- no remote gives `pkg:generic/<directory>@<v>`.

The remote is `origin`, else `upstream`, else the first listed. Credentials are stripped.

**Heuristic:** `repository-checkout`, 0.90. C69 carries it when main modules lost to it, as for any heuristic.

## The subject in each format

| | CycloneDX 1.6/1.7 | SPDX 2.3 | SPDX 3.0.1 |
|---|---|---|---|
| identity | `metadata.component` `name`, `version`, `purl` | root package `name`, `versionInfo`, purl `externalRefs` | root element `name`, `software_packageVersion`, `software_packageUrl` |
| licence | `licenses[]`, `acknowledgement: declared` | `licenseDeclared` (+ `hasExtractedLicensingInfos` for a `LicenseRef`) | `hasDeclaredLicense` (+ `CustomLicense` for a `LicenseRef`) |
| source | existing `vcs` reference (unchanged) | `downloadLocation: git+<https url>@<commit>` | `software_downloadLocation`, same value |
| licence file | `license.url` (C263's native carrier) | C263 annotation | C263 annotation |

## C339 `waybill:source-checkout`

Document scope, one JSON object, keys sorted:
- `state`: `clean` | `modified` | `unverified` | `operator`;
- `commit` (with `clean` and `modified`): the 40- or 64-hex HEAD;
- `differences` (with `modified`): kind → count, only kinds with a non-zero count (data-model `Difference`);
- `reason` (with `unverified`): `git-not-found` | `refused` | `timed-out` | `git-failed` | `no-commit`;
- `licence-files` (present when the scan root has licence files): sorted `[{"path", "licence"}]`, where `licence` is the SPDX expression the file gave, a `LicenseRef-…` id, or `unread:<reason>`.

The three emitters place it as for every document row: CycloneDX `metadata.properties[]`, SPDX 2.3 document annotation, SPDX 3 document Annotation. Parity: `SymmetricEqual`.

## The licence

- **One root licence file:** its result becomes the subject's declared licence, and C263 is `["<path>"]`.
- **Several:** no declared licence and no C263. C339 lists each with its result.
- **None:** nothing.

A subject that is not `Repository` never takes a root licence.
