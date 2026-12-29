# Implementation Plan: docs-only pull requests skip the macOS, Windows and keyless lanes

**Branch**: `ci-docs-only-skip` | **Spec**: `spec.md`

## Technical context

- Bash, run by ci.yml on `ubuntu-latest`, and under macOS's `/bin/bash` 3.2 by the tests.
- The file list comes from the pinned `dorny/paths-filter` the `changes` job already uses (`list-files: json`, one filter `all: '**'`, which matches dot-paths).
- `jq` turns the list into lines for `scripts/changed-code.sh`.

## Constitution check (4.2.0)

- **Pre-PR Verification:** unchanged. The local gate runs the three commands, and on every PR CI still runs them on Linux.
- **Compliance:** no principle is touched; this changes which CI jobs run, not waybill's behaviour.

## Design

- `changes` gains two steps, both `if: github.event_name == 'pull_request'`: the file list, then the classifier writing `code` to `$GITHUB_OUTPUT`. The workflow passes the list through `env`, never `${{ }}` in `run:`.
- Each of the four lanes gains `needs: changes` and `if: needs.changes.outputs.code != 'false'`. An empty `code` (push, dispatch) runs them.
- Cost: those lanes start after `changes`, 10–12 s over the last 5 green PR runs.
