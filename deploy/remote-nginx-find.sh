#!/usr/bin/env bash
set -euo pipefail
nginx -T 2>/dev/null | grep -n -E 'ssaiapi|client_max_body_size' | head -80
echo "--- conf files mentioning ssai ---"
grep -l ssaiapi /etc/nginx/sites-enabled/* /etc/nginx/conf.d/* 2>/dev/null || true
