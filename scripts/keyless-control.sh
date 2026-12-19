#!/usr/bin/env bash
# Spec 1980 — the keyless conformance lane's control.
#
#   keyless-control.sh FULCIO_URL REKOR_URL WORKDIR CERT_IDENTITY CERT_ISSUER
#
# Runs after a failed keyless suite. Signs and verifies a small file with
# the runner's own credential, against the same services the suite used,
# without waybill. If this fails too, the suite's failure says nothing
# about waybill (could-not-run). If it passes, waybill is the remaining
# explanation. Only waybill differs between the suite and the control
# (research R5), which is also what makes a rehearsal work: dispatch
# inputs that point the suite at a dead Fulcio point this at it too.
#
# Four parts, each judged by exit status alone:
#   trust-root  sigstore --staging plumbing update-trust-root
#   config      jq: staging's trusted root; signing with one CA (FULCIO_URL),
#               one Rekor v1 log (REKOR_URL), no TSA, as waybill signs
#   sign        sigstore --trust-config <config> sign (ambient credential)
#   verify      sigstore --staging verify identity --offline
#
# Exit 0 when all four pass. Otherwise print `part=<name>` on stdout (for
# $GITHUB_OUTPUT) and exit 1. Diagnostics go to stderr.
#
# Needs `sigstore` (pinned 4.2.0 in the workflow) and `jq` on PATH.
# Contract: specs/1980-keyless-failure-attribution/contracts/attribution.md

set -u

if [ $# -ne 5 ]; then
  echo "usage: $0 FULCIO_URL REKOR_URL WORKDIR CERT_IDENTITY CERT_ISSUER" >&2
  exit 2
fi
fulcio=$1
rekor=$2
work=$3
identity=$4
issuer=$5

fail() {
  echo "control: part $1 failed" >&2
  echo "part=$1"
  exit 1
}

mkdir -p "$work" || fail trust-root
export XDG_CACHE_HOME="$work/cache"
export XDG_DATA_HOME="$work/data"

sigstore --staging plumbing update-trust-root >&2 || fail trust-root

targets="$XDG_CACHE_HOME/sigstore-python/tuf/https%3A%2F%2Ftuf-repo-cdn.sigstage.dev"
config="$work/config.json"
jq -n \
  --slurpfile root "$targets/trusted_root.json" \
  --slurpfile sc "$targets/signing_config.v0.2.json" \
  --arg fulcio "$fulcio" --arg rekor "$rekor" '
  { mediaType: "application/vnd.dev.sigstore.clienttrustconfig.v0.1+json",
    trustedRoot: $root[0],
    signingConfig: ($sc[0]
      | .caUrls = [.caUrls[0] | .url = $fulcio]
      | .rekorTlogUrls = [.rekorTlogUrls[] | select(.majorApiVersion == 1) | .url = $rekor]
      | .tsaUrls = []) }' > "$config" || fail config
jq -e '(.signingConfig.caUrls | length) == 1 and (.signingConfig.rekorTlogUrls | length) >= 1' \
  "$config" > /dev/null || fail config
echo "services: ca=$fulcio rekor=$rekor (v1) tsa=none" >&2

file="$work/control.txt"
bundle="$work/control.sigstore.json"
echo "waybill-fixture keyless control ${GITHUB_RUN_ID:-local}" > "$file"
sigstore --trust-config "$config" sign --overwrite --bundle "$bundle" "$file" >&2 || fail sign

sigstore --staging verify identity --offline --bundle "$bundle" \
  --cert-identity "$identity" --cert-oidc-issuer "$issuer" "$file" >&2 || fail verify

echo "control: signed and verified against ca=$fulcio rekor=$rekor" >&2
