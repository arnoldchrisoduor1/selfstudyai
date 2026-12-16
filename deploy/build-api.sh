#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
echo "building selfstudy-api:prod"
docker build -f infra/Dockerfile.api -t selfstudy-api:prod .
echo "API_IMAGE_READY"
