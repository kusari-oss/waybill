"""Spec 1693 mutations. Each: back up, mutate one place, run the named
tests, record which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command (a name filter and a
`--test` selector in one command are ANDed and can match nothing). A
mutation for which no test ran, or which does not compile, is an error.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
S = R + "waybill-cli/src/"
BASE = ["--test", "cataloger_inputs"]
M = [
    ("M1 a cataloger listed before its producer is admitted", S + "scan_fs/catalog/inputs.rs",
     "let earlier = catalogers[..position].iter().any(|c| c.id() == input.producer);",
     "let earlier = catalogers.iter().enumerate().any(|(i, c)| i != position && c.id() == input.producer);",
     ["a_consumer_listed_first", "a_cataloger_listed_before", "a_mutual_pair", "a_chain_in_order"]),
    ("M2 a cataloger whose producer is not listed is admitted", S + "scan_fs/catalog/inputs.rs",
     "let earlier = catalogers[..position].iter().any(|c| c.id() == input.producer);",
     "let earlier = catalogers[..position].iter().any(|c| c.id() == input.producer)\n                || !catalogers.iter().any(|c| c.id() == input.producer);",
     ["a_producer_that_is_not_listed"]),
    ("M3 the value does not reach its consumer", S + "scan_fs/catalog/dispatch.rs",
     "peek(&outputs, input.producer, input.fact).map_or(State::NotProduced, State::Present)",
     "peek(&outputs, input.producer, input.fact).map_or(State::NotProduced, |_| State::NotProduced)",
     ["a_consumer_receives", "an_empty_value_is_present", "a_value_produced_without", "--test", "cmake_build_tree"]),
    ("M4 an unavailable input reads as not produced", S + "scan_fs/catalog/dispatch.rs",
     "let state = if lost.contains(&input.producer) {\n                    State::Unavailable",
     "let state = if lost.contains(&input.producer) {\n                    State::NotProduced",
     ["a_lost_producer_leaves", "a_rejected_producer", "a_consumer_that_also_fails"]),
    ("M5 a consumer that ran without an input is not recorded", S + "scan_fs/catalog/dispatch.rs",
     "failures.push(failure(Reason::InputUnavailable, None, Some(producer.as_str())));",
     "let _ = failure(Reason::InputUnavailable, None, Some(producer.as_str()));",
     ["a_lost_producer_leaves", "the_cmake_reader_runs_without", "a_consumer_of_a_failed"]),
    ("M6 the record does not name the producer", S + "scan_fs/catalog/dispatch.rs",
     "failures.push(failure(Reason::InputUnavailable, None, Some(producer.as_str())));",
     "failures.push(failure(Reason::InputUnavailable, None, None));\n            let _ = producer;",
     ["a_lost_producer_leaves", "the_cmake_reader_runs_without", "a_consumer_of_a_failed"]),
    ("M7 running without an input leaves graph completeness partial", S + "generate/graph_completeness/mod.rs",
     "            ecosystems: ecosystems_of(failures, Loss::InputUnavailable),\n        });\n        result.value = GraphCompletenessValue::Unknown;",
     "            ecosystems: ecosystems_of(failures, Loss::InputUnavailable),\n        });\n        result.value = GraphCompletenessValue::Partial;",
     ["s1692_"]),
    ("M8 a cataloger that ran without an input is listed as failed", S + "scan_fs/catalog/failures.rs",
     "            Reason::InputUnavailable => Loss::InputUnavailable,",
     "            Reason::InputUnavailable => Loss::Failure,",
     ["s1692_", "an_unavailable_input_names"]),
    ("M9 an untaken internal fact is listed", S + "scan_fs/catalog/dispatch.rs",
     "rest.facts.extend(o.facts.into_iter().filter_map(|f| f.json.map(|json| (id, f.id, json))));",
     "rest.facts.extend(o.facts.into_iter().map(|f| (id, f.id, f.json.unwrap_or(serde_json::Value::Null))));",
     ["an_untaken_internal_fact", "a_cataloger_listed_before"]),
    ("M10 cmake ignores the submodule directories", S + "scan_fs/package_db/cmake.rs",
     "            Input::Present(dirs) => dirs,\n            Input::NotProduced | Input::Unavailable => &none,",
     "            Input::Present(_) | Input::NotProduced | Input::Unavailable => &none,",
     ["--test", "cmake_build_tree"]),
    ("M11 a value produced without an input does not mark its consumer", S + "scan_fs/catalog/dispatch.rs",
     "let produced_without = lost.contains(&input.producer) || degraded.contains(&input.producer);",
     "let produced_without = lost.contains(&input.producer);",
     ["a_value_produced_without"]),
    ("M12 a consumer that failed is not lost to its own consumers", S + "scan_fs/catalog/dispatch.rs",
     "                failures.push(failure(error.reason(), file, None));\n                lost.insert(id);",
     "                failures.push(failure(error.reason(), file, None));",
     ["a_consumer_that_also_fails", "a_lost_producer_leaves"]),
    ("M13 running without an input does not lower the ecosystem", S + "generate/cyclonedx/compositions.rs",
     "            ReasonCode::CatalogerFailed { ecosystems, .. }\n            // Spec 1693: so is a cataloger that ran without an input.\n            | ReasonCode::CatalogerInputUnavailable { ecosystems, .. } => s.failed.extend(ecosystems.iter().cloned()),",
     "            ReasonCode::CatalogerFailed { ecosystems, .. } => s.failed.extend(ecosystems.iter().cloned()),\n            ReasonCode::CatalogerInputUnavailable { .. } => {}",
     ["s1692_", "compositions"]),
    ("M14 a rejected cataloger is not recorded", S + "scan_fs/package_db/mod.rs",
     "    catalog.add_failures(rejected);\n",
     "    drop(rejected);\n",
     ["a_cataloger_listed_before"]),
    ("M15 read_all does not take cmake's fetch accounting", S + "scan_fs/package_db/mod.rs",
     "let mut cmake_fetches = shared_pilot.catalog.resolve(&cmake::FETCHES).unwrap_or_default();",
     "let mut cmake_fetches = cmake::FetchCoverage::default();",
     ["the_cmake_reader_runs_without"] + BASE),
    ("M16 read_all does not take the install records", S + "scan_fs/package_db/mod.rs",
     "let installed_lib_records = shared_pilot.catalog.resolve(&installed_lib::RECORDS).unwrap_or_default();",
     "let installed_lib_records = installed_lib::Phase1::default();",
     BASE),
    ("M17 read_all does not take the submodule directories", S + "scan_fs/package_db/mod.rs",
     "diagnostics.git_submodule_dirs = shared_pilot.catalog.resolve(&git_submodule::DIRS).unwrap_or_default();",
     "diagnostics.git_submodule_dirs = git_submodule::SubmoduleDirs::new();",
     BASE + ["--test", "requirements_owner", "--test", "declared_requirements", "--test", "cmake_project_components", "--test", "scan_cmake_tree_finds"]),
    ("M18 read_all does not take the submodule coverage", S + "scan_fs/package_db/mod.rs",
     "diagnostics.git_submodule_coverage = shared_pilot.catalog.resolve(&git_submodule::COVERAGE);",
     "diagnostics.git_submodule_coverage = None;",
     BASE),
    ("M19 cmake returns no declared-download fact", S + "scan_fs/package_db/cmake.rs",
     "            Some(wire) => output.with_fact(&super::cmake_download::DECLARED_DOWNLOADS, wire),",
     "            Some(_) => output,",
     BASE),
    ("M20 the row does not carry the input field", S + "scan_fs/catalog/failures.rs",
     "            if let Some(input) = f.input {\n                record.insert(\"input\".to_string(), input.into());\n            }",
     "            let _ = f.input;",
     ["an_unavailable_input_names", "s1692_"]),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    assert t.count(old) == 1, (name, t.count(old))
    open(f, "w").write(t.replace(old, new))
    names = [x for i, x in enumerate(tests) if x != "--test" and (i == 0 or tests[i - 1] != "--test")]
    files = [tests[i + 1] for i, x in enumerate(tests) if x == "--test"]
    base = ["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never"]
    runs = [base + ["--bins", n] for n in names] + [base + ["--test", x] for x in files]
    lines = []
    for cmd in runs:
        r = subprocess.run(cmd, cwd=R, capture_output=True, text=True)
        lines += (r.stdout + r.stderr).splitlines()
    built = not any(l.startswith("error: could not compile") for l in lines)
    ran = sum(int(l.split("]")[1].split()[0]) for l in lines if l.strip().startswith("Summary ["))
    fails = sorted({l.split(") ", 1)[1].strip() for l in lines if l.strip().startswith("FAIL [") and ") " in l})
    summ = [l.strip() for l in lines if l.strip().startswith("Summary [")]
    shutil.copyfile(bak, f)
    assert filecmp.cmp(bak, f, shallow=False)
    os.remove(bak)
    assert built, f"{name}: the mutation does not compile"
    assert ran > 0, f"{name}: no test ran"
    assert len(summ) == len(runs), f"{name}: {len(runs)} commands, {len(summ)} summaries"
    out.write(f"== {name}\n   tests run={ran}; {' | '.join(summ)}\n")
    for x in fails:
        out.write(f"   FAILED: {x}\n")
    if not fails:
        out.write("   SURVIVED\n")
    out.write("   reverted (cp + cmp)\n")
    out.flush()
out.write("done\n")
