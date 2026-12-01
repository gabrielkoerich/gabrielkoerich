#!/bin/sh
# Average slot time over the last hour of mainnet performance samples, read only
curl -s https://api.mainnet-beta.solana.com -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"getRecentPerformanceSamples","params":[60]}' |
  python3 -c '
import json, sys
r = json.load(sys.stdin)["result"]
ms = [s["samplePeriodSecs"] * 1000 / s["numSlots"] for s in r]
avg = sum(s["samplePeriodSecs"] for s in r) * 1000 / sum(s["numSlots"] for s in r)
print(f"{len(r)} samples, {avg:.1f} ms/slot (min {min(ms):.1f}, max {max(ms):.1f})")'
