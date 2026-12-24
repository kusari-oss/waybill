# Quickstart: spec 2001

    specs/2001-one-subject/measurements/probe.sh target/debug/waybill "$(mktemp -d)"
    cargo nextest run -p waybill --test it -E 'test(/^one_subject::/)'
