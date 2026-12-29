#!/usr/bin/env bash
# Whether a pull request changes anything but documentation and spec records
# (spec 2023).
#
#   <changed paths, one per line> | scripts/changed-code.sh >> "$GITHUB_OUTPUT"
#
# Prints `code=false` only when every path is a Markdown file outside the
# crates, examples and test trees (whose Markdown can be scanned as a fixture),
# or a file under docs/ or specs/. Anything else, and an empty list, prints
# `code=true`. ci.yml's `changes` job runs it; on `code=false` the macOS,
# Windows and keyless lanes are skipped. Linux's lint and tests still run:
# tests read the docs and specs.
set -euo pipefail
paths=$(cat)
total=$(grep -c . <<< "$paths" || true)
code=$( { grep -vE '^(docs|specs)/|\.md$' <<< "$paths" || true
          grep -E '^(waybill-cli|waybill-ebpf|xtask|examples|tests)/.*\.md$' <<< "$paths" || true; } | grep -c . || true)
echo "changed-code: $total path(s), $code outside the docs and specs" >&2
if [ "$total" -eq 0 ] || [ "$code" -gt 0 ]; then echo code=true; else echo code=false; fi
