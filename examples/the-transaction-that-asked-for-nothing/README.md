# The transaction that asked for nothing

Builds the same transfers as a legacy, a v0 (with a lookup table) and a v1 transaction, then serializes and runs each in LiteSVM 0.17.0 with the mainnet feature set. Nothing touches a network.

```sh
just run
```

`mainnet_sample.py` is read-only: it calls `getBlock` on ten mainnet slots and counts transaction versions and sizes.

```sh
just sample 454115750
```

Both recipes run in Docker (`rust:1`, `python:3.12-slim`). `just clean` removes `target/`.
