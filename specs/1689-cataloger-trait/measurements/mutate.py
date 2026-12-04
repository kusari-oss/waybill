"""Spec 1689 mutations. Each: back up, mutate one place, run the named
tests, record the result, restore with cp, confirm with cmp."""
import subprocess, shutil, sys, filecmp, os
R=os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))+"/"
PDB=R+"waybill-cli/src/scan_fs/package_db/"
CAT=R+"waybill-cli/src/scan_fs/catalog/"
TAKE="out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::%s));"
M=[
("M1 swap two catalogers in BUILTIN_CATALOGERS", CAT+"builtin.rs",
 "    &erlang::ErlangCataloger,\n    &scala::ScalaCataloger,\n", "    &scala::ScalaCataloger,\n    &erlang::ErlangCataloger,\n", ["the_builtin_list_is_in_the_old_finalize_order"]),
("M2 a cataloger error stops the dispatcher", CAT+"dispatch.rs",
 '''                    "cataloger failed; its results are not in the document",
                );
''','''                    "cataloger failed; its results are not in the document",
                );
                return CatalogOutputs::default();
''', ["catalog::dispatch", "catalog_tests"]),
("M3 a failed cataloger keeps an output", CAT+"dispatch.rs",
 '''                    "cataloger failed; its results are not in the document",
                );
''','''                    "cataloger failed; its results are not in the document",
                );
                outputs.push((id, CatalogOutput::default()));
''', ["catalog::dispatch"]),
("M4 the context's include_dev does not reach dart", PDB+"dart.rs",
 "finalize(extract_paths(registration), ctx.root, ctx.include_dev)", "finalize(extract_paths(registration), ctx.root, false)", ["catalog_tests"]),
("M5 unpinned entries are not appended", PDB+"mod.rs",
 "    out.extend(catalog_rest.entries);\n", "", ["catalog_tests"]),
("M6 cataloger claims are not merged", PDB+"mod.rs",
 "    claimed.extend(catalog_claims.paths);\n", "", ["catalog_tests"]),
("M7 a built-in cataloger returns an error", PDB+"erlang.rs",
 "        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(finalize(extract_paths(registration), ctx.include_dev, ctx.exclude_set)))",
 "        let _ = (ctx, registration);\n        Err(crate::scan_fs::catalog::CatalogError::new(\"waybill-fixture\"))", ["--test", "cataloger_reachability"]),
("M8 two pinned splices swapped (composer, dart)", PDB+"mod.rs", None, None, ["catalog_tests"]),
("M9 a direct call around the trait (T038)", PDB+"erlang.rs",
 "\nfn finalize(\n", "\npub(crate) fn finalize(\n", ["--test", "cataloger_reachability"]),
("M10 a duplicate identifier is not rejected", PDB+"mod.rs",
 "        if !seen.insert(cataloger.id()) {", "        if !seen.insert(cataloger.id()) && false {", ["catalog_tests"]),
]
out=open(sys.argv[1],"w")
for name,f,old,new,tests in M:
    bak=f+".mutbak"; shutil.copyfile(f,bak)
    t=open(f).read()
    if name.startswith("M8"):
        a,b=TAKE%"COMPOSER",TAKE%"DART"
        assert t.count(a)==1 and t.count(b)==1
        t=t.replace(a,"@@A@@").replace(b,a).replace("@@A@@",b)
    else:
        assert t.count(old)==1,(name,t.count(old)); t=t.replace(old,new)
    extra=None
    if name.startswith("M9"):
        extra=PDB+"mod.rs"; shutil.copyfile(extra,extra+".mutbak")
        m=open(extra).read()
        m+="\n#[allow(dead_code)]\nfn mutation_direct_call() {\n    let _ = erlang::finalize(Default::default(), false, &Default::default());\n}\n"
        open(extra,"w").write(m)
    open(f,"w").write(t)
    cmd=["cargo","nextest","run","-p","waybill","--no-fail-fast","--color","never"]+tests
    r=subprocess.run(cmd,cwd=R,capture_output=True,text=True)
    lines=(r.stdout+r.stderr).splitlines()
    fails=sorted({l.split(") ",1)[1].strip() for l in lines if l.strip().startswith("FAIL [") and ") " in l})
    summ=[l.strip() for l in lines if l.strip().startswith("Summary [")]

    out.write(f"== {name}\n   exit={r.returncode} {summ[-1] if summ else ''}\n")
    for x in fails: out.write(f"   FAILED: {x}\n")

    shutil.copyfile(bak,f); assert filecmp.cmp(bak,f,shallow=False); os.remove(bak)
    if extra:
        shutil.copyfile(extra+".mutbak",extra); assert filecmp.cmp(extra+".mutbak",extra,shallow=False); os.remove(extra+".mutbak")
    out.write("   reverted (cp + cmp)\n"); out.flush()
out.write("done\n")
