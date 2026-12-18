#!/usr/bin/env python3
"""Spec 1979 (#2044): what an online lookup adds to each component's declared
licences, against the same tree scanned offline.

    licence_classes.py <offline.cdx.json> <online.cdx.json> [--examples N]

Run with `python3 -I -B`. For each component (by purl, nested components and
the subject included), O = the offline document's licences, N = the online
one's. Each licence in N but not in O (as written) is one of:
  doubled      equal in meaning to one in O (same operators over the same
               operands, brackets and the order within one operator ignored)
  differs      O has licences, none equal in meaning to this one
  fill         O has none
Expressions are compared with a small structural SPDX parser written for this
measurement; the implementation uses the spdx crate.
"""
import json
import re
import sys
from collections import Counter

TOK = re.compile(r"\s*(\(|\)|[^\s()]+)")


def parse(text):
    """Structural key: ('OR'|'AND', frozenset(children)) or ('ID', id).
    Returns None when the text is not an expression of identifiers."""
    toks = [t for t in TOK.findall(text) if t]
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else None

    def take():
        nonlocal pos
        t = toks[pos]
        pos += 1
        return t

    def atom():
        t = peek()
        if t is None:
            raise ValueError
        if t == "(":
            take()
            e = disj()
            if take() != ")":
                raise ValueError
            return e
        if t in (")", "AND", "OR", "WITH", "and", "or"):
            raise ValueError
        take()
        ident = t
        if peek() in ("WITH", "with"):
            take()
            ident = f"{ident} WITH {take()}"
        return ("ID", ident)

    def chain(sub, op):
        parts = [sub()]
        while peek() is not None and peek().upper() == op:
            take()
            parts.append(sub())
        if len(parts) == 1:
            return parts[0]
        flat = []
        for p in parts:
            flat.extend(p[1] if p[0] == op else [p])
        return (op, frozenset(flat))

    def conj():
        return chain(atom, "AND")

    def disj():
        return chain(conj, "OR")

    try:
        e = disj()
        if pos != len(toks):
            return None
        return e
    except (ValueError, IndexError):
        return None


def licences(c):
    out = []
    for l in c.get("licenses") or []:
        if "expression" in l:
            out.append(l["expression"])
        elif "license" in l:
            lic = l["license"]
            out.append(lic.get("id") or lic.get("name") or "")
    return [x for x in out if x]


def components(doc):
    def walk(cs):
        for c in cs or []:
            yield c
            yield from walk(c.get("components"))
    mc = doc.get("metadata", {}).get("component")
    return ([mc] if mc else []) + list(walk(doc.get("components")))


def main():
    off, on = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
    n_ex = int(sys.argv[sys.argv.index("--examples") + 1]) if "--examples" in sys.argv else 3
    offl = {c.get("purl"): licences(c) for c in components(off) if c.get("purl")}
    counts, examples, comps = Counter(), {}, Counter()
    for c in components(on):
        p = c.get("purl")
        if not p:
            continue
        o, n = offl.get(p, []), licences(c)
        okeys = [parse(x) for x in o]
        seen = set()
        for x in n:
            if x in o:
                continue
            k = parse(x)
            if not o:
                cls = "fill"
            elif k is not None and k in okeys:
                cls = "doubled"
            else:
                cls = "differs"
            counts[cls] += 1
            if cls not in seen:
                comps[cls] += 1
                seen.add(cls)
            examples.setdefault(cls, [])
            if len(examples[cls]) < n_ex:
                examples[cls].append(f"{p}: offline {o} + lookup {x!r}")
    print(json.dumps({"licences": dict(counts), "components": dict(comps)}, sort_keys=True))
    for cls in sorted(examples):
        for e in examples[cls]:
            print(f"  {cls}: {e}")


if __name__ == "__main__":
    main()
