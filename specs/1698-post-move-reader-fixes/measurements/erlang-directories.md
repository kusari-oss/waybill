# Erlang: the directory of a project (FR-001)

Measured at the base commit by asking the binary (documents and the `--split` manifest).

| Tree | Recorded source file | Root inference | `waybill:workspaces-detected` and `waybill:workspace-member` | `--split` `source_dir` |
|---|---|---|---|---|
| `sub/erl/src/<app>.app.src` | that file | `sub/erl/src` | `sub/erl/src` | (single project) |
| umbrella `apps/one/src/…`, `apps/two/src/…` | each file | `apps/one/src`, `apps/two/src` | `apps/one/src`, `apps/two/src` | `apps/one/src`, `apps/two/src` |
| `flat/<app>.app.src` | that file | `flat` | `flat` | (single project) |
| `cfg/rebar.config` only | `cfg/rebar.config` (no main module; one `pkg:hex` dependency) | n/a | `cfg` | n/a |

Declared-dependency attachment takes a main module's directory from the same derivation as `waybill:workspace-member`, so it too uses `…/src` for an Erlang project. No tree was found where that changes a document: it attaches `requirements.txt`-style declarations by directory, and none sits in an Erlang `src/`.

## The tree that shows #1866

`erlang-sub-with-loss`: an Erlang project at `sub/erl/` and a lone version 1 `package-lock.json` at `sub/erl/assets/` (no `package.json`), scanned with no named root.

- Confirmed first: the lockfile yields no npm component and no npm main module (the document's packages are the Erlang project and its two OTP applications). The same tree without the lockfile has root `pkg:hex/waybill_fixture_app@1.0.0`.
- Today: root is the placeholder `pkg:generic/waybill-fixture-root@0.0.0`, with `waybill:root-selection-heuristic` `{"heuristic":"synthetic-placeholder","lost-catalogers":["npm"]}`. The Erlang project's derived directory `sub/erl/src` does not contain `sub/erl/assets`, so the choice is withdrawn.

## Reported, not changed

`waybill:workspaces-detected`, `waybill:workspace-member` and `--split`'s `source_dir` name `<project>/src` for an Erlang project, in documents of every Erlang tree. Changing them changes documents of trees with no lost reader, so it is left for its own change (issue text below, filed after the PR is open).

> **erlang: the project directory in `waybill:workspaces-detected`, `waybill:workspace-member` and `--split` is `<project>/src`**
>
> An Erlang project at `apps/one` with `apps/one/src/<name>.app.src` is reported at `apps/one/src` in `waybill:workspaces-detected`, in the main module's `waybill:workspace-member`, and as `source_dir` in a `--split` manifest. Measured on an umbrella with two applications (spec 1698, `measurements/erlang-directories.md`). Spec 1698 corrected the directory for root inference only. Wanted: `apps/one` in all three. Each Erlang document changes, so each is predicted first.
