# The note that kept saying no

Three made-up notes that reproduce the search in the post "The note that kept saying no": a briefing with a stale claim about a coin called ZETA, a later briefing that corrects it, and a learnings file about the fallback source.

```sh
just search "ZETA exchange"    # only the stale briefing comes back
just search "ZETA"             # both briefings, same score
just search "ZETA available"   # only the correction
just clean
```

Each search installs [qmd](https://github.com/tobi/qmd) at commit `63028fd` with bun in the `oven/bun:1` Docker image, builds a fresh index and runs `qmd search`, the full text (BM25) search. Nothing is installed on the host.
