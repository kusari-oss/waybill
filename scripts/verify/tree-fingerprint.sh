#!/usr/bin/env bash
# A fingerprint of HEAD and the working tree's state: the commit, every
# changed or untracked path, and the uncommitted diff. `make verify-local`
# takes it when its static checks pass and hands it to pre-pr.sh, which skips
# those checks only while the tree still has it.
set -euo pipefail
{ git rev-parse HEAD; git status --porcelain; git diff; } | git hash-object --stdin
