# Qwen3-TTS C++ Docker Gateway V1

這是一套依照 `whisper.cpp + Rust Gateway` 包裝思路設計的 **Qwen3-TTS 本地語音合成開發包**：

```text
Client
  │ OpenAI-style HTTP API
  ▼
Rust Axum Gateway
  ├─ API Key / limits / queue / validation
  ├─ named voices / temporary reference audio
  └─ FFmpeg output conversion
  ▼
qwen3-tts.cpp CLI (GGML/GGUF)
  ▼
Qwen3-TTS 0.6B Base + 12Hz tokenizer
```

> `whisper.cpp` 本身只能做 ASR，不能產生語音。本專案使用相同的 GGML/GGUF、C++、CPU/GPU 本地推論理念，實際 TTS 後端是社群 `qwen3-tts.cpp`。

## V1 功能

- C++17 / GGML / GGUF 推論，runtime image 不含 Python 或 PyTorch。
- `POST /v1/audio/speech`，接近 OpenAI Audio Speech API。
- `POST /v1/audio/voice-clones`，上傳授權參考音訊進行聲音複製。
- `GET /v1/models`、`GET /v1/voices`。
- WAV、MP3、Opus、AAC、FLAC、24 kHz mono PCM。
- 0.25×–4×輸出速度後處理。
- CPU/OpenBLAS 與 NVIDIA CUDA Docker Image。
- API Key、文字/檔案/時長限制、單工佇列、逾時、隨機暫存路徑。
- non-root、read-only root filesystem、tmpfs、capabilities drop。
- OpenAPI、CI、Shell/PowerShell scripts、k6 smoke test。

## 重要限制

1. 選用的社群 C++ 後端目前是 **CLI**，每次請求會啟動一次程序並重新載入模型，因此第一個版本偏向離線、低併發服務，不是真正的低延遲 streaming server。
2. V1 聚焦 `Qwen3-TTS-12Hz-0.6B-Base` 與聲音複製；官方 CustomVoice、VoiceDesign 等模型的完整能力並未假裝成已支援。
3. Docker build 預設固定上游 commit `b9763a1af4e6f9de2ffabda0613e398727ab318e`，升級前必須重新建置並執行 CPU/CUDA 驗證。
4. 此開發包不內含社群 C++ runtime 原始碼；該上游在固定版本尚未提供明確 LICENSE，因此產生的映像僅供本機驗證，不可發布或再散布。

## 需求

- Docker Engine 24+ 與 Docker Compose v2。
- Windows 10 可改用 WSLC 2.9.3+；本專案已依 `WSLC_AGENT_GUIDE.md` 實測。
- 模型轉換建議至少 16 GB RAM 與足夠磁碟空間。
- CUDA 版本需要 NVIDIA Driver 與 NVIDIA Container Toolkit。

## 1. 解壓縮與設定

```powershell
Expand-Archive .\qwen3-tts-cpp-v1.zip
cd .\qwen3-tts-cpp-v1
Copy-Item .env.example .env
```

請先修改 `.env` 的：

```dotenv
API_KEY=請換成長隨機字串
THREADS=實體核心數
DEFAULT_LANGUAGE=zh
QWEN3_TTS_CPP_REF=b9763a1af4e6f9de2ffabda0613e398727ab318e
```

## 2. 下載與轉換模型

Windows PowerShell：

```powershell
.\scripts\setup-models.ps1
```

Linux/macOS：

```bash
./scripts/setup-models.sh
```

預期產生：

```text
models/qwen3-tts-0.6b-f16.gguf
models/qwen3-tts-tokenizer-f16.gguf
```

模型準備容器會使用 Python/PyTorch，但正式 runtime image 不包含它們。

## 3. 啟動 CPU 版本

```powershell
docker compose -f compose.cpu.yml up -d --build
```

健康檢查：

```powershell
Invoke-RestMethod http://127.0.0.1:8000/health/ready
```

## 4. 啟動 CUDA 版本

```powershell
docker compose -f compose.cuda.yml up -d --build
```

確認日誌中的 GGML backend 選擇：

```powershell
docker compose -f compose.cuda.yml logs -f
```

### Windows 10 / WSLC 建置

沒有 Docker CLI 時，可直接用相同 Dockerfile 建立 OCI 映像：

```powershell
wslc build -f docker/model-tools.Dockerfile -t qwen3-tts-model-tools:v1 .
wslc build -f docker/app.cpu.Dockerfile -t qwen3-tts-cpp:v1-cpu .
wslc build -f docker/app.cuda.Dockerfile -t qwen3-tts-cpp:v1-cuda .
wslc image inspect qwen3-tts-cpp:v1-cpu
wslc image inspect qwen3-tts-cpp:v1-cuda
```

GPU passthrough smoke：

```powershell
wslc run --rm --gpus all qwen3-tts-cpp:v1-cuda nvidia-smi
```

WSLC 仍為預覽功能；Compose 的 `read_only`、`cap_drop` 等部署限制仍應在
Docker Engine / Compose 環境另行驗證。

## 5. 產生中文語音

```powershell
$Headers = @{ Authorization = "Bearer change-me" }
$Body = @{
  model = "tts-1"
  input = "你好，這是使用 Qwen3 TTS C++ 產生的語音。"
  voice = "default"
  response_format = "wav"
  speed = 1.0
} | ConvertTo-Json

Invoke-WebRequest `
  http://127.0.0.1:8000/v1/audio/speech `
  -Method Post `
  -Headers $Headers `
  -ContentType "application/json" `
  -Body $Body `
  -OutFile speech.wav
```

## 6. 使用固定的授權聲音

把參考 WAV 放入：

```text
voices/my_voice.wav
```

重新建立或啟動容器後查詢：

```bash
curl http://127.0.0.1:8000/v1/voices \
  -H "Authorization: Bearer change-me"
```

請求中的 `voice` 設為 `my_voice`。

## 7. 臨時聲音複製

```bash
curl http://127.0.0.1:8000/v1/audio/voice-clones \
  -H "Authorization: Bearer change-me" \
  -F "reference_audio=@authorized-reference.wav" \
  -F "input=這是一段聲音複製測試。" \
  -F "model=tts-1" \
  -F "response_format=wav" \
  -o cloned.wav
```

## 目錄

```text
qwen3-tts-cpp-v1/
├─ gateway/                  Rust Axum API
├─ docker/                   CPU、CUDA、模型工具 Image
├─ models/                   GGUF 模型掛載點
├─ voices/                   授權參考聲音
├─ scripts/                  Windows/Linux 操作腳本
├─ tests/                    k6 測試
├─ compose.cpu.yml
├─ compose.cuda.yml
├─ openapi.yaml
├─ plan.md
├─ spec.md
├─ todos.md
├─ test.md
└─ final.md
```

## V2 建議

V2 應直接在 C++ 層加入常駐模型 worker/server，提供 request queue 與 streaming PCM chunks，避免每個請求重新載入模型。完成該層之前，不建議把本版宣稱為即時 TTS。
