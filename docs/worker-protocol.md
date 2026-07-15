# Qwen3-TTS Worker Protocol v1

The V2 runtime uses a local Unix domain socket between the Rust gateway and a
single persistent C++ model worker. The socket is not exposed outside the
container. API callers cannot choose the socket, model path, executable path,
or filesystem paths.

## Byte order and limits

- Integer fields are unsigned big-endian values unless noted otherwise.
- Floating-point fields are IEEE-754 binary32 encoded as a big-endian `u32`.
- Text is UTF-8 and is bounded by the worker's `--max-text-bytes` setting.
- Reference audio is raw signed 16-bit little-endian mono PCM at 24 kHz.
- Frame payloads are bounded. PCM frames use at most the configured chunk size.

## Request header

Every request starts with a fixed 48-byte header:

| Offset | Size | Field |
|--------|------|-------|
| 0 | 4 | Magic `QTTS` (`0x51545453`) |
| 4 | 2 | Protocol version (`1`) |
| 6 | 2 | Kind: `1=synthesize`, `2=health` |
| 8 | 4 | Flags; bit 0 means reference PCM is present |
| 12 | 4 | UTF-8 text byte length |
| 16 | 4 | Reference PCM sample count |
| 20 | 4 | Maximum generated audio tokens |
| 24 | 4 | Top-k |
| 28 | 4 | Inference thread count |
| 32 | 4 | Codec language ID |
| 36 | 4 | Maximum queue wait in milliseconds |
| 40 | 4 | Temperature bits |
| 44 | 4 | Repetition-penalty bits |

The synthesize payload is `text_len` UTF-8 bytes followed by
`reference_samples * 2` PCM bytes. A health request has zeroed fields and no
payload.

## Response frames

Each frame starts with a 12-byte header:

| Offset | Size | Field |
|--------|------|-------|
| 0 | 4 | Magic `QTTS` |
| 4 | 2 | Protocol version (`1`) |
| 6 | 2 | Frame type |
| 8 | 4 | Payload byte length |

Frame types:

- `1 READY`: worker health and queue counters.
- `2 META`: sample rate, channel count, PCM format, total sample count, queue
  wait, and synthesis time.
- `3 PCM`: signed 16-bit little-endian mono PCM bytes.
- `4 DONE`: successful terminal frame with an empty payload.
- `5 ERROR`: error code followed by a bounded UTF-8 message.

The gateway does not send HTTP 200 until it receives `META`. For
`response_format=pcm` at speed 1.0, subsequent `PCM` frames are forwarded as a
bounded HTTP body stream. Other formats are written incrementally to a
temporary PCM file and converted with FFmpeg.

## Queue and lifecycle

- The worker loads one `Qwen3TTS` pipeline before binding the socket.
- One inference thread owns and uses the pipeline.
- The waiting queue is bounded by `--queue-capacity`; overflow is rejected
  immediately.
- Each request carries its queue timeout. Expired queued requests are rejected
  before inference begins.
- The default inference concurrency is exactly one.
- The gateway has a matching admission semaphore of queue capacity plus one;
  voice-clone uploads acquire it before multipart parsing and normalization.
- Bounded response channels apply `WORKER_CONNECT_TIMEOUT_SECS` as a per-chunk
  read/backpressure deadline so stalled clients release resources.
- Multipart field/chunk reads use the same idle deadline before normalization.
- A disconnected queued client is discarded when detected.
- The pinned upstream has no safe generation cancellation hook. Disconnecting
  during active synthesis stops response delivery but does not interrupt the
  current model call.

## Streaming boundary

Protocol v1 streams PCM in transport chunks and never buffers the complete
audio in the Rust gateway. The pinned upstream transformer and vocoder still
return a complete waveform after generation and decode. Therefore the first
PCM frame is emitted after synthesis completes. True incremental vocoder output
requires a future overlap/state-aware decoder API and must not be claimed by
this version.
