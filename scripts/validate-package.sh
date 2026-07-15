#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

python3 - "$ROOT" <<'PY'
from pathlib import Path
import sys, yaml
root=Path(sys.argv[1])
required=[
 'README.md','plan.md','spec.md','todos.md','test.md','final.md','AGENTS.md',
 'compose.cpu.yml','compose.cuda.yml','openapi.yaml','gateway/Cargo.toml',
 'docker/app.cpu.Dockerfile','docker/app.cuda.Dockerfile','docker/model-tools.Dockerfile'
]
missing=[p for p in required if not (root/p).is_file()]
if missing: raise SystemExit('missing files: '+', '.join(missing))
for name in ['compose.cpu.yml','compose.cuda.yml','openapi.yaml']:
    yaml.safe_load((root/name).read_text(encoding='utf-8'))
manifest=(root/'PACKAGE_MANIFEST.txt').read_text(encoding='utf-8').splitlines()
missing=[p for p in manifest if p and not (root/p).is_file()]
if missing: raise SystemExit('manifest files missing: '+', '.join(missing))
empty=[p for p in manifest if p and (root/p).stat().st_size == 0]
if empty: raise SystemExit('empty manifest files: '+', '.join(empty))
print('YAML and required-file validation passed')
PY

for script in "$ROOT"/scripts/*.sh "$ROOT"/docker/*.sh; do
  sh -n "$script"
done

echo "Shell syntax validation passed"
