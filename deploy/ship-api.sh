#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="/c/Users/arnold/.ssh/id_ed25519"
HOST="root@77.216.213.105"
TAR="/tmp/selfstudy-api.tar"
echo "saving image"
docker save selfstudy-api:prod -o "$TAR"
ls -lh "$TAR"
sed -i 's/\r$//' deploy/remote-bind-topics.sh deploy/remote-up-api.sh
echo "uploading"
scp -o BatchMode=yes -i "$KEY" "$TAR" "$HOST:/opt/selfstudy/api.tar"
scp -o BatchMode=yes -i "$KEY" deploy/remote-bind-topics.sh deploy/remote-up-api.sh "$HOST:/tmp/"
echo "applying"
ssh -o BatchMode=yes -i "$KEY" "$HOST" "sed -i 's/\r$//' /tmp/remote-up-api.sh /tmp/remote-bind-topics.sh && bash /tmp/remote-up-api.sh"
echo "SHIP_DONE"
