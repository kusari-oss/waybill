"""Spec 2019 probe: classify every file a dpkg package lists, by content then extension.

Usage: python3 -I probe.py <rootfs>. Reads var/lib/dpkg/info/*.list; for each listed path that is a
regular file (not a symlink): ELF (\\x7fELF), PE (MZ), Mach-O magic, or `#!` -> by content; else an
interpreted-code extension -> by extension; else not executable. Prints counts per rule, per package
(top), and the totals for SHA-512 work (bytes read).
"""
import os, sys, collections, pathlib
root = pathlib.Path(sys.argv[1])
INTERP = {'.py','.pyc','.pl','.pm','.sh','.bash','.rb','.js','.mjs','.cjs','.php','.tcl','.lua','.awk','.sed','.ps1'}
MACHO = {b'\xfe\xed\xfa\xce', b'\xfe\xed\xfa\xcf', b'\xce\xfa\xed\xfe', b'\xcf\xfa\xed\xfe', b'\xca\xfe\xba\xbe'}
rule = collections.Counter(); by_pkg = collections.Counter(); bytes_exec = 0; seen = set()
listed = regular = symlink = missing = dirs = 0
for lst in sorted((root / 'var/lib/dpkg/info').glob('*.list')):
    pkg = lst.stem.split(':')[0]
    for line in lst.read_text(errors='replace').splitlines():
        p = line.strip()
        if not p or p == '/.': continue
        listed += 1
        f = root / p.lstrip('/')
        if f.is_symlink(): symlink += 1; continue
        if not f.exists(): missing += 1; continue
        if f.is_dir(): dirs += 1; continue
        if not f.is_file(): continue
        regular += 1
        key = (f.stat().st_dev, f.stat().st_ino)
        if key in seen: rule['hard link already counted'] += 1; continue
        seen.add(key)
        with open(f, 'rb') as fh: head = fh.read(4)
        if head == b'\x7fELF': r = 'content: ELF'
        elif head[:2] == b'MZ': r = 'content: PE'
        elif head in MACHO: r = 'content: Mach-O'
        elif head[:2] == b'#!': r = 'content: #!'
        elif f.suffix in INTERP: r = f'extension: {f.suffix}'
        else: r = None
        if r:
            rule[r] += 1; by_pkg[pkg] += 1; bytes_exec += f.stat().st_size
        else:
            rule['not executable'] += 1
print(f'listed paths {listed}: regular files {regular}, directories {dirs}, symlinks {symlink}, missing {missing}')
for k, v in sorted(rule.items(), key=lambda kv: -kv[1]): print(f'  {v:6}  {k}')
ex = sum(v for k, v in rule.items() if k.startswith(('content', 'extension')))
print(f'executable files: {ex} in {len(by_pkg)} packages; {bytes_exec/1e6:.1f} MB to hash')
print('top packages:', by_pkg.most_common(8))
