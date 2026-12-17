#!/usr/bin/env bash
# Spec 1973: fetch the flake.lock files R1 and R5 measured, at their pinned
# commits, into <dir> (default: ./locks). Public repositories; read-only.
set -euo pipefail
out=${1:-locks}
mkdir -p "$out"
fetch() { # repo rev path name
  gh api "repos/$1/contents/$3?ref=$2" --jq .content | base64 -d > "$out/$4"
  printf '%s\t%s bytes\n' "$4" "$(wc -c < "$out/$4" | tr -d ' ')"
}
fetch chipsalliance/caliptra-sw 8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7 flake.lock caliptra.flake.lock
fetch chipsalliance/caliptra-sw 8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7 ci-tools/fpga-boss/flake.lock caliptra-fpga-boss.flake.lock
fetch chipsalliance/caliptra-sw 8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7 ci-tools/github-runner/flake.lock caliptra-github-runner.flake.lock
fetch chipsalliance/caliptra-sw 8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7 ci-tools/host-runner/flake.lock caliptra-host-runner.flake.lock
fetch MercuryTechnologies/slacklinker 72af26a71622bcf1eb4b84d017677be711c6fc7b flake.lock nix-closure-slacklinker.flake.lock
fetch MercuryTechnologies/slack-web 7b46273d3723ba37da26e4c4f7a3c5575ae9e837 flake.lock nix-closure-slack-web.flake.lock
fetch MercuryTechnologies/openai 8a357137b9d3f1727b1dbb6ea3574e7b1b0fb4b7 flake.lock nix-closure-openai.flake.lock
fetch MercuryTechnologies/moat d06905558ba68b49b17f36c875e97f7234a9c19b flake.lock nix-closure-moat.flake.lock
fetch kusari-sandbox/waybill-fixture-nix-shellcheck dc4e4509686df76a2e060a019097e2b7a8167073 flake.lock nix-closure-shellcheck.flake.lock
fetch haskell/security-advisories 4dc0b9b921bd71688388b1cd8486c26fde568b76 flake.lock haskell-security-advisories.flake.lock
fetch haskell/haskell-language-server 1b4b3c6bdd2bf8d1e1182e2e770f5dea9198db80 flake.lock haskell-language-server.flake.lock
