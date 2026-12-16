#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
echo "building selfstudy-web:prod"
docker build -f infra/Dockerfile.web \
  --build-arg NEXT_PUBLIC_API_BASE_URL=https://ssaiapi.digital-wilderness.org \
  --build-arg NEXT_PUBLIC_BASE_PATH= \
  -t selfstudy-web:prod .
echo "WEB_IMAGE_READY"
