# Samples

Generated audio and private reference voices should not be committed.

Basic synthesis:

```bash
curl http://127.0.0.1:8000/v1/audio/speech \
  -H "Authorization: Bearer change-me" \
  -H "Content-Type: application/json" \
  -d '{"model":"tts-1","input":"你好，歡迎使用本地語音服務。","voice":"default","response_format":"wav"}' \
  -o speech.wav
```

Voice clone:

```bash
./scripts/voice-clone-test.sh ./my-authorized-reference.wav
```
