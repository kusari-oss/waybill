#!/usr/bin/env bash
# Spec 1719 T014 (SC-003): the base and branch release binaries on each
# scan-ending case, and its control. Compared: the stderr lines that are not
# log lines (the error a refused scan prints), the exit status, and the
# files written. Log lines carry timestamps, so they are not compared here;
# tests/command_passes.rs compares the group's INFO lines.
#
#   bash specs/1719-command-pass-hooks/measurements/scan_ending.sh
set -u
cd "$(dirname "$0")/../../.."
BINS=(target/release/waybill-base-1719 target/release/waybill-after-1719)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
CPE='cpe:2.3:a:waybill-fixture:x:1:*:*:*:*:*:*:*'

# Trees
mkdir -p "$WORK/dpkg/etc" "$WORK/dpkg/var/lib/dpkg"
printf 'ID=debian\nVERSION_ID="12"\n' > "$WORK/dpkg/etc/os-release"
printf 'Package: waybill-fixture-osdep\nStatus: install ok installed\nVersion: 1.0.0\nArchitecture: amd64\nMaintainer: Fixture\nDescription: fixture\n\n' > "$WORK/dpkg/var/lib/dpkg/status"
mkdir -p "$WORK/lost/crate/src" "$WORK/lost/legacy"
printf '[package]\nname = "waybill-fixture-crate"\nversion = "1.0.0"\nedition = "2021"\n' > "$WORK/lost/crate/Cargo.toml"
printf 'version = 3\n\n[[package]]\nname = "waybill-fixture-crate"\nversion = "1.0.0"\n' > "$WORK/lost/crate/Cargo.lock"
: > "$WORK/lost/crate/src/lib.rs"
printf '{"name":"waybill-fixture-legacy","version":"1.0.0","dependencies":{"waybill-fixture-old":"1.0.0"}}\n' > "$WORK/lost/legacy/package.json"
printf '{"name":"waybill-fixture-legacy","version":"1.0.0","lockfileVersion":1,"requires":true,"dependencies":{"waybill-fixture-old":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-old/-/waybill-fixture-old-1.0.0.tgz","integrity":"sha512-AAAA"}}}\n' > "$WORK/lost/legacy/package-lock.json"
# The stub closure project and its `nix` (tests/command_passes.rs's helper).
WAYBILL_EMIT_DIR="$WORK/closure" cargo nextest run -p waybill --test command_passes -E 'test(/emit_closure_tree/)' --run-ignored only --color never >/dev/null 2>&1
[ -x "$WORK/closure/bin/nix" ] || { echo "the closure tree was not emitted"; exit 2; }

run() { # name bin args...
  local name=$1 bin=$2; shift 2
  local out="$WORK/out-$name-$(basename "$bin")" home="$WORK/home"
  rm -rf "$out"; mkdir -p "$out" "$home"
  # `--output-dir` is read only with `--split`; otherwise one named file.
  local dest=(--output "$out/waybill.cdx.json")
  case " $* " in *" --split "*) dest=(--output-dir "$out") ;; esac
  local st
  HOME="$home" NO_COLOR=1 WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z \
    WAYBILL_NIXPKGS_CACHE="$WORK/closure/cache" WAYBILL_HACKAGE_URL=http://127.0.0.1:9 \
    PATH="$WORK/closure/bin:/usr/bin:/bin" "$bin" "$@" "${dest[@]}" >/dev/null 2>"$out.stderr"
  st=$?
  {
    echo "status $st"
    grep -vE ' (INFO|WARN|DEBUG|ERROR) ' "$out.stderr" | grep -v '^\s*$' | sed "s#$WORK#<work>#g"
    echo "files:"; (cd "$out" && find . -type f | sort)
  } > "$WORK/$name.$(basename "$bin").txt"
}

CASES=(
  "root-cpe-no-subject|--offline sbom scan --path $WORK/dpkg --no-deep-hash --root-cpe $CPE"
  "root-cpe-named|--offline sbom scan --path $WORK/dpkg --no-deep-hash --root-name waybill-fixture-x --root-version 1 --root-cpe $CPE"
  "verdict-strict|sbom scan --path $WORK/closure/project --no-deep-hash --no-deps-dev --no-clearly-defined --root-name waybill-fixture-root --root-version 1 --nix-closure --nix-closure-require-root-contents"
  "verdict-lenient|sbom scan --path $WORK/closure/project --no-deep-hash --no-deps-dev --no-clearly-defined --root-name waybill-fixture-root --root-version 1 --nix-closure"
  "lost-reader-split|--offline sbom scan --path $WORK/lost --no-deep-hash --split --fail-on-lost-reader"
)
fail=0
for c in "${CASES[@]}"; do
  name=${c%%|*}; read -r -a args <<< "${c#*|}"
  for b in "${BINS[@]}"; do run "$name" "$b" "${args[@]}"; done
  if cmp -s "$WORK/$name.waybill-base-1719.txt" "$WORK/$name.waybill-after-1719.txt"; then
    echo "== $name: identical"
  else
    echo "== $name: DIFFERENT"; fail=1
    diff "$WORK/$name.waybill-base-1719.txt" "$WORK/$name.waybill-after-1719.txt"
  fi
  sed 's/^/   /' "$WORK/$name.waybill-after-1719.txt" | grep -E "^   (status|Error)|files:|\.json" | head -8
done
exit $fail
