#!/usr/bin/env bash
# Spec 1720 T017 (SC-003): the base and branch release binaries on the eight
# scan-ending sites and their control. Compared: the stderr lines that are
# not log lines (the error, its `Caused by:` chain, `warning:` lines), the
# exit status, and the files written; for the control, also the documents.
# Log lines carry timestamps; tests/pre_join_passes.rs compares them.
#
#   bash specs/1720-pre-join-pass-hooks/measurements/scan_ending.sh
set -u
cd "$(dirname "$0")/../../.."
BINS=(target/release/waybill-base-1720 target/release/waybill-after-1720)
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
mkdir -p "$W/t/src" "$W/in"
printf '[package]\nname = "waybill-fixture-app"\nversion = "1.0.0"\nedition = "2021"\n' > "$W/t/Cargo.toml"
printf 'version = 3\n\n[[package]]\nname = "waybill-fixture-app"\nversion = "1.0.0"\n' > "$W/t/Cargo.lock"
: > "$W/t/src/lib.rs"
printf '{"bomFormat":"CycloneDX","specVersion":"1.6","components":[{"bom-ref":"a","type":"library","name":"waybill-fixture-x","version":"1","purl":"pkg:generic/waybill-fixture-x@1"}],"dependencies":[{"ref":"a","dependsOn":["pkg:generic/waybill-fixture-ghost@9"]}]}' > "$W/in/dangling.cdx.json"
printf '{"bomFormat":"CycloneDX","specVersion":"1.6","services":[{"bom-ref":"waybill-fixture-svc","name":"waybill-fixture-service"}]}' > "$W/in/supplement.cdx.json"
printf '{"metadata_comment":"waybill-fixture metadata comment"}' > "$W/in/metadata.json"
SRC=waybill-cli/tests/fixtures/pkg_alias_binding/source-baz.cdx.json
A=pkg:generic/waybill-fixture-a@1

run() { # name bin args...
  local name=$1 bin=$2; shift 2
  local out="$W/out-$name-$(basename "$bin")" home="$W/home-$(basename "$bin")"
  rm -rf "$out" "$home"; mkdir -p "$out" "$home"
  local st
  HOME="$home" NO_COLOR=1 WAYBILL_FIXED_TIMESTAMP=2026-01-01T00:00:00Z \
    "$bin" --offline sbom scan --path "$W/t" --no-deep-hash --no-deps-dev --no-clearly-defined \
    --output "$out/waybill.cdx.json" "$@" >/dev/null 2>"$out.stderr"
  st=$?
  {
    echo "status $st"
    grep -vE ' (INFO|WARN|DEBUG|ERROR) ' "$out.stderr" | grep -v '^\s*$' | sed "s#$W#<work>#g"
    echo "files:"; (cd "$out" && find . -type f | sort)
    if [ -f "$out/waybill.cdx.json" ]; then
      # serialNumber is random per scan (spec 1708); everything else is compared.
      python3 -I -B -c 'import json,sys; d=json.load(open(sys.argv[1])); d.pop("serialNumber",None); print(json.dumps(d,sort_keys=True))' "$out/waybill.cdx.json" | sed "s#$W#<work>#g"
    fi
  } > "$W/$name.$(basename "$bin").txt"
}

CASES=(
  "pkg-alias-conflict|--pkg-alias $A=pkg:cargo/waybill-fixture-b@1 --pkg-alias $A=pkg:cargo/waybill-fixture-c@1"
  "bind-to-source-missing|--bind-to-source $W/in/none.cdx.json"
  "annotator-interleaving|--annotator Tool:A --annotation-comment x --annotator Tool:B"
  "metadata-file-missing|--metadata-file $W/in/none.json"
  "metadata-merge-error|--creator Bot:rogue"
  "supplement-missing|--supplement-cdx $W/in/none.cdx.json"
  "supplement-merge-error|--supplement-cdx $W/in/dangling.cdx.json"
  "nix-eval-system-bad|--nix-eval --nix-eval-system bogus"
  "control|--supplement-cdx $W/in/supplement.cdx.json --bind-to-source $SRC --pkg-alias $A=pkg:cargo/waybill-fixture-b@1 --creator Organization:waybill-fixture-org-a --creator Organization:waybill-fixture-org-b --metadata-file $W/in/metadata.json --scan-target-name waybill-fixture-target --root-name waybill-fixture-root --root-version 1 --conclude-licenses --project-discovery=root-only --tier source-only"
)
fail=0
for c in "${CASES[@]}"; do
  name=${c%%|*}; read -r -a args <<< "${c#*|}"
  for b in "${BINS[@]}"; do run "$name" "$b" "${args[@]}"; done
  if cmp -s "$W/$name.waybill-base-1720.txt" "$W/$name.waybill-after-1720.txt"; then
    echo "same      $name: $(head -1 "$W/$name.waybill-base-1720.txt"), $(grep -c . "$W/$name.waybill-base-1720.txt") lines"
  else
    echo "DIFFERENT $name"; diff "$W/$name.waybill-base-1720.txt" "$W/$name.waybill-after-1720.txt" | head -20
    fail=1
  fi
done
echo "--- one site in full (base):"; cat "$W/supplement-merge-error.waybill-base-1720.txt"
exit $fail
