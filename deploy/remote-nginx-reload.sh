#!/usr/bin/env bash
set -euo pipefail
nginx -t
systemctl reload nginx
echo "reloaded"
curl -fsS -o /dev/null -w "api:%{http_code}\n" https://ssaiapi.digital-wilderness.org/healthz
curl -fsS -o /dev/null -w "web:%{http_code}\n" https://ssai.digital-wilderness.org/
nginx -T 2>/dev/null | awk '/server_name ssaiapi/{p=1} p{print} p && /^}/{exit}'
