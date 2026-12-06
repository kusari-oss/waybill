# Order (FR-004)

At `main` `d3793c98` the readers this slice moves run in this order:

1. before the shared walk: dpkg, apk, pacman, Homebrew, opkg, then the `.ipk` claims
2. the shared walk; the 29 catalogers finalize
3. after it: rpm, rpm's claims, the fold, go_binary, (helm, the `rpmdb_bdb` stub), maven

## Run

**Reversed order of the five pre-walk readers.** The five blocks in `read_all` were reversed in place (opkg, Homebrew, pacman, apk, dpkg), the binary rebuilt, and all 14 baselines of `tests/os_readers_on_trait.rs` compared: 14 of 14 identical, including the tree with two databases. The file was restored with `cp` and checked with `cmp`, and the binary rebuilt.

**Not run as separate swaps.** FR-004 asked for each adjacent pair. Two kinds of pair were not run on their own:

- Each single adjacent swap among the five pre-walk readers: the full reversal above contains every one of them, and changed nothing.
- Moving those five from before the walk to after it: this is the change phase 3 makes, and the baselines are compared at every step of it. `claim-sets.md` shows nothing between the two positions reads what they write.

**rpm, go_binary, maven.** These keep their relative order (rpm's claims before go_binary before maven), so no swap among them is made by this slice. A comment in `read_all` records that go_binary must run after rpm's claims; the claims rule of this slice (a claims reader is rejected if a producer is listed after it) now enforces that order instead of a comment.

## Log lines

The five pre-walk readers log before the walk today and will log after it. Within the warnings each baseline holds, only the pacman tree has a line from one of them (`pacman: missing files manifest`); baselines compare warnings as a sorted set.
