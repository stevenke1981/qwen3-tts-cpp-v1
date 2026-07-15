# Named voices

Place authorized reference clips here as WAV files:

```text
voices/
├─ taiwan_female.wav
└─ narrator_male.wav
```

The filename stem becomes the API `voice` ID. IDs may contain only letters, numbers, `_`, and `-`.

Recommended reference clip:
- Clean single-speaker speech.
- No music or reverb.
- Approximately 3–15 seconds.
- The API normalizes it to mono 24 kHz PCM.

Only use voices you are authorized to clone.
