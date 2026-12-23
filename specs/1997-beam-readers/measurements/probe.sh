#!/usr/bin/env bash
# Spec 1997 probe: Erlang and Elixir readers. Builds each tree under OUT/trees,
# scans it offline (CycloneDX) with an empty HOME, prints the rows the spec
# cites.   probe.sh WAYBILL OUT
# Lockfile shapes are the tools' own: rebar3 3.27.1 locks the default
# profile only (measured); mix.lock lists each package's dependencies
# (Phoenix's committed mix.lock).
set -u
WB=$1; OUT=$2; T=$OUT/trees; mkdir -p "$T"
w() { mkdir -p "$(dirname "$T/$1")"; printf '%s' "$2" > "$T/$1"; }
app() { printf '{application, %s, [{vsn, "1.0.0"}, {applications, [kernel, stdlib]}]}.\n' "$1"; }
# #1873: an umbrella of two applications.
w erl-umbrella/rebar.config '{deps, []}.
'
for a in one two; do w erl-umbrella/apps/$a/rebar.config '{deps, []}.
'; w erl-umbrella/apps/$a/src/waybill_fixture_$a.app.src "$(app waybill_fixture_$a)"; done
# #1299 (reframed): a test-profile dependency beside a lock rebar3 wrote.
for t in rebar-profile rebar-nolock; do
  w $t/rebar.config '{deps, [{waybill_fixture_runtime, "1.5.0"}]}.
{profiles, [{test, [{deps, [{waybill_fixture_testdep, "0.9.2"}]}]}]}.
'
  w $t/src/waybill_fixture_app.app.src "$(app waybill_fixture_app)"
done
w rebar-profile/rebar.lock '{"1.2.0",
[{<<"waybill_fixture_runtime">>,{pkg,<<"waybill_fixture_runtime">>,<<"1.5.0">>},0}]}.
'
# #1298: mix.lock entries listing their dependencies.
H='0000000000000000000000000000000000000000000000000000000000000000'
w mix-edges/mix.exs 'defmodule WaybillFixtureApp.MixProject do
  use Mix.Project
  def project do
    [app: :waybill_fixture_app, version: "1.0.0", deps: deps()]
  end
  defp deps do
    [
      {:waybill_fixture_web, "~> 1.0"},
      {:waybill_fixture_lint, "~> 2.0", only: [:dev, :test], runtime: false}
    ]
  end
end
'
w mix-edges/mix.lock "%{
  \"waybill_fixture_json\": {:hex, :waybill_fixture_json, \"1.4.0\", \"$H\", [:mix], [], \"hexpm\", \"$H\"},
  \"waybill_fixture_lint\": {:hex, :waybill_fixture_lint, \"2.0.0\", \"$H\", [:mix], [{:waybill_fixture_lint_core, \"~> 3.0\", [hex: :waybill_fixture_lint_core, repo: \"hexpm\", optional: false]}], \"hexpm\", \"$H\"},
  \"waybill_fixture_lint_core\": {:hex, :waybill_fixture_lint_core, \"3.0.0\", \"$H\", [:mix], [], \"hexpm\", \"$H\"},
  \"waybill_fixture_plug\": {:hex, :waybill_fixture_plug, \"1.2.0\", \"$H\", [:mix], [], \"hexpm\", \"$H\"},
  \"waybill_fixture_web\": {:hex, :waybill_fixture_web, \"1.0.0\", \"$H\", [:mix], [{:waybill_fixture_plug, \"~> 1.0\", [hex: :waybill_fixture_plug, repo: \"hexpm\", optional: false]}, {:waybill_fixture_json, \"~> 1.0\", [hex: :waybill_fixture_json, repo: \"hexpm\", optional: true]}], \"hexpm\", \"$H\"},
}
"
for d in "$T"/*/; do
  t=$(basename "$d"); mkdir -p "$OUT/$t.home"
  env HOME="$OUT/$t.home" "$WB" --offline sbom scan --path "$d" --no-deep-hash --format cyclonedx-json \
    --output "cyclonedx-json=$OUT/$t.cdx.json" > /dev/null 2> "$OUT/$t.err"
  c=$OUT/$t.cdx.json; echo "== $t"
  jq -r '..|objects|select(.purl? and (.purl|startswith("pkg:hex/")))|"  \(.purl) scope=\(.scope // "required") member=\([.properties[]?|select(.name=="waybill:workspace-member")|.value]|join(","))"' "$c" | sort -u
  jq -r '.dependencies[]?|select((.dependsOn//[])|length>0)|select(.ref|startswith("pkg:hex/"))|"  edge \(.ref) -> \(.dependsOn|join(", "))"' "$c" | sort
  echo "  C104=$(jq -r '[.metadata.properties[]?|select(.name=="waybill:graph-completeness")|.value][0] // "-"' "$c")  workspaces-detected=$(jq -r '[.metadata.properties[]?|select(.name=="waybill:workspaces-detected")|.value][0] // "-"' "$c")"
done
