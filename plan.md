# Plan

## 目標
建立與先前 whisper.cpp ASR 開發包一致的工程交付方式，但將核心換成 Qwen3-TTS 的 GGML/GGUF C++ 推論。

## Phase 1 — 可用基線
- Rust Axum Gateway。
- qwen3-tts.cpp CLI adapter。
- 0.6B Base / tokenizer GGUF 模型準備流程。
- OpenAI-style `/v1/audio/speech`。
- Multipart voice clone。
- CPU Docker。

## Phase 2 — 部署能力
- CUDA Docker。
- MP3/Opus/AAC/FLAC/PCM output。
- Named reference voices。
- API key、limits、queue、timeout、health。
- non-root、read-only、tmpfs。

## Phase 3 — 驗證與文件
- Rust unit tests。
- Docker smoke tests。
- OpenAPI 與 k6。
- Windows PowerShell 與 POSIX shell scripts。
- 明確標記 upstream、授權與非 streaming 限制。

## V2
- [x] Fork/pin C++ runtime。
- [x] 將 pipeline 物件常駐記憶體。
- [x] Versioned Unix socket worker protocol。
- [x] Bounded request queue 與單工 inference thread。
- [x] Streaming PCM transport chunks 與 gateway backpressure。
- [x] Health queue metrics 與 startup supervision。
- [ ] 上游支援中斷後，加入 in-flight synthesis cancellation。
- [ ] 上游支援增量 decoder 後，加入 generation-time PCM streaming。
- [ ] Warmup 與 GPU memory telemetry。
- CustomVoice / VoiceDesign adapters，前提是 C++ runtime 完整支援。
