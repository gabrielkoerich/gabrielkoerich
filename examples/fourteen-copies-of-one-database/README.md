# Fourteen copies of one database: restore drill

Runnable example for the post [Fourteen copies of one database](https://gabrielkoerich.com/posts/fourteen-copies-of-one-database/).

`drill.sh` runs Litestream 0.3.13 in Docker with a local directory as the replica, so it needs no bucket and no credentials. It writes 100 rows, records the time, writes 100 more, then restores the latest state and the state at the recorded time.

| File | What it is |
|---|---|
| `litestream.yml` | The OpenCVM config shape with a `file` replica in place of R2 |
| `drill.sh` | Replicates, restores twice, checks row counts and `PRAGMA integrity_check` |

## Run

```sh
just drill
```

`just clean` removes the Litestream image afterwards. The drill keeps everything else inside the container.

It installs `sqlite` inside the container with `apk`, so the first run needs network access.

Output from a run:

```
source rows:     200
latest restore:  200 rows, integrity ok
restore at 2026-10-07T01:57:49Z: 100 rows, integrity ok
replica files:
./generations/44d9d45d8af3052e/snapshots/00000000.snapshot.lz4
./generations/44d9d45d8af3052e/wal/00000000_00000000.wal.lz4
./generations/44d9d45d8af3052e/wal/00000000_00004080.wal.lz4
./generations/44d9d45d8af3052e/wal/00000000_00005098.wal.lz4
```

The generation id and timestamp change on every run. The row counts do not.
