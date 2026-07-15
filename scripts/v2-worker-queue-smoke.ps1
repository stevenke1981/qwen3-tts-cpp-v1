param(
  [string]$BaseUrl = $(if ($env:BASE_URL) { $env:BASE_URL } else { "http://127.0.0.1:8000" }),
  [string]$ApiKey = $(if ($env:API_KEY) { $env:API_KEY } else { "change-me" }),
  [ValidateRange(2, 4)]
  [int]$Concurrency = 2,
  [ValidateRange(1, 3600)]
  [int]$TimeoutSeconds = 180
)

$ErrorActionPreference = "Stop"
$headers = @{ Authorization = "Bearer $ApiKey" }
$body = @{
  model = "tts-1"
  input = "這是一個 V2 常駐模型工作佇列的並行驗證請求。"
  voice = "default"
  response_format = "pcm"
  temperature = 0
  top_k = 1
  max_tokens = 64
} | ConvertTo-Json -Compress

$jobs = 1..$Concurrency | ForEach-Object {
  Start-Job -ArgumentList $BaseUrl, $headers, $body, $_, $TimeoutSeconds -ScriptBlock {
    param($Url, $RequestHeaders, $RequestBody, $Index, $RequestTimeout)
    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $response = Invoke-WebRequest "$Url/v1/audio/speech" `
      -Method Post `
      -Headers $RequestHeaders `
      -ContentType "application/json" `
      -Body $RequestBody `
      -TimeoutSec $RequestTimeout
    $watch.Stop()
    [pscustomobject]@{
      request = $Index
      status = [int]$response.StatusCode
      bytes = [int64]$response.RawContentLength
      elapsed_ms = $watch.ElapsedMilliseconds
      backend = [string]$response.Headers["x-tts-backend"]
      streaming = [string]$response.Headers["x-tts-streaming"]
    }
  }
}

$peakQueueDepth = 0
$sawActiveWorker = $false
$deadline = (Get-Date).AddSeconds($TimeoutSeconds)
try {
  while ($jobs.State -contains "Running" -or $jobs.State -contains "NotStarted") {
    if ((Get-Date) -ge $deadline) { throw "Queue verification timed out after $TimeoutSeconds seconds" }
    $health = Invoke-RestMethod "$BaseUrl/health/ready" -TimeoutSec 5
    $peakQueueDepth = [Math]::Max($peakQueueDepth, [int]$health.queue_depth)
    $sawActiveWorker = $sawActiveWorker -or [bool]$health.active
    Start-Sleep -Milliseconds 200
    $jobs = Get-Job -Id $jobs.Id
  }

  $results = $jobs | Receive-Job -Wait -ErrorAction Stop
  $results | Sort-Object request | Format-Table -AutoSize

  if ($results.Count -ne $Concurrency) { throw "Expected $Concurrency completed requests" }
  if ($results.Where({ $_.status -ne 200 }).Count -ne 0) { throw "A request returned a non-200 status" }
  if ($results.Where({ $_.bytes -le 0 }).Count -ne 0) { throw "A request returned an empty body" }
  if ($results.Where({ $_.backend -ne "qwen3-tts.cpp-worker" }).Count -ne 0) { throw "Unexpected synthesis backend" }
  if ($results.Where({ $_.streaming -ne "pcm" }).Count -ne 0) { throw "PCM streaming header was not returned" }
  if (-not $sawActiveWorker) { throw "Health polling never observed an active worker" }
  if ($peakQueueDepth -lt 1) { throw "Health polling never observed a queued request" }

  Write-Host "Queue verification passed: peak_queue_depth=$peakQueueDepth active=$sawActiveWorker"
} finally {
  $jobs | Stop-Job -ErrorAction SilentlyContinue
  $jobs | Remove-Job -Force -ErrorAction SilentlyContinue
}
