# Models

Do not commit model weights.

Run:

```bash
./scripts/setup-models.sh
```

or Windows PowerShell:

```powershell
.\scripts\setup-models.ps1
```

The runtime expects these files by default:

- `qwen3-tts-0.6b-f16.gguf`
- `qwen3-tts-tokenizer-f16.gguf`

The conversion process downloads the official `Qwen/Qwen3-TTS-12Hz-0.6B-Base` checkpoint and creates the C++ runtime artifacts. It may require several gigabytes of disk space and significant RAM.

Override filenames in `.env` only when the selected upstream runtime actually supports those artifacts.
