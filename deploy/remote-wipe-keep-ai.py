#!/usr/bin/env python3
"""Wipe study data; keep AI provider rows for restore after fresh migrate."""
import json
import sqlite3
import sys
from pathlib import Path

DB = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/selfstudy-backup.db")
OUT = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/ai_providers.json")

con = sqlite3.connect(str(DB))
con.row_factory = sqlite3.Row
tables = {r[0] for r in con.execute("SELECT name FROM sqlite_master WHERE type='table'")}
print("tables", sorted(tables))

keep = []
if "ai_providers" in tables:
    keep = [dict(r) for r in con.execute("SELECT * FROM ai_providers WHERE deleted_at IS NULL OR deleted_at = ''")]
    # also keep soft-deleted? prefer live only
    if not keep:
        keep = [dict(r) for r in con.execute("SELECT * FROM ai_providers")]
OUT.write_text(json.dumps(keep, indent=2), encoding="utf-8")
print(f"ai_providers={len(keep)} -> {OUT}")
for row in keep:
    print(f"  {row.get('name')} kind={row.get('kind')} has_key={bool(row.get('api_key'))}")
