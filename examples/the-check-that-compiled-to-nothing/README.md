# the-check-that-compiled-to-nothing

One Solana program built three ways and run under Mollusk 0.16, for the post "The check that compiled to nothing".

| Build | Toolchain | Panic handler |
|---|---|---|
| `probe-ub.so` | nightly-2026-10-08, sbpf-linker 0.2.3 | the template's `unreachable_unchecked` |
| `probe-safe.so` | nightly-2026-10-08, sbpf-linker 0.2.3 | calls the `abort` syscall |
| `probe-pt.so` | platform-tools v1.57, target `sbpfv3-solana-solana` | calls the `abort` syscall |

The first byte of instruction data picks a case: a lookup in a 4 entry table, a u8 add, a u128 multiply, an f64 divide and a u128 divide. The program returns the result, so a lookup of 20 shows as `Custom(20)`. A case compiled out returns 99. Only the platform-tools build has the u128 divide, since it does not link upstream.

Everything runs in Docker. sbpf-linker is built from its crates.io source with `cargo install`.

```sh
just test       # builds the three .so files and prints result and compute units per case
just u128-div   # the upstream link error for u128 division
just disasm     # the table lookup with the template's panic handler, no bounds check
just clean
```

The `.cargo/config.toml` is the template's with one change: `-Z build-std=core,alloc` moved from `[unstable]` into the `build-bpf` alias, so `cargo test` on the host does not rebuild `core` and fail with E0152.
