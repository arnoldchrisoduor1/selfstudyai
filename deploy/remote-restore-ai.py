#!/usr/bin/env python3
"""Restore OpenRouter AI providers only into a freshly migrated DB."""
import json
import sqlite3
import sys
from pathlib import Path

DB = Path(sys.argv[1] if len(sys.argv) > 1 else "/data/selfstudy.db")
SRC = Path(sys.argv[2] if len(sys.argv) > 2 else "/opt/selfstudy/ai_providers.json")

raw = json.loads(SRC.read_text(encoding="utf-8"))
# Keep OpenRouter / openai_compatible seeds; drop Mock and other kinds.
rows = [
    row
    for row in raw
    if (row.get("name") or "").lower() == "openrouter"
    or (
        (row.get("kind") or "") == "openai_compatible"
        and "openrouter" in ((row.get("base_url") or "") + (row.get("name") or "")).lower()
    )
]
con = sqlite3.connect(str(DB))
# Clear everything including auto-seeded empty OpenRouter so restored row wins.
con.execute("DELETE FROM ai_providers")
cols = [d[1] for d in con.execute("PRAGMA table_info(ai_providers)")]
inserted = 0
for row in rows:
    payload = {k: row.get(k) for k in cols if k in row}
    if not payload.get("id"):
        continue
    keys = list(payload.keys())
    placeholders = ",".join("?" for _ in keys)
    con.execute(
        f"INSERT INTO ai_providers ({','.join(keys)}) VALUES ({placeholders})",
        [payload[k] for k in keys],
    )
    inserted += 1
con.commit()
print(
    f"openrouter_restored={inserted} total={con.execute('SELECT COUNT(*) FROM ai_providers').fetchone()[0]}"
)
for row in con.execute(
    "SELECT name, kind, CASE WHEN api_key IS NULL OR api_key='' THEN 0 ELSE 1 END FROM ai_providers"
):
    print("provider", row[0], row[1], "has_key=", bool(row[2]))
