#!/usr/bin/env bash
docker logs ssai-api --since 6h 2>&1 | grep -Ei 'grade|answer|upstream|invalid|error' | tail -n 60
echo LOGS_DONE
