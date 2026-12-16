#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
KEY="/c/Users/arnold/.ssh/id_ed25519"
HOST="root@77.216.213.105"
scp -o BatchMode=yes -i "$KEY" deploy/remote-answer-logs.sh "$HOST:/tmp/remote-answer-logs.sh"
ssh -o BatchMode=yes -i "$KEY" "$HOST" "sed -i 's/\r$//' /tmp/remote-answer-logs.sh && bash /tmp/remote-answer-logs.sh"
