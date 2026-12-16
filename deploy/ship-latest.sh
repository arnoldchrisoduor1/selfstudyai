#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="/c/Users/arnold/.ssh/id_ed25519"
HOST="root@77.216.213.105"
echo "uploading images"
scp -o BatchMode=yes -i "$KEY" /tmp/selfstudy-images.tar "$HOST:/opt/selfstudy/images.tar"
echo "uploading restart script"
scp -o BatchMode=yes -i "$KEY" deploy/remote-up-latest.sh "$HOST:/tmp/remote-up-latest.sh"
echo "recreating containers"
ssh -o BatchMode=yes -i "$KEY" "$HOST" "bash /tmp/remote-up-latest.sh"
echo "SHIP_DONE"
