# Quickstart

Adding a pass to the central reader function:

1. Write the body as a function over the state's fields.
2. Add a zero-sized struct implementing `Pass`, with `reads` and `writes` matching the body, in `package_db/entry_passes.rs`.
3. List it in `ENTRY_PASSES` where it should run.

The `admits_the_built_in_passes` and `built_in_passes_sort_to_their_own_order` tests fail if the declarations are wrong or contradict the list.

Tests:

```sh
cargo nextest run -p waybill --color never -E 'test(/passes::|s1704/)'
cargo nextest run -p waybill --test cataloger_pass_hooks --color never
```
