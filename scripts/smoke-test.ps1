$ErrorActionPreference = "Stop"
$BaseUrl = if ($env:BASE_URL) { $env:BASE_URL } else { "http://127.0.0.1:8000" }
$ApiKey = if ($env:API_KEY) { $env:API_KEY } else { "change-me" }
$Out = if ($env:OUT) { $env:OUT } else { Join-Path $env:TEMP "qwen3-tts-smoke.wav" }
$Headers = @{ Authorization = "Bearer $ApiKey" }

Invoke-RestMethod "$BaseUrl/health/live" | ConvertTo-Json
Invoke-RestMethod "$BaseUrl/health/ready" | ConvertTo-Json
Invoke-RestMethod "$BaseUrl/v1/models" -Headers $Headers | ConvertTo-Json -Depth 5
Invoke-RestMethod "$BaseUrl/v1/voices" -Headers $Headers | ConvertTo-Json -Depth 5
$Body = @{
  model = "tts-1"
  input = "你好，這是 Qwen3 TTS C++ Docker 服務測試。"
  voice = "default"
  response_format = "wav"
} | ConvertTo-Json
Invoke-WebRequest "$BaseUrl/v1/audio/speech" -Method Post -Headers $Headers -ContentType "application/json" -Body $Body -OutFile $Out
if ((Get-Item $Out).Length -le 0) { throw "Generated file is empty" }
Write-Host "Generated: $Out ($((Get-Item $Out).Length) bytes)"
