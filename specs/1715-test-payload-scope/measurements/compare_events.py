"""Spec 1715 T023 (SC-005): the scan's own decisions against the prediction.

Reads the DEBUG events a scan writes under `waybill::test_scope::naming`
(run with `RUST_LOG=info,waybill::test_scope::naming=debug` and `NO_COLOR=1`)
and compares the `scoped` events (path, namer, arm) with
`predicted-reach.tsv`, file by file. Files the prediction lists but that an
earlier rule already scoped produce no event; they are listed apart.

Usage: python3 -I -B compare_events.py <stderr log> <predicted-reach.tsv> <already-scoped list>
"""
import collections
import re
import sys

FIELD = re.compile(r'(\w+)=("(?:[^"\\]|\\.)*"|\S+)')


def events(log):
    out = []
    for line in open(log, errors="replace"):
        if "waybill::test_scope::naming" not in line:
            continue
        fields = {k: v.strip('"') for k, v in FIELD.findall(line.split("waybill::test_scope::naming", 1)[1])}
        out.append(fields)
    return out


def main(log, predicted_tsv, already_txt):
    ev = events(log)
    kinds = collections.Counter(e.get("event") for e in ev)
    print("events:", dict(sorted(kinds.items())))
    scoped = {e["path"]: e for e in ev if e.get("event") == "scoped" and e.get("rule") == "named-by-test"}
    predicted = {}
    for line in open(predicted_tsv):
        path, arm, by = line.rstrip("\n").split("\t")
        predicted[path] = (arm, by)
    already = {l.strip() for l in open(already_txt) if l.strip()}
    missing = sorted(p for p in predicted if p not in scoped and p not in already)
    extra = sorted(p for p in scoped if p not in predicted)
    arm_diff = sorted(p for p in scoped if p in predicted and scoped[p].get("arm") != predicted[p][0])
    by_diff = sorted(p for p in scoped if p in predicted and scoped[p].get("by") != predicted[p][1])
    print(f"named-by-test events: {len(scoped)}; predicted {len(predicted)} of which {len(already & set(predicted))} already scoped")
    print(f"predicted but not scoped: {len(missing)}")
    for p in missing:
        print("   ", p)
    print(f"scoped but not predicted: {len(extra)}")
    for p in extra:
        print("   ", p)
    print(f"arm differs: {len(arm_diff)}")
    for p in arm_diff:
        print("   ", p, scoped[p].get("arm"), "vs", predicted[p][0])
    print(f"namer differs (both name the file; the model kept another): {len(by_diff)}")
    for p in by_diff:
        print("   ", p, scoped[p].get("by"), "vs", predicted[p][1])
    held = [e for e in ev if e.get("event") == "held"]
    print(f"held: {len(held)}")
    for e in held:
        print("   ", e.get("path"), "by", e.get("by"), e.get("evidence"))
    return 1 if missing or extra or arm_diff else 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:4]))
