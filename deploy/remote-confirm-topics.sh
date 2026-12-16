#!/usr/bin/env bash
set -euo pipefail
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-live.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-live.db")
print("per_source", list(c.execute(
    "SELECT s.subject_id, s.status, COUNT(t.id) FROM sources s LEFT JOIN topics t ON t.source_id = s.id GROUP BY s.id"
)))
print("owners", list(c.execute("SELECT user_id, COUNT(*) FROM topics GROUP BY user_id")))
PY
