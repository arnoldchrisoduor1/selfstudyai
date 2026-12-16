#!/usr/bin/env python3
import json
import sqlite3
from pathlib import Path

DB = Path("/tmp/selfstudy-backup.db")
OUT = Path("/opt/selfstudy")
OUT.mkdir(parents=True, exist_ok=True)

con = sqlite3.connect(str(DB))
con.row_factory = sqlite3.Row

def dump(table: str) -> int:
    tables = {r[0] for r in con.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    if table not in tables:
        print(f"skip missing {table}")
        return 0
    rows = [dict(r) for r in con.execute(f"SELECT * FROM {table}")]
    (OUT / f"{table}.json").write_text(json.dumps(rows, indent=2), encoding="utf-8")
    print(f"{table}={len(rows)}")
    return len(rows)

dump("ai_providers")
dump("web_search_providers")
dump("settings")
dump("inference_mode")
for row in con.execute("SELECT name, kind, CASE WHEN api_key IS NULL OR api_key='' THEN 0 ELSE 1 END AS has_key FROM ai_providers"):
    print("provider", dict(row))
