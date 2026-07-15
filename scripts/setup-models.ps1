$ErrorActionPreference = "Stop"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Image = "qwen3-tts-model-tools:v1"
$Repo = if ($env:QWEN3_TTS_CPP_REPO) { $env:QWEN3_TTS_CPP_REPO } else { "https://github.com/predict-woo/qwen3-tts.cpp.git" }
$Ref = if ($env:QWEN3_TTS_CPP_REF) { $env:QWEN3_TTS_CPP_REF } else { "b9763a1af4e6f9de2ffabda0613e398727ab318e" }
New-Item -ItemType Directory -Force -Path (Join-Path $Root "models") | Out-Null

docker build `
  -f (Join-Path $Root "docker/model-tools.Dockerfile") `
  --build-arg "QWEN3_TTS_CPP_REPO=$Repo" `
  --build-arg "QWEN3_TTS_CPP_REF=$Ref" `
  -t $Image `
  $Root

$ModelMount = "{0}:/opt/qwen3-tts.cpp/models" -f (Join-Path $Root "models")
docker run --rm `
  -e "HF_TOKEN=$($env:HF_TOKEN)" `
  -v $ModelMount `
  -v "qwen3-tts-hf-cache:/root/.cache/huggingface" `
  $Image --coreml off @args

Write-Host "Model setup finished. Expected files:"
Write-Host "  models/qwen3-tts-0.6b-f16.gguf"
Write-Host "  models/qwen3-tts-tokenizer-f16.gguf"
