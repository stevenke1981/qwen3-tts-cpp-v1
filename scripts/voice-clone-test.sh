#!/bin/sh
set -eu
if [ "$#" -lt 1 ]; then
  echo "usage: $0 reference-audio [output.wav]" >&2
  exit 64
fi
BASE_URL="${BASE_URL:-http://127.0.0.1:8000}"
API_KEY="${API_KEY:-change-me}"
REFERENCE=$1
OUT=${2:-/tmp/qwen3-tts-clone.wav}
curl -fsS "$BASE_URL/v1/audio/voice-clones" \
  -H "Authorization: Bearer $API_KEY" \
  -F "reference_audio=@$REFERENCE" \
  -F "input=你好，這是一段經過授權的聲音複製測試。" \
  -F "model=tts-1" \
  -F "response_format=wav" \
  -o "$OUT"
test -s "$OUT"
echo "Generated: $OUT"
