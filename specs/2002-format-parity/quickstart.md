# Quickstart: spec 2002

    specs/2002-format-parity/measurements/probe.sh target/debug/waybill "$(mktemp -d)"
    cargo nextest run -p waybill --test it -E 'test(/^format_parity::/)'
