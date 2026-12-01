# 150 slots used to be a minute: examples

Runnable examples for the post [150 slots used to be a minute](https://gabrielkoerich.com/posts/150-slots-used-to-be-a-minute/).

| File | What it does |
|---|---|
| `src/lib.rs` | Two cooldown checks a program could run: one counts slots, one reads `Clock::unix_timestamp`. Tests show the slot one shrinking with the slot time |
| `src/main.rs` | Prints how long a 150-slot cooldown, a 60 second cooldown and an epoch last at each SIMD-0525 step |
| `slot_rate.sh` | Reads `getRecentPerformanceSamples` on mainnet and prints the average slot time |
| `epoch_lengths.py` | Reads the first block time of each epoch from 1012 to 1059 and prints hours and ms per slot |

## Run

Every recipe runs in Docker (`rust:1`, `python:3.12`), so you need only Docker and `just`.

```sh
just test
just run
just slot-rate
just epochs
just clean
```

The two network scripts only read from the public mainnet RPC.
