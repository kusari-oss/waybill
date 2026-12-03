# Spec 1681 FR-001(a, b, d): SDK census joined with waybill's output

Date: 2026-12-03 (UTC). Inputs:
- census: `census-linkage` run 47019031051 (fixture commit b15d51a), SDK tarball sha256 efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a, linkage.json sha256 a4fbda18d6aabfd3669c5c40f520b62cc2eb33fc136c080ed3f3ee0ab485ede2
- waybill output: `measure-full` run 47001054898, waybill main f7c7c35, branch.cdx.json sha256 ef7be0d78ad97e63b219e70c4eff0e0d37e87501c524141f11adf9eb9ef1fc15

Census summary (from the run):
- symlinks: 302 by case {'in-root-dir': 6, 'in-root-elf': 274, 'in-root-file': 22}
- regular ELF files: 1708; with RUNPATH 1227, with RPATH 5
- (ELF, NEEDED) pairs: 8805 by first route {'none': 6772, 'runpath/elf': 551, 'standard/elf': 1482}

```
## (a) Symlinks: components today, by case

- in-root-dir: 6 links, 0 of them an occurrence of a component
- in-root-elf: 274 links, 274 of them an occurrence of a component
- in-root-file: 22 links, 0 of them an occurrence of a component
- in-root-elf chain lengths: {1: 173, 2: 101}
- file components existing only through link paths: 265, by the first link's case {'in-root-elf': 265}
- file hashes on more than one component: 180, extra components 302
- extra components by cause: reached only through links 265, same bytes at another regular path 37

## (b) Linkage-named components: does the soname resolve in the tree?

- linkage-named components: 49
  - all needing binaries resolve, via runpath/rpath: 17
  - all needing binaries resolve, via standard: 8
  - none needing binaries resolve, via -: 12
  - some needing binaries resolve, via runpath/rpath: 12
- (needing binary, soname) pairs by first route: {'none': 6695, 'runpath': 438, 'standard': 1067}

## (d) Filename versions against other evidence (heuristic)

- unversioned file components with an x.y filename version: 123
  - agrees: 18
  - disagrees: 12
  - no other evidence: 83
  - prefix-agrees: 10
  - e.g. libLLVM.so.23.0git vs ['23.0.0git']
  - e.g. libMIOpen.so.1.0 vs ['3.5.2']
  - e.g. libMLIR.so.23.0git vs ['23.0.0git']
  - e.g. libamd_smi.so.26.5.0 vs ['26.5.0.99999']
  - e.g. libclang.so.23.0.0git vs ['23.0.0git']
  - e.g. libclang.so.23.0git vs ['23.0.0git']
  - e.g. libfftw3.so.3.6.9 vs ['3.3.9']
  - e.g. libfftw3f.so.3.6.9 vs ['3.3.9']
  - e.g. libhipblas.so.3.5 vs ['3.5.0']
  - e.g. libhipblaslt.so.1.4 vs ['1.4.0']
  - e.g. libhipfft.so.0.1 vs ['1.0.24']
  - e.g. libhiprand.so.1.1 vs ['3.3.0']
  - e.g. libhipsolver.so.1.2 vs ['3.5.0']
  - e.g. libhipsparselt.so.0.2 vs ['0.2.9']
  - e.g. librccl.so.1.0 vs ['2.29.7']
```
