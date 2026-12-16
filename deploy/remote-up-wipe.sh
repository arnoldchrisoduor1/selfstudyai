#!/usr/bin/env bash
set -euo pipefail
cd /opt/selfstudy
docker rm -f ssai-api ssai-web || true
docker run --rm -v selfstudyai_ssai_data:/data alpine:3.20 sh -c 'rm -rf /data/*; ls -la /data' || true
docker run --rm -v selfstudy_ssai_data:/data alpine:3.20 sh -c 'rm -rf /data/*; ls -la /data' || true
docker compose -f docker-compose.prod.yml up -d
sleep 5
docker ps --filter name=ssai- --format '{{.Names}} {{.Status}} {{.Ports}}'
curl -fsS -o /dev/null -w 'api:%{http_code}\n' http://127.0.0.1:18280/healthz || echo api:fail
curl -fsS -o /dev/null -w 'web:%{http_code}\n' http://127.0.0.1:18281/ || echo web:fail
docker cp ssai-api:/data/selfstudy.db /tmp/selfstudy-after.db
python3 <<'PY'
import sqlite3
c = sqlite3.connect("/tmp/selfstudy-after.db")
print("providers", list(c.execute("SELECT name, kind FROM ai_providers")))
print("subjects", c.execute("SELECT COUNT(*) FROM subjects").fetchone()[0])
print("questions", c.execute("SELECT COUNT(*) FROM questions").fetchone()[0])
print("flags_on", c.execute("SELECT COUNT(*) FROM feature_flags WHERE enabled=1").fetchone()[0])
PY
ln -sfn /etc/nginx/sites-available/ssai /etc/nginx/sites-enabled/ssai
nginx -t && systemctl reload nginx
echo done
