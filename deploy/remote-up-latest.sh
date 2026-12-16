#!/usr/bin/env bash
# Replace the API and web containers. Does not wipe the database.
set -euo pipefail
cd /opt/selfstudy
docker load -i /opt/selfstudy/images.tar
docker compose -f docker-compose.prod.yml up -d --no-deps --force-recreate api web
ok_api=0
ok_web=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  api="$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18280/healthz || true)"
  web="$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18281/ || true)"
  echo "api:$api web:$web"
  if [[ "$api" == "200" ]]; then ok_api=1; fi
  if [[ "$web" == "200" ]]; then ok_web=1; fi
  if [[ "$ok_api" == "1" && "$ok_web" == "1" ]]; then
    break
  fi
  sleep 2
done
docker logs ssai-api --tail 25
if [[ "$ok_api" != "1" || "$ok_web" != "1" ]]; then
  echo "containers did not become healthy" >&2
  exit 1
fi
echo "STACK_UP"
