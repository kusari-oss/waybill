# Contract: keyless records (issues)

Written by `.github/workflows/keyless-conformance.yml`'s `report-failure` and `report-success` jobs.

## Who writes

Both jobs run only when:

```yaml
!inputs.dry_run && github.ref_name == github.event.repository.default_branch
```

This is unchanged from #2081, and it fails closed if `default_branch` is absent.

| Job | Also requires |
|---|---|
| `report-failure` | `!cancelled()` and `needs.keyless.outputs.class != 'none'` (an empty class counts) |
| `report-success` | `needs.keyless.result == 'success'` and `needs.keyless.outputs.class == 'none'` |

Values from `needs.*.outputs` reach the scripts through `env:`, never interpolated into `script:` or `run:`.

## Titles

All carry the labels `keyless` and `conformance`. Deduplication is by exact title among open issues with both labels, one title at a time.

| Class | Title |
|---|---|
| `waybill-defect` | `[keyless] waybill keyless signing failed conformance` |
| `could-not-run` (and an empty class) | `[keyless] the keyless conformance check cannot run` |
| retired | `[keyless] Sigstore keyless conformance failing` |

## A failing run (`report-failure`)

1. **Retire the old title.** If an issue under the retired title is open, comment `Superseded by spec 1980: failures are now reported under "<defect title>" or "<cannot-run title>".` and close it.
2. **The class's own issue.** If open, add the run comment. If not, open it with the class's body followed by the run comment.
3. **The other class's issue** is left as it is (FR-011, FR-013).

### Run comment

```text
## Run <run id> — <ISO timestamp>

- Class: **could-not-run** (stage: trust-root)
- The failing tests did not judge waybill in this run.
- Evidence: <evidence>
- Run: <run URL>
```

- The second line appears only for `could-not-run`.
- For `waybill-defect` it reads instead: `A test failed after its checks ran, and the control signed and verified against the same services.`
- An empty class is reported as `could-not-run (stage: classification)`, with evidence `the classifier reported no class`.

### Bodies

- **waybill-defect:**
  - what the suite covers;
  - that the control passed against the same services, so the failure is waybill's to explain;
  - how to reproduce locally.
- **could-not-run:**
  - what the suite covers;
  - that the check could not run, so these runs say nothing about waybill;
  - that each comment names the stage that failed;
  - that the issue closes on the next green run.

Neither body claims a cause beyond the stage (A1).

## A green run (`report-success`)

For each of the three titles, if an issue is open, comment `Keyless conformance green as of <timestamp> (run <run URL>). Closing.` and close it as completed.
