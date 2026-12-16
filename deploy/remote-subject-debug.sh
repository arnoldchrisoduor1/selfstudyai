#!/usr/bin/env bash
set -euo pipefail
echo "--- recent errors ---"
docker logs ssai-api --since 45m 2>&1 | grep -E 'ERROR|WARN' | tail -40 || true
echo "--- topic owners ---"
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-now.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-now.db")
print("topics by user", list(c.execute("SELECT user_id, COUNT(*) FROM topics GROUP BY user_id")))
print("chunks by user", list(c.execute("SELECT user_id, COUNT(*) FROM chunks GROUP BY user_id")))
print("include", list(c.execute("SELECT include_in_study, COUNT(*) FROM topics GROUP BY include_in_study")))
print("questions", list(c.execute("SELECT id, subject_id, stem FROM questions")))
print("sample topics", list(c.execute("SELECT title, role, include_in_study, user_id FROM topics LIMIT 5")))
PY
