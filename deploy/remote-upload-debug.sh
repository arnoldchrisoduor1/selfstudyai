#!/usr/bin/env bash
set -euo pipefail
echo "--- recent upload/source ---"
docker logs ssai-api --since 90m 2>&1 | grep -E 'POST|sources|ERROR|WARN|upload|ingest' | tail -100 || true
echo "--- rows ---"
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-live.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-live.db")
print("subjects", list(c.execute("SELECT id, name, user_id, created_at FROM subjects ORDER BY created_at DESC LIMIT 8")))
print("sources", list(c.execute("SELECT id, subject_id, title, status, progress, error, user_id, created_at FROM sources ORDER BY created_at DESC LIMIT 8")))
print("jobs", list(c.execute("SELECT id, kind, status, progress, error, resource_id, created_at FROM jobs ORDER BY created_at DESC LIMIT 8")))
PY
