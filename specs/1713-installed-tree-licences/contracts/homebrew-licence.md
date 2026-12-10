# Contract: Homebrew formula licence (US2)

Input: `<prefix>/Cellar/<formula>/<version>/.brew/<formula>.rb`, read as text. It is never evaluated.

| `license` stanza | declared licence |
|---|---|
| `license "MIT"` | `MIT` |
| `license any_of: ["LGPL-3.0-or-later", "GPL-2.0-or-later"]` | `LGPL-3.0-or-later OR GPL-2.0-or-later` |
| `license all_of: ["MIT", "BSD-3-Clause"]` | `MIT AND BSD-3-Clause` |
| multi-line `all_of: [ { any_of: ["A", "B"] }, "C", # comment ↵ any_of: ["D", "E"], ]` | `(A OR B) AND C AND (D OR E)` |
| `license "GPL-3.0-or-later" => { with: "GCC-exception-3.1" }` | `GPL-3.0-or-later WITH GCC-exception-3.1` |
| `license :public_domain`, `license :cannot_represent`, `license "#{x}"`, a method call | none; C264 `homebrew.unread` `unsupported-form` |
| a form that builds an invalid SPDX expression | none; `invalid-expression` |
| no `license` line, or no `.brew/<formula>.rb` | none; counted as `absent` (only when the file exists) |

**Byte-identity.** A keg without `.brew/<formula>.rb` gives exactly the entry it gives today.

**Casks** are out of scope.
