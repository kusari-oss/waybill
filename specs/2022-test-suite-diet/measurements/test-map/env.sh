# Coverage build environment for spec 2022's test map (separate target dir).
cd "$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
eval "$(cargo llvm-cov show-env --export-prefix --no-cfg-coverage 2>/dev/null)"
export CARGO_TARGET_DIR="$PWD/target/cov"
export CARGO_LLVM_COV_TARGET_DIR=$CARGO_TARGET_DIR
export CARGO_LLVM_COV_BUILD_DIR=$CARGO_TARGET_DIR
B="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin"
export PROFDATA=$B/llvm-profdata LLVMCOV=$B/llvm-cov
