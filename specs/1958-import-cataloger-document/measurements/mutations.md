# Mutations (T023, SC-006)

`mutate.py`, spec 1957's runner. Only new logic is mutated.
- **Subset:** each mutation is built and tested on a build-time subset (`--lib --bins --test imported_documents --test example_plugin --test cataloger_documents --test plugin_docs_warning --test cataloger_selection` plus the three format regressions, 7,081 tests).
- **Survivors:** re-run on the whole workspace.
- **Restoring:** files are restored with `cp` and checked with `cmp`.
- **Raw output:** `mutate-run1.txt` (all 29), `mutate-run2.txt` (r10 after the fix).

| Id | Mutation | Result |
|---|---|---|
| r1 | no size limit | killed |
| r2 | any schema version is read | killed |
| r3 | any status is accepted | killed |
| r4 | other sections are accepted | killed |
| r5 | any id pattern | killed |
| r6 | reserved ids accepted | killed |
| r7 | built-in ids accepted | killed |
| r8 | a repeated id accepted | killed |
| r9 | `process_state` accepted | killed |
| r10 | the `waybill:` key check removed | **survived run 1** (also on the whole workspace, 11,297 tests); killed run 2 |
| r11 | other prefixes accepted | killed |
| r12 | paths not checked | killed |
| r13 | `..` accepted | killed |
| r14 | absolute paths accepted | killed |
| r15 | `outside-scan-root:` accepted | killed |
| r16 | `parent_purl` not checked | killed |
| t1 | paths not joined onto the root | killed |
| t2 | the role dropped on import | killed |
| t3 | bare keys not prefixed | killed |
| t4 | no C325 | killed |
| j1 | C325 not unioned by de-duplication | killed |
| j2 | archive members import | killed |
| j3 | no refusal with `--no-package-db` | killed |
| j4 | imports not in C256 | killed |
| j5 | no C326 | killed |
| j6 | imported catalogers not run | killed |
| f1 | the dump keeps the role annotation | killed |
| f2 | an entry accepts unknown fields | killed |
| o1 | no WARN line | killed |

**r10.** Without the dedicated check, a `waybill:` key is still refused. Its prefix is not the cataloger id, and `waybill` is a reserved id, so the prefix rule (r11) catches it, with the message "a key's prefix must be the cataloger id". The dedicated check exists for its message, which says why: `waybill:` keys are waybill's own. The unit test now asserts each refusal's reason, and run 2 kills r10.

Result: 29 of 29 killed.
