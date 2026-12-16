#!/usr/bin/env bash
# Copy owner from each source onto its topics and chunks.
# ssai-api must be stopped. Does not start it again.
set -euo pipefail
if docker ps -q -f name=^ssai-api$ | grep -q .; then
  echo "stop ssai-api first" >&2
  exit 1
fi
rm -f /tmp/ssai-now.db /tmp/ssai-now.db-wal /tmp/ssai-now.db-shm
docker cp ssai-api:/data/selfstudy.db /tmp/ssai-now.db
docker cp ssai-api:/data/selfstudy.db-wal /tmp/ssai-now.db-wal 2>/dev/null || true
docker cp ssai-api:/data/selfstudy.db-shm /tmp/ssai-now.db-shm 2>/dev/null || true
python3 - <<'PY'
import sqlite3
db = sqlite3.connect("/tmp/ssai-now.db")
db.execute("PRAGMA foreign_keys=OFF")
topics = db.execute(
    """
    UPDATE topics
    SET user_id = (SELECT user_id FROM sources WHERE sources.id = topics.source_id)
    WHERE user_id IS NULL
      AND source_id IN (SELECT id FROM sources WHERE user_id IS NOT NULL)
    """
).rowcount
chunks = db.execute(
    """
    UPDATE chunks
    SET user_id = (SELECT user_id FROM sources WHERE sources.id = chunks.source_id)
    WHERE user_id IS NULL
      AND source_id IN (SELECT id FROM sources WHERE user_id IS NOT NULL)
    """
).rowcount
db.commit()
db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
print("topics_updated", topics)
print("chunks_updated", chunks)
print("topics_by_user", list(db.execute("SELECT user_id, COUNT(*) FROM topics GROUP BY user_id")))
print("chunks_by_user", list(db.execute("SELECT user_id, COUNT(*) FROM chunks GROUP BY user_id")))
print("study_topics", list(db.execute("SELECT include_in_study, COUNT(*) FROM topics GROUP BY include_in_study")))
PY
docker cp /tmp/ssai-now.db ssai-api:/data/selfstudy.db
vol="$(docker inspect -f '{{ range .Mounts }}{{ if eq .Destination "/data" }}{{ .Name }}{{ end }}{{ end }}' ssai-api)"
docker run --rm -v "${vol}:/data" --entrypoint rm selfstudy-api:prod -f /data/selfstudy.db-wal /data/selfstudy.db-shm
echo "bound volume=$vol"
