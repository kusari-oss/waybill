# Inputs

Measured against `281428cd` (main at branch creation; the branch adds only spec documents before T007).

Committed corpus goldens: 28 targets, 87 files, listed by glob over `waybill-cli/tests/fixtures/public_corpus/*/*.json` (not truncated).

**Filtered** goldens (`invariants/goldens.rs` `GOLDENS_ARE_FILTERED`; `layer2_golden.rs`) keep only one PURL prefix in `components` and `dependencies`, but `compositions` and document properties are left whole. So on them the probe measures coverage of the kept prefix only, and the hermetic invariant matrix skips them; the corpus lane sees the full document.

| target | filtered to | file | sha256 |
|---|---|---|---|
| go-cobra | — | cdx.json | `25ed99ca2af2810bcbea03caf1053586351d3d3be4aef11bd3772e0a276bba25` |
| go-cobra | — | spdx-2.3.json | `53d4cbb1e48dee2fd6daf75a223c1c182226e7e97b701c0175294c8da31f6541` |
| go-cobra | — | spdx-3.json | `14fb83577f4f7d9716f2ffa3e510aeeb2d7ba395f49e2bd66a7d82049291b37d` |
| go-opentelemetry | — | cdx.json | `b0225bf1436b66c483215c0253e10d0efba7d1af7fb91570b50c5641946b95fd` |
| go-opentelemetry | — | spdx-2.3.json | `90cf25da77d6e13c7ea5e4817a392fbf49a54d4fa11f79441b8b01b09f32f85a` |
| go-opentelemetry | — | spdx-3.json | `bf6aca8c6cf051d7dd581baeca4290ef88503b03d479b0aa476d2a304066d81b` |
| haskell-aeson | — | cdx.json | `a36f55cf82faaeffad2bc40c332968ba12c9137f7e00728b6ac95a09bf36b7bf` |
| haskell-aeson | — | spdx-2.3.json | `e6a1020ce14fbd779fd15fad2066124f0b46279a565e3fdcb8b94fca48431625` |
| haskell-aeson | — | spdx-3.json | `7c7f462ec72d3e55dac488292dbca4bbfa0fb6a19190439f4eca7618e1f38d0a` |
| haskell-language-server | — | cdx.json | `e1c163f2652533cd884a2ee38b6a596099d12e8da51302200167d63b0b24c4a7` |
| haskell-language-server | — | spdx-2.3.json | `b8d14f17e46196cb4a9c4fafb9719deb3b389e6cf8d135b26e86cf4deb35a0d3` |
| haskell-language-server | — | spdx-3.json | `de38ccbad059a802c9cce80792280d292607413f981617778bebc949bed6c287` |
| haskell-security-advisories | — | cdx.json | `16853d80e486f6ddbd0bf851e21c735e0480bce1eb70b9fdf71f830c74ecd24a` |
| haskell-security-advisories | — | spdx-2.3.json | `534c40cded7aeaaa35df6def65db4df097b32887de6eb78d41eecc641dac93fb` |
| haskell-security-advisories | — | spdx-3.json | `68df7720d024e553893a29aa61e3da971868c29cf172e1528002a43816c1c6d4` |
| hpack-hs-opentelemetry-no-generated-cabal | pkg:hackage/ | cdx.json | `57fffbd628df5d6430fc744db2da22c17081f5457e71f605672c81b86d1f64d3` |
| hpack-hs-opentelemetry-no-generated-cabal | pkg:hackage/ | spdx-2.3.json | `8a7f4aeecb3d59abbe00673bc8b3d1bc70eb1232bf7b85fdadea932349dc3fdd` |
| hpack-hs-opentelemetry-no-generated-cabal | pkg:hackage/ | spdx-3.json | `788368a7e435b11e875deab1830521b36c5be06b685bf4c39f086e187efa8a4c` |
| hpack-hs-opentelemetry | pkg:hackage/ | cdx.json | `d77076f2cb1e3ec32904b12462ef423289bb4ad586cf0e9fd98b66d44b4078a7` |
| hpack-hs-opentelemetry | pkg:hackage/ | spdx-2.3.json | `a505ae89e59f2415fa8bcf85c0f046c1ee1e9d85c8eb5d35121dd91ee57d5259` |
| hpack-hs-opentelemetry | pkg:hackage/ | spdx-3.json | `22c8cef2d5eb4460faf417ec50df905c3eb9c2ba1fa12ae8ba386588060562bd` |
| hpack-hs-temporal-sdk | pkg:hackage/ | cdx.json | `4cb76cfc8132aa60154829fdc3921c1807afc8e2442743708850d1bc956e8761` |
| hpack-hs-temporal-sdk | pkg:hackage/ | spdx-2.3.json | `4ca622372a68834a2db85816e88ac58071a73902210df59549326021dd02b698` |
| hpack-hs-temporal-sdk | pkg:hackage/ | spdx-3.json | `fa592b6dfef32b2ab7daea1595c9d37d2ef9e4725a80f9c37c1077ce9b54e88d` |
| hpack-lootbox-no-generated-cabal | pkg:hackage/ | cdx.json | `484ddfa4c93b377a5616f5798e8894391285b056f79bec24d9fc532bba55ca53` |
| hpack-lootbox-no-generated-cabal | pkg:hackage/ | spdx-2.3.json | `1cfeeb1046a06974dfafbef86815838414ab211f07906d8db014290ee101538d` |
| hpack-lootbox-no-generated-cabal | pkg:hackage/ | spdx-3.json | `e4f7f4b11b2e5db0d556a4065d09eb0f982570f5df02b56c49ed9436ccf816a9` |
| hpack-lootbox | pkg:hackage/ | cdx.json | `d2dc979a9926ba15437c416d4e825ebfe9b2480de3f0ae7110cad882d357e832` |
| hpack-lootbox | pkg:hackage/ | spdx-2.3.json | `76d362cff8b302e8f6045aa5b1475c84bd4b6647f313fce9393c5ff7116b3c7b` |
| hpack-lootbox | pkg:hackage/ | spdx-3.json | `a2a14ce978f92e38f9a5a86262e342aa6beed0b2e9b926c58ea4bb1ed3413a34` |
| hpack-ogmios-no-generated-cabal | pkg:hackage/ | cdx.json | `33b646c8c810151a2ba13707ad800d805ee87ab2d17553714c8a28497d9a906d` |
| hpack-ogmios-no-generated-cabal | pkg:hackage/ | spdx-2.3.json | `a6c8c033c708bde90a67f6ca748cc57443dbac1c6fcfb90f21f4f9fa03adeea0` |
| hpack-ogmios-no-generated-cabal | pkg:hackage/ | spdx-3.json | `d252253ca2bb2217c21cb462aa347b2140aa73a249643b3ff633675412d45129` |
| hpack-ogmios | pkg:hackage/ | cdx.json | `07170b5e5275c5272c7a4f892e704304e89806eb3021eb0663a144059b1106e9` |
| hpack-ogmios | pkg:hackage/ | spdx-2.3.json | `c18771110d2a5a592ae5fde39ba7ae099e5c18e39ae1de2b3c3992f35d4b138d` |
| hpack-ogmios | pkg:hackage/ | spdx-3.json | `68b6530d9c1e180821f3a694f6c869119e480284f96c8be0fc48e5f10ec07c90` |
| image-postgres16 | — | cdx.json | `86618bbb02bccb0c112493e8d0ea0c39d0e20ee5cbc1ede5664c5aadd8c3ed99` |
| image-postgres16 | — | spdx-2.3.json | `1cee78ffb1337fa461d8c3ab63595e85abcf8d1e4ea0d43dea9ef3aea22c5ecd` |
| image-postgres16 | — | spdx-3.json | `78389801ca2c4d041bb56de603cc48bee5b7575dd6d789b069ade2641905caa3` |
| maven-guice | — | cdx.json | `9671998bb8f7ab4b40feb2fcb67996e05c8ea15a34036b1d00e2bd2357700d77` |
| maven-guice | — | spdx-2.3.json | `649417d553150bcb9b71fc55f7281f1fc95da4a598536030c046004aa0f2ad1c` |
| maven-guice | — | spdx-3.json | `699dde1c37ff6332d348b040059f6f0cdc9b946581a48c02742935d18dad0ccd` |
| nix-closure-moat | — | cdx.json | `01ba34edfca7c718ac19be54f724812ea84c01dea1144ddd3daa0cdefa3d6e3f` |
| nix-closure-moat | — | spdx-2.3.json | `c2d37d6962e57cc71ab7492d7eb05b21cea8dd2557f72f93b26ec649a061c2b7` |
| nix-closure-moat | — | spdx-3.json | `787249a93114f9e7e099d0ce49a2ee02db5de257eb7b8468e6591040c0f3015a` |
| nix-closure-openai | — | cdx.json | `c3aeb5714a5bceeb4c10e5dafe2e46a28595c2664f701cfca303e1f67f8fa3b3` |
| nix-closure-openai | — | recall-truth.json | `6369f41268c89aa443bf3fdd69dde57c107579514e8adc6b892c2c93d6ba9da3` |
| nix-closure-openai | — | spdx-2.3.json | `b61673141d93b2817a1ed1a2d76ef23299522640323e7b267e557a692590b56b` |
| nix-closure-openai | — | spdx-3.json | `8354f16298850d58d82d77443ddb8016fd1b2d1d6494bbec43c16c9dc0fef965` |
| nix-closure-shellcheck | — | cdx.json | `7ff0c47e1d97163d1f9c954c96539d3621e93d98440c289a74496f89fcfc0d4a` |
| nix-closure-shellcheck | — | spdx-2.3.json | `eebdb109cffdd97212f2d40da1b192476de9bf5c62e8a9a33f50313bd57b8cb1` |
| nix-closure-shellcheck | — | spdx-3.json | `a683e886cd759b6fd3869a85efa3b1447da035e38282e978fa583f7ce0a887a1` |
| nix-closure-slack-web | — | cdx.json | `2baffbc5eef3d119befb11872818c9d267202ba1e199c6fcc1bfc7bd71eadf5c` |
| nix-closure-slack-web | — | recall-truth.json | `c045dabea0f60b9a5201f04613424cdd7eff5f5c0c4a3f53958607335a7b2fe3` |
| nix-closure-slack-web | — | spdx-2.3.json | `d7e58a48f0aecb11d3b53bafee9e500131c2b81dde2ac4866a3fbe03ff319ce9` |
| nix-closure-slack-web | — | spdx-3.json | `9afd277624d6fb3a3af595d815c5b9ec4b9ba05bedc63f3ae84ac0fdc9df8a49` |
| nix-closure-slacklinker | — | cdx.json | `337f35d46497aa1fbcd3b109f95ce6e4aaf6e8f7d1f15ca37ce28fa5079501b7` |
| nix-closure-slacklinker | — | recall-truth.json | `e8a4d4c2e501fc9372439cace957d31cb6a8509a5d70a84d1d41a9df9992eb32` |
| nix-closure-slacklinker | — | spdx-2.3.json | `55211dc3670eb45dccf848e5261b105dd65aa439e0c7a1d5627c9880b768ae19` |
| nix-closure-slacklinker | — | spdx-3.json | `7bf8711d8e941a54977de393e384b5f8a6dfa863ae105232e06d0b66bc0ee908` |
| npm-express | — | cdx.json | `d25bb2da15c634a3476cb408d222687d9be5d2468abe700bfcf098890730d054` |
| npm-express | — | spdx-2.3.json | `615ca827d13f2119c23dc56556814291f9c0bd6a580d41b1224ed37eb1f96128` |
| npm-express | — | spdx-3.json | `015930c6e3d8b56f59713b0fb7a7418fc69e232d0b94b5bafd5dbb58ad7ef65c` |
| pants-clojure-polyglot | — | cdx.json | `aff04e25dc5deee1cccb6d9cf1e4ade0493f774782f9efd63148d0574f4a59c5` |
| pants-clojure-polyglot | — | spdx-2.3.json | `4570d1d0d69c6d6da3ee613e7b7f2858701219985cb21e17d0cc64cf38497971` |
| pants-clojure-polyglot | — | spdx-3.json | `c9e6b0a9d273ecbecd4f98e955cedfd6efe296fea6b1a98a7b1a6a66aa69bb85` |
| pants-example-django | — | cdx.json | `7b15092b901081513051d339824c6e68657482f8fb90c48929d011d9868ee600` |
| pants-example-django | — | spdx-2.3.json | `88353c0320744b3c2cc8b9b7dd2f87d5e666fb3f7af3a02442b53746f0676dce` |
| pants-example-django | — | spdx-3.json | `52cf2e0f40c3bbfbce6e6031310dc46d655d1697e14f42db981d9e8b31533a99` |
| pants-example-golang | — | cdx.json | `029cfbe425def81ed0b7ee2ff445c4976467608b791b26d2d606a38d872be260` |
| pants-example-golang | — | spdx-2.3.json | `dc059e3f32bb5656a695a42c40d8e659211f5537483da98cd56783d5afd9edd0` |
| pants-example-golang | — | spdx-3.json | `ec11325bf2e4356c5770b48d18e9648718c7f6cf78035375e618be53b11148e1` |
| pants-example-javascript | pkg:npm/ | cdx.json | `debf67fe7c0a71aaaaeb527a9a664dd0de07fd476be4448ffd97e7e9dcb20fda` |
| pants-example-javascript | pkg:npm/ | spdx-2.3.json | `644b12d0b6effbfd4b82a870b4d72ad92d931397a5cd6bc317c42428b2705bcc` |
| pants-example-javascript | pkg:npm/ | spdx-3.json | `20a101c7ff1d3cf418cb72c2c9c58a6b6555033176c23d40910079563182f668` |
| pants-example-jvm | — | cdx.json | `2c161f08d602df25cf88c326c7b1dcc9108f2acbb1f4c692f3e1915bbe6277d9` |
| pants-example-jvm | — | spdx-2.3.json | `e86ee13830ecb489067eafe8e119fc4ec259f982a9bff6538fc4a14ad6220467` |
| pants-example-jvm | — | spdx-3.json | `ab01d81b82816a65fb72306fd55f1b3075b5b661e55bda730dbf3e2540ff6532` |
| pants-example-python | — | cdx.json | `7a107e21f322a83efb03f3738e170777c740823a62e76b3334e85daa9ce32bb0` |
| pants-example-python | — | spdx-2.3.json | `a7521614b71e28e2cfd969d33c4d0811d9e187a471ccff6ca48af37c62171203` |
| pants-example-python | — | spdx-3.json | `c425111f16c7c17eaecb62230df8a61f7a80eabcecdbdaef16abc0078c2f272c` |
| python-flask | — | cdx.json | `b4d4a7f836f47dc247e246e575bc35340565f8a52f3bf7f1d629bffaec93df04` |
| python-flask | — | spdx-2.3.json | `7805a1e2d9399edfb7617b93dcc2ee3bc479971022cb1b9957fd3926b22161f6` |
| python-flask | — | spdx-3.json | `110acdce730b3af8de67308df0ef396ab14f8594e336556dbce6a9f5d3a2764e` |
| rust-ripgrep | — | cdx.json | `052b75657d0f306378fbbc8b282571476f35afba9a4025103e377aa4e5ae594b` |
| rust-ripgrep | — | spdx-2.3.json | `d8953f248f70e7f1746a8166f62613b01f6a477f9e1622a0edbfb1f7c34c13f1` |
| rust-ripgrep | — | spdx-3.json | `7f58fb4def627e1130868ff60cdaea54b09a2c203ee1084d1436189cd6fef9e4` |
