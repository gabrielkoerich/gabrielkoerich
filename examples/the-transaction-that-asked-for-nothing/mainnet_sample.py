# Read-only: counts transaction versions and sizes in ten mainnet blocks
import base64, collections, json, sys, time, urllib.request

URL = "https://api.mainnet-beta.solana.com"
VOTE = "Vote111111111111111111111111111111111111111"
CB = "ComputeBudget111111111111111111111111111111"


def rpc(method, params):
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    req = urllib.request.Request(URL, body, {"content-type": "application/json"})
    return json.load(urllib.request.urlopen(req))


def block(slot, encoding, version=1):
    cfg = {"maxSupportedTransactionVersion": version, "transactionDetails": "full", "rewards": False, "encoding": encoding}
    time.sleep(1)
    return rpc("getBlock", [slot, cfg])


start = int(sys.argv[1]) if len(sys.argv) > 1 else rpc("getSlot", [])["result"] - 2000
slots = range(start, start + 400, 40)
print("getBlock with maxSupportedTransactionVersion 0:", block(slots[0], "json", 0).get("error"))

versions, cb, big, largest = collections.Counter(), 0, collections.Counter(), collections.Counter()
for slot in slots:
    for tx in block(slot, "json")["result"]["transactions"]:
        keys = tx["transaction"]["message"]["accountKeys"]
        version = "vote" if VOTE in keys else str(tx["version"])
        versions[version] += 1
        cb += version == "1" and CB in keys
    for tx in block(slot, "base64")["result"]["transactions"]:
        version, size = str(tx["version"]), len(base64.b64decode(tx["transaction"][0]))
        big[version] += size > 1232
        largest[version] = max(largest[version], size)

print(f"slots {slots[0]}..{slots[-1]}, every 40th")
print("versions (votes apart):", dict(versions))
print("v1 that still list the ComputeBudget program:", cb)
print("over 1232 bytes:", dict(big), "largest:", dict(largest))
