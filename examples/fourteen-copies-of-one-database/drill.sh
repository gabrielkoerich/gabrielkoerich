#!/bin/sh
# Restore drill: replicate a SQLite file, then restore it twice, latest and at a past time
# Runs inside litestream/litestream:0.3.13, needs Docker and nothing else
set -eu

docker run --rm -i \
  -v "$(pwd)/litestream.yml:/etc/litestream.yml:ro" \
  --entrypoint sh litestream/litestream:0.3.13 <<'IN'
set -eu
apk add --no-cache -q sqlite
mkdir -p /drill && cd /drill

sqlite3 app.sqlite "PRAGMA journal_mode=WAL; CREATE TABLE t (id INTEGER PRIMARY KEY, at TEXT);" >/dev/null
litestream replicate -config /etc/litestream.yml >replicate.log 2>&1 &
pid=$!
sleep 3

sqlite3 app.sqlite "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<100) INSERT INTO t (at) SELECT 'first' FROM n;"
sleep 3
cut=$(date -u +%Y-%m-%dT%H:%M:%SZ)
sleep 3
sqlite3 app.sqlite "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<100) INSERT INTO t (at) SELECT 'second' FROM n;"
sleep 3

kill "$pid"; wait "$pid" || true
echo "source rows:     $(sqlite3 app.sqlite 'SELECT count(*) FROM t')"

litestream restore -config /etc/litestream.yml -o latest.sqlite /drill/app.sqlite
echo "latest restore:  $(sqlite3 latest.sqlite 'SELECT count(*) FROM t') rows, integrity $(sqlite3 latest.sqlite 'PRAGMA integrity_check')"

litestream restore -config /etc/litestream.yml -timestamp "$cut" -o past.sqlite /drill/app.sqlite
echo "restore at $cut: $(sqlite3 past.sqlite 'SELECT count(*) FROM t') rows, integrity $(sqlite3 past.sqlite 'PRAGMA integrity_check')"

echo "replica files:"
cd replica && find . -type f | sort
IN
