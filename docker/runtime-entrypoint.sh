#!/bin/sh
set -eu

mkdir -p "${TEMP_DIR:-/tmp/tts-gateway}"

if [ ! -x "${QWEN3_TTS_CLI:-/usr/local/bin/qwen3-tts-cli}" ]; then
  echo "fatal: qwen3-tts-cli is missing" >&2
  exit 70
fi

exec "$@"
