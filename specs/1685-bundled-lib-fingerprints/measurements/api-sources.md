# Upstream API sources (spec 1685, T002)

Fetched by `extract_api.py` on 2026-12-03. Each list is `api/<slug>.txt`, sorted and unique.

| Library | Project | Tag | File | sha256 | Symbols |
|---|---|---|---|---|---|
| zstd | zstd | `v1.5.7` | `lib/zstd.h` | `9b4bc8245565c98ccfc61c07749928b57e7c0f6fddb0530c4f6aa1971893d88b` | 67 |
| expat | libexpat | `R_2_7_1` | `expat/lib/libexpat.def.cmake` | `f6c882bff8ab40f194c94a69bd237ffd7b58a73cb39dd755910377543e8ed166` | 67 |
| liblzma | xz | `v5.8.1` | `src/liblzma/liblzma_linux.map` | `455ab61119ca5e219855116df838f749123df365bb1f65f611f381dfe1a8a95a` | 114 |
| libelf | elfutils | `elfutils-0.193` | `libelf/libelf.map` | `4cb6fd8960e72705a700b6cb36bfc2ac00db505777af7cf4a6bc9411f59043cd` | 111 |
| libdw | elfutils | `elfutils-0.193` | `libdw/libdw.map` | `824d33478cfdccccebc0e061aaa6aa40db60e8a08ea419d9555d00f2be9f48c6` | 237 |
| libdrm | drm | `libdrm-2.4.125` | `core-symbols.txt` | `326e75fcc79ecc111f2346d073a84ca75ae2dab2d52ec44d87fa7d72b6b14ade` | 212 |
| numactl | numactl | `v2.0.19` | `versions.ldscript` | `a0bdca8af8d6180e08559188608f5b7e31c43ab4a61d26fae254549d3dafa64c` | 92 |
| ncurses | ncurses | `v6_5` | `package/ncursesw.map` | `a5069526f07e0db38301bc3c16774ecb9bdc18ffe302aafd9bbcbd061c7d269b` | 953 |
| gmp | gmp | `6.3.0` | `gmp-h.in` | `3e09f57d413e03cbf4c967317748ae83bbae58b9860f150b7c913eaeee0d0542` (tarball a3c2b80201b89e68…) | 296 |
| mpfr | mpfr | `4.2.2` | `src/mpfr.h` | `588c2bd606cba060afb49cd024f9119e996089a341a99d1dc7e0367622335a13` (tarball b67ba0383ef7e8a8…) | 345 |
| libnl | libnl | `libnl3_11_0` | `libnl-3.sym` | `0454a00975dc0ccab3df169e9d47059189a039b618c85cd501da085bdc47ad65` | 331 |
| libcap | libcap | `libcap-2.76` | `libcap/include/sys/capability.h` | `fe7151e49efea5c0c1aafbd5d7429656ef1a16d1c2e089d028bdae9fd4ed0a16` | 64 |
| libblkid | util-linux | `v2.41` | `libblkid/src/libblkid.sym` | `60fcb2499e88decf1d8b13dc48e43555ebb161c76f3e98c232b4a248f0b705d9` | 101 |
| libmount | util-linux | `v2.41` | `libmount/src/libmount.sym` | `0d482fbb908da0f2c7bd1648792af6c155ba9c176826a9b5cf7012fcec18c36f` | 259 |
| libva | libva | `2.22.0` | `va/va.h` | `7a3da5d93255b82af5128d473854a169cf811b08a6bfad2bf6d1eadcfbc93370` | 63 |

**Deferred:** none. Every file was found at its tag and parsed to more than 10 names.

**Changed from research R2:** libva's `va/libva.syms` lists one symbol (a version script, not an export list), so libva's list comes from `va/va.h` declarations. gmp's and mpfr's headers are members of their release tarballs; both the file's and the tarball's sha256 are recorded in `api/sources.json`.
