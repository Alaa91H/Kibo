#!/usr/bin/env bash
set -euo pipefail
cd /mnt/c/Users/alahu/Desktop/Kibo
export XDG_DATA_HOME=$(mktemp -d)
BIN=$HOME/kibo-target-product/debug/kibo
TMP=$(mktemp -d)
python3 - "$TMP/items.json" <<'PY'
import json,sys
items=[{"text":f"item {i} نص", "pinned": False} for i in range(10000)]
items.append({"text":"ط"*10000000, "pinned": True})
json.dump({"paused":False,"items":items}, open(sys.argv[1],"w",encoding="utf-8"), ensure_ascii=False)
PY
t0=$(date +%s%N)
"$BIN" clipboard import "$TMP/items.json" | tail -1
t1=$(date +%s%N)
echo "import ms=$(( (t1-t0)/1000000 ))"
ls -l "$XDG_DATA_HOME/kibo/clipboard.json" | awk '{print "store bytes="$5}'
t0=$(date +%s%N)
"$BIN" clipboard list | wc -l
t1=$(date +%s%N)
echo "list ms=$(( (t1-t0)/1000000 ))"
t0=$(date +%s%N)
"$BIN" clipboard search "item 9999" | wc -l
t1=$(date +%s%N)
echo "search ms=$(( (t1-t0)/1000000 ))"
rm -rf "$XDG_DATA_HOME" "$TMP"
