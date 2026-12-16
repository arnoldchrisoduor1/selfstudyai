#!/usr/bin/env bash
set -euo pipefail
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-now.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-now.db")
c.row_factory = sqlite3.Row
def q(sql):
    rows = list(c.execute(sql))
    print(sql.split("from")[0].strip(), "->", len(rows))
    for r in rows[:8]:
        print(" ", dict(r))
q("SELECT id, name, user_id FROM subjects")
q("SELECT id, subject_id, title, status, progress, error, user_id FROM sources")
q("SELECT COUNT(*) AS n FROM topics")
q("SELECT COUNT(*) AS n FROM chunks")
q("SELECT COUNT(*) AS n FROM questions")
q("SELECT id, status, progress, error, resource_id FROM jobs ORDER BY created_at DESC LIMIT 5")
PY
