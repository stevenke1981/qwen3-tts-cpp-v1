#!/bin/sh
set -eu

mkdir -p "${TEMP_DIR:-/tmp/tts-gateway}"

if [ "$#" -eq 0 ] || [ "$1" != "/usr/local/bin/qwen3-tts-gateway" ]; then
  exec "$@"
fi

worker="${QWEN3_TTS_WORKER:-/usr/local/bin/qwen3-tts-worker}"
socket="${QWEN3_TTS_WORKER_SOCKET:-/tmp/tts-gateway/qwen3-tts-worker.sock}"

if [ ! -x "$worker" ]; then
  echo "fatal: qwen3-tts-worker is missing" >&2
  exit 70
fi

export QWEN3_TTS_LOW_MEM="${LOW_MEM:-0}"

"$worker" \
  --model "${MODEL_DIR:-/models}" \
  --socket "$socket" \
  --queue-capacity "${WORKER_QUEUE_CAPACITY:-8}" \
  --max-text-bytes "${WORKER_MAX_TEXT_BYTES:-8192}" \
  --max-reference-samples "${WORKER_MAX_REFERENCE_SAMPLES:-720000}" \
  --pcm-chunk-samples "${WORKER_PCM_CHUNK_SAMPLES:-4096}" &
worker_pid=$!

start_timeout="${WORKER_START_TIMEOUT_SECS:-120}"
case "$start_timeout" in
  ''|*[!0-9]*)
    echo "fatal: WORKER_START_TIMEOUT_SECS must be a positive integer" >&2
    kill "$worker_pid" 2>/dev/null || true
    wait "$worker_pid" 2>/dev/null || true
    exit 64
    ;;
esac
if [ "$start_timeout" -eq 0 ]; then
  echo "fatal: WORKER_START_TIMEOUT_SECS must be a positive integer" >&2
  kill "$worker_pid" 2>/dev/null || true
  wait "$worker_pid" 2>/dev/null || true
  exit 64
fi
elapsed=0
while [ ! -S "$socket" ]; do
  if ! kill -0 "$worker_pid" 2>/dev/null; then
    wait "$worker_pid" || true
    echo "fatal: qwen3-tts-worker exited during startup" >&2
    exit 70
  fi
  if [ "$elapsed" -ge "$start_timeout" ]; then
    kill "$worker_pid" 2>/dev/null || true
    wait "$worker_pid" 2>/dev/null || true
    echo "fatal: qwen3-tts-worker startup timed out" >&2
    exit 70
  fi
  sleep 1
  elapsed=$((elapsed + 1))
done

"$@" &
gateway_pid=$!

shutdown() {
  trap - INT TERM HUP
  kill "$gateway_pid" "$worker_pid" 2>/dev/null || true
  wait "$gateway_pid" 2>/dev/null || true
  wait "$worker_pid" 2>/dev/null || true
}

trap 'shutdown; exit 130' INT
trap 'shutdown; exit 143' TERM HUP

while kill -0 "$gateway_pid" 2>/dev/null && kill -0 "$worker_pid" 2>/dev/null; do
  sleep 1
done

status=0
if ! kill -0 "$gateway_pid" 2>/dev/null; then
  wait "$gateway_pid" || status=$?
else
  wait "$worker_pid" || status=$?
fi
shutdown
exit "$status"
