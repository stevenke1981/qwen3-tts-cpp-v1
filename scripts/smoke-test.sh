#!/bin/sh
set -eu
BASE_URL="${BASE_URL:-http://127.0.0.1:8000}"
API_KEY="${API_KEY:-change-me}"
OUT="${OUT:-/tmp/qwen3-tts-smoke.wav}"

curl -fsS "$BASE_URL/health/live"; echo
curl -fsS "$BASE_URL/health/ready"; echo
curl -fsS "$BASE_URL/v1/models" -H "Authorization: Bearer $API_KEY"; echo
curl -fsS "$BASE_URL/v1/voices" -H "Authorization: Bearer $API_KEY"; echo
curl -fsS "$BASE_URL/v1/audio/speech" \
  -H "Authorization: Bearer $API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"model":"tts-1","input":"你好，這是 Qwen3 TTS C++ Docker 服務測試。","voice":"default","response_format":"wav"}' \
  -o "$OUT"
test -s "$OUT"
echo "Generated: $OUT ($(wc -c < "$OUT") bytes)"
