#!/usr/bin/env bash
set -euo pipefail
ls -d /etc/letsencrypt/live/*ssai* /etc/letsencrypt/live/*digital-wilderness* 2>/dev/null || true
echo "--- certs ---"
certbot certificates 2>/dev/null | awk '/Certificate Name|Domains|Expiry|Certificate Path/{print}'
