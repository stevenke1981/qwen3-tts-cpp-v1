# Security

## Supported version
Only the latest `0.1.x` development package is maintained.

## Threat model
The public API accepts text and, for voice cloning, an audio upload. The service therefore treats all request fields and filenames as hostile.

## Controls
- Optional Bearer or `X-API-Key` authentication.
- Constant-time API-key comparison.
- Request-size, text-length, reference-duration, concurrency, queue, and execution time limits.
- No shell invocation; subprocess arguments are passed directly.
- Reference audio is decoded by FFmpeg into a controlled temporary WAV.
- Named voices are restricted to safe IDs and `.wav` files below `VOICES_DIR`.
- Runtime filesystems are read-only except an isolated tmpfs.
- Linux capabilities are dropped and `no-new-privileges` is enabled.

## Important upstream notice
This package does not vendor the community C++ runtime. The Docker build fetches it from a configurable repository. Review and pin its source and licensing before redistributing a compiled image.

## Voice-cloning responsibility
Only clone voices for which you have explicit authorization. Do not use the service for impersonation, fraud, harassment, or deceptive content. Add disclosure/watermarking appropriate to your deployment.
