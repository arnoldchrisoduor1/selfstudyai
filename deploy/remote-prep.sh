#!/usr/bin/env bash
set -euo pipefail
mkdir -p /opt/selfstudy
docker cp ssai-api:/data/selfstudy.db /tmp/selfstudy-backup.db
python3 /tmp/remote-dump-config.py
# Keep only OpenRouter rows in the dump used for restore
python3 - <<'PY'
import json
from pathlib import Path
path = Path("/opt/selfstudy/ai_providers.json")
rows = json.loads(path.read_text(encoding="utf-8"))
keep = []
for row in rows:
    name = (row.get("name") or "").lower()
    kind = row.get("kind") or ""
    base = (row.get("base_url") or "").lower()
    if name == "openrouter" or (kind == "openai_compatible" and "openrouter" in base + name):
        keep.append(row)
path.write_text(json.dumps(keep, indent=2), encoding="utf-8")
print(f"openrouter_keep={len(keep)}")
for row in keep:
    print(row.get("name"), row.get("kind"), "has_key=", bool(row.get("api_key")))
PY
ls -la /opt/selfstudy
