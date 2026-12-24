# Quickstart: spec 2000

    specs/2000-root-and-subject/measurements/probe.sh target/debug/waybill "$(mktemp -d)"
    cargo nextest run -p waybill --test it -E 'test(/^root_and_subject::/)'

Expected: `archive-two` 2 orphans; the nested LCP tree rooted at its Go module; a submodule project never the subject.
