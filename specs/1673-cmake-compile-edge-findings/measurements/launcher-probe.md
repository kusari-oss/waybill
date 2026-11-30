# R5: compiler launcher and SYSTEM includes *(measured, 2026-11-30)*

Host: macOS 26 (Darwin 25.6.0), arm64, AppleClang, Homebrew CMake.
Command: `measurements/launcher-probe.sh <scratch>`

```text
cmake version 4.5.1
generator: Unix Makefiles
compile_commands[0]: /usr/bin/cc | launcher present: False
fragments: [' -arch arm64']
includes: [('inc', False), ('sys', True)]
launchers key: None
```

- `compile_commands.json` starts with the compiler, not the launcher (Unix Makefiles).
- The file-API reply marks the SYSTEM include structurally (`isSystem: true`); no flag spelling is involved.
- Not measured here: Ninja (not installed), NMake, MSVC, clang-cl. Those come from the Windows/Linux CI probe (research R5).
