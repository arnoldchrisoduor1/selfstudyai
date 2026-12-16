#!/usr/bin/env bash
set -euo pipefail
echo "--- nginx api access POST ---"
grep -E 'POST /(sources|subjects)' /var/log/nginx/access.log | tail -30 || true
echo "--- nginx errors ---"
tail -40 /var/log/nginx/error.log || true
echo "--- api since 20:29 ---"
docker logs ssai-api --since 20m 2>&1 | grep -E 'POST|ERROR|WARN' | tail -40 || true
