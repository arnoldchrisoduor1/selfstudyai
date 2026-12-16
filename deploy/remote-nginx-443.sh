#!/usr/bin/env bash
set -euo pipefail
nginx -T 2>/dev/null | awk '
  /# configuration file/ {file=$0}
  /server_name ssaiapi/ {print file; p=1}
  p {print}
  p && /^}/ {p=0; print "----"}
'
echo "--- http client_max ---"
nginx -T 2>/dev/null | awk '/^http \{/{h=1} h && /client_max_body_size/ {print} h && /^}/ {exit}'
