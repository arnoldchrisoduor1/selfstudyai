#!/usr/bin/env bash
set -euo pipefail
docker cp ssai-api:/data/selfstudy.db /tmp/selfstudy-after.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/selfstudy-after.db")
print("providers", list(c.execute("SELECT name, kind FROM ai_providers")))
print("subjects", c.execute("SELECT COUNT(*) FROM subjects").fetchone()[0])
print("questions", c.execute("SELECT COUNT(*) FROM questions").fetchone()[0])
print("flags_on", c.execute("SELECT COUNT(*) FROM feature_flags WHERE enabled = 1").fetchone()[0])
PY
curl -fsS -o /dev/null -w 'api_local:%{http_code}\n' http://127.0.0.1:18280/healthz
curl -fsS -o /dev/null -w 'web_local:%{http_code}\n' http://127.0.0.1:18281/
