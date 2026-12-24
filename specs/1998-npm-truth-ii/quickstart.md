# Quickstart: spec 1998

    specs/1998-npm-truth-ii/measurements/probe.sh target/debug/waybill "$(mktemp -d)"

Expected: `two-locks` C255 `lockfile-not-read` naming `yarn.lock`, C104 `partial`; `standalone` reason `standalone project; …`; `alias` `pkg:npm/waybill-fixture-y@1.0.0`.
