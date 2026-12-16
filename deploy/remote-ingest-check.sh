#!/usr/bin/env bash
set -euo pipefail
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-now.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-now.db")
print("providers", list(c.execute("SELECT id, name, user_id FROM ai_providers")))
print("users", list(c.execute("SELECT id, email FROM users")))
print("sources", list(c.execute("SELECT id, status, progress, error, user_id FROM sources")))
PY
