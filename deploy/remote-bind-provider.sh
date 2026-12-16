#!/usr/bin/env bash
set -euo pipefail
docker stop ssai-api
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-fix.db
python3 - <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/ssai-fix.db")
uid = "01a27a94-d132-732c-a261-316132b09ba1"
n = c.execute(
    "UPDATE ai_providers SET user_id = ? WHERE user_id IS NULL AND (deleted_at IS NULL OR deleted_at = '')",
    (uid,),
).rowcount
c.commit()
print("updated", n)
print(list(c.execute("SELECT name, user_id FROM ai_providers")))
PY
docker cp /tmp/ssai-fix.db ssai-api:/data/selfstudy.db
docker start ssai-api
echo started
