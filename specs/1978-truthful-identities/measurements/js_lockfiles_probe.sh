#!/bin/sh
# Spec 1978 (#2037): what each JavaScript package manager records for a git
# and a file: dependency, and what waybill names them. Writes real lockfiles
# with npm, yarn (v1), pnpm and bun from one package.json, removes
# node_modules, then scans each with the given waybill.
#   js_lockfiles_probe.sh <waybill> <out-dir>
# Network: the registry and github.com (one small public repository).
set -eu
W=$1; OUT=$2
GIT_DEP="github:sindresorhus/escape-string-regexp#ba9a4473850cb367936417e97f1f2191b7cc67dd"
mkdir -p "$OUT"
for pm in npm yarn pnpm bun; do
  D="$OUT/$pm"; rm -rf "${D:?}"; mkdir -p "$D/local-thing"
  printf '{"name":"waybill-fixture-local","version":"0.3.0"}\n' > "$D/local-thing/package.json"
  printf '{"name":"waybill-fixture-app","version":"1.0.0","private":true,"dependencies":{"is-number":"7.0.0","escape-string-regexp":"%s","waybill-fixture-local":"file:./local-thing"}}\n' "$GIT_DEP" > "$D/package.json"
  ( cd "$D" && case $pm in
      npm)  npm install --package-lock-only --ignore-scripts --no-audit --no-fund >/dev/null 2>&1 ;;
      yarn) yarn install --ignore-scripts --non-interactive >/dev/null 2>&1 ;;
      pnpm) pnpm install --lockfile-only --ignore-scripts >/dev/null 2>&1 ;;
      bun)  bun install --lockfile-only --ignore-scripts >/dev/null 2>&1 ;;
    esac ) || echo "$pm: install failed"
  rm -rf "$D/node_modules"
  ls "$D" | tr '\n' ' '; echo
  "$W" --offline sbom scan --path "$D" --format cyclonedx-json --output "cyclonedx-json=$OUT/$pm.cdx.json" >/dev/null 2>&1 || echo "$pm: scan failed"
done
