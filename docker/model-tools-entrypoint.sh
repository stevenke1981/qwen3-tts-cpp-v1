#!/bin/sh
set -eu

python scripts/setup_pipeline_models.py "$@"

if [ -n "${HOST_UID:-}" ] && [ -n "${HOST_GID:-}" ]; then
  chown -R "${HOST_UID}:${HOST_GID}" /opt/qwen3-tts.cpp/models 2>/dev/null || true
fi
