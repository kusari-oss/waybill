import sys
p=sys.argv[1]; s=open(p).read()
a='        match matched.len() {\n            0 if f.submodule.is_some() => cov.submodule += 1,'
assert s.count(a)==1, s.count(a)
s=s.replace(a,'        eprintln!("PROBE1711E {rel} m={} sub={} ho={} tc={} hp={}", matched.len(), f.submodule.is_some(), f.header_only, f.toolchain_only, f.has_paths);\n'+a)
open(p,'w').write(s)
