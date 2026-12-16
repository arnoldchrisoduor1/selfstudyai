#!/usr/bin/env bash
set -euo pipefail
docker stop ssai-api >/dev/null
rm -f /tmp/ssai-now.db /tmp/ssai-now.db-wal /tmp/ssai-now.db-shm
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-now.db
docker cp ssai-api:/data/selfstudy.db-wal /tmp/ssai-now.db-wal 2>/dev/null || true
docker cp ssai-api:/data/selfstudy.db-shm /tmp/ssai-now.db-shm 2>/dev/null || true
python3 - <<'PY'
import sqlite3
db = sqlite3.connect("/tmp/ssai-now.db")
print("before", list(db.execute("SELECT user_id, mode, provider_id FROM inference_mode")))
print("providers", list(db.execute(
    "SELECT id, name, user_id, deleted_at, CASE WHEN api_key IS NULL OR api_key = '' THEN 0 ELSE 1 END FROM ai_providers"
)))
db.execute(
    """
    INSERT INTO inference_mode (user_id, mode, provider_id, updated_at)
    VALUES ('01a27a94-d132-732c-a261-316132b09ba1', 'byok', '65e17bdd-9256-45e3-9889-706d87cb5e3a', strftime('%Y-%m-%dT%H:%M:%SZ','now'))
    ON CONFLICT(user_id) DO UPDATE SET
      mode = excluded.mode,
      provider_id = excluded.provider_id,
      updated_at = excluded.updated_at
    """
)
db.commit()
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
print("after", list(db.execute("SELECT user_id, mode, provider_id FROM inference_mode")))
PY
docker cp /tmp/ssai-now.db ssai-api:/data/selfstudy.db
vol="$(docker inspect -f '{{ range .Mounts }}{{ if eq .Destination "/data" }}{{ .Name }}{{ end }}{{ end }}' ssai-api)"
docker run --rm -v "${vol}:/data" --entrypoint rm selfstudy-api:prod -f /data/selfstudy.db-wal /data/selfstudy.db-shm
docker start ssai-api >/dev/null
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  code="$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18280/healthz || true)"
  echo "health $code"
  if [[ "$code" == "200" ]]; then
    exit 0
  fi
  sleep 2
done
echo "api did not become healthy" >&2
exit 1
