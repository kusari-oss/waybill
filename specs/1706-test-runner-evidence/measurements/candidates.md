# T004/T005: the candidate census

Stage `candidates` of `census-1706.yml`. The file indexes searched are Ubuntu noble `Contents-amd64` and Debian trixie `main` and `contrib` `Contents-amd64`, at snapshot `20261201T000000Z`. A package is a candidate if it ships files under `/installed-tests/` or is named `*-tests`.

From the ranked list, the first 80 Ubuntu candidates are downloaded with `apt-get download`, extracted with `dpkg-deb -x` (no package database), and every ELF file is run through `test_runners.py evidence`.

## Predictions (written before the run; guesses, labelled as such)

| | prediction |
|---|---|
| candidate packages (both distributions) | 100–300 |
| sampled packages carrying any runner evidence | ≥ 20 of 80 |
| dominant framework | GLib's test framework (GNOME's installed-tests convention) |
| packages with googletest evidence | 1–5 |
| packages with Google Benchmark evidence | 0–2 |
| packages with Catch2, doctest, Boost.Test, cmocka, Unity, Check or CppUnit evidence | a few in total |
| distinct non-ROCm projects with programs carrying evidence | ≥ 10 |
| a real product with a self-test mode found | unknown; this stage does not look for one |

## Measured

Run [48064014820](https://github.com/kusari-sandbox/waybill-fixture-therock-sdk/actions/runs/48064014820) (fixture commit `6ab9695`). Debs are pinned by name, version and sha256 in the run's `sample-summary.md`.

| | prediction | measured | |
|---|---|---|---|
| candidate packages | 100–300 | **120** | held |
| sampled packages carrying runner evidence | ≥ 20 of 80 | **36** of 80 | held |
| dominant framework | GLib test | GLib test, **32** packages | held |
| packages with googletest evidence | 1–5 | **4**, all Debian's own ROCm packages (`libhipcub-tests`, `libhiprand1-tests`, `librocprim-tests`, `librocrand1-tests`) | held, but **no non-ROCm googletest** |
| Google Benchmark | 0–2 | 0 | held |
| other frameworks | a few | **0** | failed |
| distinct non-ROCm projects with evidence | ≥ 10 | about 30 (glib, gtk 3/4, dbus, libsoup 2/3, pango, gdk-pixbuf, fwupd, ostree, flatpak, evolution-data-server, json-glib, ibus, mutter, …) | held |

**What survives in shipped programs** (no sampled `-tests` program keeps a `.symtab`):
- **An imported runner:** GLib's `g_test_*`, linked dynamically, in every GLib package.
- **A framework string:** googletest's `Running main() from`, in 51 of 52 of Debian's rocPRIM tests.
- **Nothing**, for programs with a framework linked statically, their own `main`, and no symbols:
  - Debian's `librocthrust-tests` (160 programs);
  - `monero-tests` (fuzzers, no framework);
  - `systemd-tests` (312), `libsdl2-tests` (67), `pipewire-tests`: these use their own frameworks.

**Consequences for the evidence stage (T003):**
1. Record **framework strings** a framework compiles into every program using it (googletest's flag help, for example), not only the `main` string. They are upstream text, independent of who built the program; whether they are clean is measured on the controls.
2. googletest outside ROCm was not found in the distribution indexes. The evidence stage builds each framework's own release with its bundled samples (googletest, Google Benchmark, Catch2, doctest) in each link mode (shared, static, stripped). That gives real programs for each framework that no ROCm code touches. Each framework's installed library is a control.

**Kept for the evidence stage (T005):** `libglib2.0-tests` (glib), `gtk-4-tests` (gtk), `libsoup-3.0-tests` (libsoup), `dbus-tests` (dbus), `fwupd-tests` (fwupd), five non-ROCm projects, plus `librocprim-tests` and `librocthrust-tests` (ROCm built by Debian: a different builder and layout from TheRock), the framework sample builds, and the controls. No real product with a self-test mode was found; that case is covered by a synthetic fixture only, and the PR says so.
