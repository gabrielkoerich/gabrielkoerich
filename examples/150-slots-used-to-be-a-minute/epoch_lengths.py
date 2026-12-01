import json, time, urllib.request, datetime as dt
R = "https://api.mainnet-beta.solana.com"
def rpc(m, p):
    for _ in range(5):
        try:
            req = urllib.request.Request(R, json.dumps({"jsonrpc":"2.0","id":1,"method":m,"params":p}).encode(), {"content-type":"application/json"})
            return json.load(urllib.request.urlopen(req))["result"]
        except Exception as e:
            time.sleep(2)
    raise SystemExit("rpc failed")
def first_time(slot):
    b = rpc("getBlocksWithLimit", [slot, 1])[0]
    return b, rpc("getBlockTime", [b])
prev = None
# epochs 1012 to 1058 cover all four steps
for e in range(1012, 1060):
    b, t = first_time(e * 432000)
    if prev:
        pb, pt = prev
        print(f"epoch {e-1}: start {dt.datetime.fromtimestamp(pt, dt.UTC):%Y-%m-%d %H:%M} UTC, {(t-pt)/3600:.1f} h, {(t-pt)/(b-pb)*1000:.0f} ms/slot")
    prev = (b, t)
    time.sleep(0.5)
