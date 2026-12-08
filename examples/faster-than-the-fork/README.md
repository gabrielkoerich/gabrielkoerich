# Faster than the fork, eventually

Six attempts at `__udivti3` and `__umodti3` for `solana-compiler-builtins`, and the probe that measures them against platform-tools.

| Recipe | What it does |
|---|---|
| `just before` | Builds the probe against the crate before the change. u128 division fails to link with `Symbol __bpf_trap is missing` |
| `just cu` | Builds the probe once per attempt and once with platform-tools v1.57, then prints the compute units of every case under Mollusk 0.16 |
| `just fuzz` | Checks all six attempts against native `u128` `/` and `%` on the host, 20 million random pairs plus every pair of 16 edge values |
| `just clean` | Removes the build output |

Everything runs in Docker. The image pins nightly-2026-10-08, sbpf-linker 0.2.3 and platform-tools v1.57, and the first `just cu` takes a few minutes to build it.

## Layout

- `builtins/`: `solana-compiler-builtins` at upstream commit `7690af4`, MIT licensed, see its `LICENSE`.
- `attempts/`: the crate's full `src/lib.rs` for each attempt. `0-before.rs` is upstream, `6.rs` is the code sent as [blueshift-gg/solana-compiler-builtins#12](https://github.com/blueshift-gg/solana-compiler-builtins/pull/12). `just cu` copies each one over `builtins/src/lib.rs` in a scratch copy inside the container, so the folder never changes.
- `probe/`: a program that reads two `u128` values and the expected quotient from the instruction data, divides and compares. Every number includes about 35 CU for that work.
- `fuzz/`: the host check, with each attempt's division as a plain Rust function in `src/attempts/`.
