# The project's verification steps, each one command (docs/development/verify.md).
.PHONY: verify-local verify-pr mutate

# Before a PR: the static checks, the doc-impact report, build base and head,
# the spec's mutations, the gate, the local corpus diff, the fixture and
# quality diffs, the quality bands.
verify-local:
	scripts/verify-local.sh $(BASE)

# On an open PR's head, after verify-local passed on it: one corpus
# regeneration run and one quality run, corpus-regen-matches, the PR's checks,
# then the dry-run review, last.
verify-pr:
	@test -n "$(PR)" || { echo "usage: make verify-pr PR=<number>" >&2; exit 2; }
	scripts/verify-pr.sh $(PR)

# One spec's mutations: make mutate SPEC=<spec dir name> [IDS="H1 H2"]
mutate:
	@test -n "$(SPEC)" || { echo "usage: make mutate SPEC=<spec dir> [IDS=...]" >&2; exit 2; }
	python3 -I scripts/verify/mutate.py specs/$(SPEC)/measurements/mutations target/mutate/$(SPEC) $(IDS)
