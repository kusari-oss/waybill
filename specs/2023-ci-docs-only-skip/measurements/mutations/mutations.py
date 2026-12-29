# Spec 2023: the classifier and ci.yml wiring, against waybill-cli/tests/changed_code.rs.
C = "scripts/changed-code.sh"
W = ".github/workflows/ci.yml"
T = ["-p", "waybill", "--test", "it", "-E", "test(/^changed_code::/)"]
M = [
    ("rs-is-docs: a source file counts as docs", C, r"grep -vE '^(docs|specs)/|\.md$' <<<", r"grep -vE '^(docs|specs)/|\.md$|\.rs$' <<<", T),
    ("crate-md: a fixture's Markdown counts as docs", C, "grep -E '^(waybill-cli|waybill-ebpf|xtask|examples|tests)/.*\\.md$' <<< \"$paths\" || true; }", "true; }", T),
    ("empty: no paths reads as docs only", C, 'if [ "$total" -eq 0 ] || [ "$code" -gt 0 ]', 'if [ "$code" -gt 0 ]', T),
    ("windows-ungated: Windows runs on docs only", W, "    name: Lint + test (windows-latest)\n    needs: changes\n", "    name: Lint + test (windows-latest)\n    needs: [changes]\n", T),
    ("output: the job output is not wired", W, "      code: ${{ steps.code.outputs.code }}\n", "      code: ${{ steps.files.outputs.code }}\n", T),
    ("push: the classifier runs on push too", W, "        id: code\n        if: github.event_name == 'pull_request'\n", "        id: code\n        if: github.event_name != 'workflow_dispatch'\n", T),
]
