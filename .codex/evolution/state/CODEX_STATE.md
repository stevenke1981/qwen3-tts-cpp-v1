# CODEX_STATE

## Objective
Implement and deliver V2 persistent C++ Qwen3-TTS worker/server support with a bounded request queue and streaming PCM chunks, then commit and push.

## Completed
- Read repository instructions and V1/V2 planning documents.
- Confirmed clean Git baseline and authenticated GitHub remote.
- Created task_plan.md, findings.md, and progress.md.
- Indexed the gateway and pinned upstream codebases.
- Defined the Unix-socket worker protocol, queue ownership, PCM framing, and known streaming boundary.
- Implemented the C++ protocol library, persistent worker, bounded queue, health frames, PCM chunk frames, and model-free protocol tests.
- Added the Rust worker client, worker-owned admission, PCM HTTP streaming, converted-format collection, and worker health readiness.
- Integrated the worker build into CPU/CUDA Dockerfiles and added supervised worker/gateway startup.
- Built the CPU V2 image and passed C++ protocol tests, readiness, four real PCM requests, bounded queue observation, and one-time model-load verification.
- Updated V2 specification, plan, README, OpenAPI, version, and changelog.
- Integrated `luna_max` socket/PCM review fixes and a final independent code review.
- Added gateway admission before multipart parsing, bounded FFmpeg decode/probe, named-voice canonical confinement, bounded response channels, and downstream idle deadlines.
- Built final CPU/CUDA images and passed real CPU queue plus CUDA0 synthesis smoke tests.

## Pending
- None after the authenticated Git delivery workflow completes.

## Current blockers
- True first-audio-before-synthesis-completes is not supported by the pinned decoder; protocol v1 will transport-stream the completed waveform honestly.

## Verification status
- Baseline repository is clean at `b11d8b1` before this task.
- Windows-native Rust Clippy with warnings denied passed.
- Windows-native Rust tests passed: 8/8.
- CPU image build passed, including the Linux C++ build and protocol ctest 1/1.
- CPU worker served four real deterministic PCM requests with exactly one model load.
- Concurrent smoke observed one active request and queue depth 1.
- Final CPU image: `sha256:3c2e4b88aa7091feb759b8e38e98806da74b635aaf0de687762a834f510c8dd8`.
- Final CUDA image: `sha256:ee329ef93ff0c3f1aa0d7a397a220b08fbac3b097ff6b68afd343ff0dfa9c7eb`.
- Linux image-builder Rust tests passed 10/10 and C++ protocol ctest passed 1/1.

## Next exact action
Commit the verified tree, push the delivery branch, and verify the remote ref.
