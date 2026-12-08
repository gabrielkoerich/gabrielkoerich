# zero-on-the-way-out

An `Allocator` for secret buffers: every allocation gets its own pages from `mmap`, the pages are locked with `mlock`, and `deallocate` wipes them before `munlock` and `munmap`. Companion code for the post "Zero on the way out".

Needs Rust 1.100 (`Allocator`, `Vec::new_in` and `Box::new_in` are stable there). Tested on `rustc 1.100.0-beta.4 (a2eb6097d 2026-10-04)`, macOS on Apple Silicon.

```sh
just test     # hook proves every freed block is zeroed
just growth   # Zeroizing<Vec<u8>> frees 4 old buffers with the secret
just cost     # SecretAlloc vs Global per allocation
just limit    # mlock fails, try_reserve returns the error
just clean
```

Every recipe runs in the `rust:1` Docker image, which needs to be 1.100 or later. The post's numbers come from macOS, where a page is 16 KiB. In the Linux container a page is usually 4 KiB, so the cost numbers differ.
