#!/bin/sh
# Spec 1970: the size of a .gem's decompressed metadata.gz, and its name,
# version and platform, for a few of the largest public gems.
# Usage: sh gem_metadata.sh <empty scratch dir>   (downloads from rubygems.org)
set -eu
cd "$1"
for g in debug-1.11.0 tzinfo-data-1.2025.2 aws-sdk-ec2-1.500.0 mime-types-data-3.2025.0107 rubocop-1.75.2 nokogiri-1.18.8-x86_64-linux-gnu; do
  curl -sfLO "https://rubygems.org/downloads/$g.gem"
  printf '%s\t%s bytes\t%s\n' "$g" "$(tar -xOf "$g.gem" metadata.gz | gunzip | wc -c | tr -d ' ')" \
    "$(tar -xOf "$g.gem" metadata.gz | gunzip | grep -E '^(name|platform):' | tr '\n' ' ')"
done
