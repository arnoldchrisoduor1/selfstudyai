#!/usr/bin/env bash
set -euo pipefail
REMOTE_DIR=/opt/selfstudy
cd "$REMOTE_DIR"
echo "load images"
docker load -i "$REMOTE_DIR/images.tar"
echo "stop + wipe volume selfstudyai_ssai_data"
docker compose -f docker-compose.prod.yml stop api web || true
docker run --rm -v selfstudyai_ssai_data:/data alpine:3.20 sh -c 'rm -rf /data/*; ls -la /data'
echo "compose up (FLAGS_ENABLE_ALL=1 in compose)"
docker compose -f docker-compose.prod.yml up -d
sleep 4
echo "containers"
docker ps --filter name=ssai- --format '{{.Names}} {{.Status}} {{.Ports}}'
echo "health"
curl -fsS -o /dev/null -w "api:%{http_code}\n" http://127.0.0.1:18280/healthz || echo api:fail
curl -fsS -o /dev/null -w "web:%{http_code}\n" http://127.0.0.1:18281/ || echo web:fail
echo "providers (expect OpenRouter seed)"
docker cp ssai-api:/data/selfstudy.db /tmp/selfstudy-after.db
python3 - <<'PY'
import sqlite3
c=sqlite3.connect("/tmp/selfstudy-after.db")
for row in c.execute("SELECT name, kind, CASE WHEN api_key IS NULL OR api_key='' THEN 0 ELSE 1 END FROM ai_providers"):
    print("provider", row[0], row[1], "has_key=", bool(row[2]))
print("subjects", c.execute("SELECT COUNT(*) FROM subjects").fetchone()[0])
print("questions", c.execute("SELECT COUNT(*) FROM questions").fetchone()[0])
print("flags_on", c.execute("SELECT COUNT(*) FROM feature_flags WHERE enabled=1").fetchone()[0])
PY
echo "done"
