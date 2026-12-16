#!/usr/bin/env bash
set -euo pipefail
echo "--- recent errors ---"
docker logs ssai-api --since 40m 2>&1 | grep -E 'ERROR|WARN|provider|generat|chat|tutor' | tail -80 || true
echo "--- provider ---"
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-live.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-live.db")
print("providers", list(c.execute("SELECT id, name, kind, user_id, CASE WHEN api_key IS NULL OR api_key = '' THEN 0 ELSE 1 END, chat_model, base_url FROM ai_providers")))
print("questions", list(c.execute("SELECT COUNT(*), user_id FROM questions GROUP BY user_id")))
print("settings", list(c.execute("SELECT key, user_id, substr(value,1,80) FROM settings")))
PY
