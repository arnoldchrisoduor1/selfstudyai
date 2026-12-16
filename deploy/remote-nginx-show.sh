#!/usr/bin/env bash
set -euo pipefail
nginx -T 2>/dev/null | awk '
  $0 ~ /server_name ssai/ {show=1}
  show && /server_name / && $0 !~ /ssai/ {show=0}
  show {print}
' | head -160
echo "--- files ---"
ls -l /etc/nginx/sites-enabled/ssai /etc/nginx/sites-available/ssai
