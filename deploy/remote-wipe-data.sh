#!/usr/bin/env bash
# Wipe study data volume; OpenRouter seed comes from ensure_initial_provider on API start.
set -euo pipefail
cd /opt/selfstudy
docker compose -f docker-compose.prod.yml stop api web || true
VOL=selfstudyai_ssai_data
docker run --rm -v "${VOL}:/data" alpine:3.20 sh -c 'rm -rf /data/*; ls -la /data'
docker volume ls | grep -E 'ssai|selfstudy' || true
echo "data wiped; OpenRouter will be seeded on next api start"
