#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
IMAGE="qwen3-tts-model-tools:v1"
REPO="${QWEN3_TTS_CPP_REPO:-https://github.com/predict-woo/qwen3-tts.cpp.git}"
REF="${QWEN3_TTS_CPP_REF:-b9763a1af4e6f9de2ffabda0613e398727ab318e}"
mkdir -p "$ROOT/models"

docker build \
  -f "$ROOT/docker/model-tools.Dockerfile" \
  --build-arg "QWEN3_TTS_CPP_REPO=$REPO" \
  --build-arg "QWEN3_TTS_CPP_REF=$REF" \
  -t "$IMAGE" \
  "$ROOT"

HOST_UID="$(id -u 2>/dev/null || echo 0)"
HOST_GID="$(id -g 2>/dev/null || echo 0)"
docker run --rm \
  -e HF_TOKEN="${HF_TOKEN:-}" \
  -e HOST_UID="$HOST_UID" \
  -e HOST_GID="$HOST_GID" \
  -e HOME=/root \
  -v "$ROOT/models:/opt/qwen3-tts.cpp/models" \
  -v qwen3-tts-hf-cache:/root/.cache/huggingface \
  "$IMAGE" --coreml off "$@"

echo "Model setup finished. Expected files:"
echo "  $ROOT/models/qwen3-tts-0.6b-f16.gguf"
echo "  $ROOT/models/qwen3-tts-tokenizer-f16.gguf"
