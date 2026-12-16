#!/usr/bin/env bash
set -euo pipefail
nginx -T 2>/dev/null | grep -n -B 25 'server_name ssai' 
echo "===== 443 ssai ====="
nginx -T 2>/dev/null | grep -n 'ssai' 
