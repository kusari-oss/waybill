#!/usr/bin/env bash
# Spec 1979: the real trees measured before and after, each at a pinned
# commit, fetched shallow by SHA.
#
#   fetch_trees.sh <dir>
set -euo pipefail
dir=$1
mkdir -p "$dir"
fetch() {
  local name=$1 url=$2 sha=$3
  [ -d "$dir/$name/.git" ] && return 0
  mkdir -p "$dir/$name"
  g() { git -C "$dir/$name" -c maintenance.auto=false -c gc.auto=0 "$@"; }
  g init -q
  g remote add origin "$url"
  g fetch -q --depth 1 origin "$sha"
  g checkout -q FETCH_HEAD
  echo "$name $(g rev-parse HEAD)"
}
# #2056: Go repositories with their own modules' plain-text licence files.
fetch go-agent   https://github.com/newrelic/go-agent      ca833510095f2e3e8abf19f6525c0477fb2949d2
fetch kubernetes https://github.com/kubernetes/kubernetes  157e582fcc3ebba3c22b16721f49d6890f784c1f  # v1.37.0, the quality corpus's pin
# #2046: vcpkg overlay ports in res/vcpkg.
fetch rustdesk   https://github.com/rustdesk/rustdesk      29e1852a68f4ab9a28aff6d6fb16aa590c6cb560
# #2043: a PHP application with a committed composer.lock.
fetch bookstack  https://github.com/BookStackApp/BookStack 173fd868bc41f676d291984c444b8acca4537c36
