# u128 division fuzz check

Runs each of the six `udivmod128` attempts on the host against native `u128` `/` and `%`. The inputs are every pair of 16 edge values plus 20 million random pairs, mixed so each branch of every attempt sees inputs. Overflow checks are on.

`just fuzz` runs it in Docker, `just fuzz 1000000` runs fewer pairs. The exit code is non-zero if any attempt gets a result wrong.

The files in `src/attempts/` are the host copies of each attempt's division, the same code as the matching branch without the `#[cfg(target_arch = "bpf")]` attributes.
