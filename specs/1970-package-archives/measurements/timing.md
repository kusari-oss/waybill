# Timing the wider walk (T025): `timing.py`

Release builds of main (`e7f94d85`) and the branch, alternating, 5 rounds each after one discarded warm-up run each; wall time of `sbom scan --offline --format cyclonedx-json`.

| Tree | main (min / median / max, s) | branch, every dot-directory | branch, narrowed |
|---|---|---|---|
| corpus `expressjs/express` (cache id `f12f3d8cb55abc01`; 6,478 files, 527 under directories the walker newly enters; 370 components) | 0.106 / 0.111 / 0.120 | 0.104 / 0.109 / 0.120 | 0.107 / 0.108 / 0.116 (main in the same set: 0.102 / 0.110 / 0.115) |
| synthetic: 20,000 files in `.cache/` | 0.592 / 0.597 / 0.619 | **0.621 / 0.626 / 0.645** | 0.597 / 0.600 / 0.608 (main: 0.597 / 0.601 / 0.617) |

With every dot-directory but `.git`, `.cargo` and `.venv` widened, the dot-directory tree's ranges do not overlap: about 29 ms (5%) slower. So, by research R12's rule, the dot-directory reach was narrowed to Ruby's gem homes (`.gem`, `.local`, `.rbenv`, `.rvm`, `.asdf`, `.bundle`). Re-measured, both trees' ranges overlap main's. The SDK's time comes from the PR's `measure-full` run.
