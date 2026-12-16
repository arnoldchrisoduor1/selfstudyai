#!/usr/bin/env bash
set -euo pipefail
nginx -T 2>/dev/null | awk '
  /# configuration file/ {file=$0}
  /listen 443/ {inserver=1; block=file "\n" $0; next}
  inserver {block=block "\n" $0}
  inserver && /server_name|client_max_body_size|ssl_certificate / {print file; print}
  inserver && /^}/ {inserver=0; print "----"}
' | head -200
echo "===== master start ====="
ps -o lstart= -C nginx | head -5
stat -c '%y %n' /etc/nginx/sites-available/ssai
