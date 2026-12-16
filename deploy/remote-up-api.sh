#!/usr/bin/env bash
set -euo pipefail
docker load -i /opt/selfstudy/api.tar
docker stop ssai-api
sed -i 's/\r$//' /tmp/remote-bind-topics.sh
bash /tmp/remote-bind-topics.sh
cd /opt/selfstudy
docker compose -f docker-compose.prod.yml up -d --no-deps --force-recreate api
ok=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  code="$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:18280/healthz || true)"
  echo "health $code"
  if [[ "$code" == "200" ]]; then
    ok=1
    break
  fi
  sleep 2
done
docker logs ssai-api --tail 40
if [[ "$ok" != "1" ]]; then
  echo "api did not become healthy" >&2
  exit 1
fi
echo "API_UP"
