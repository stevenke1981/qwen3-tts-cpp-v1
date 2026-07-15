ARG CUDA_VERSION=12.8.1
ARG QWEN3_TTS_CPP_REPO=https://github.com/predict-woo/qwen3-tts.cpp.git
ARG QWEN3_TTS_CPP_REF=b9763a1af4e6f9de2ffabda0613e398727ab318e

FROM nvidia/cuda:${CUDA_VERSION}-devel-ubuntu24.04@sha256:520292dbb4f755fd360766059e62956e9379485d9e073bbd2f6e3c20c270ed66 AS cpp-builder
ARG QWEN3_TTS_CPP_REPO
ARG QWEN3_TTS_CPP_REF
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential ca-certificates cmake git ninja-build pkg-config \
    && rm -rf /var/lib/apt/lists/*
RUN [ -e /usr/local/cuda/lib64/stubs/libcuda.so.1 ] \
    || ln -s libcuda.so /usr/local/cuda/lib64/stubs/libcuda.so.1
RUN git clone --recursive "${QWEN3_TTS_CPP_REPO}" /src/qwen3-tts.cpp \
    && cd /src/qwen3-tts.cpp \
    && git fetch --depth 1 origin "${QWEN3_TTS_CPP_REF}" \
    && git checkout FETCH_HEAD \
    && git submodule update --init --recursive
RUN cmake -S /src/qwen3-tts.cpp/ggml -B /src/qwen3-tts.cpp/ggml/build -G Ninja \
      -DCMAKE_BUILD_TYPE=Release \
      -DBUILD_SHARED_LIBS=ON \
      -DGGML_NATIVE=OFF \
      -DGGML_CUDA=ON \
      -DGGML_BUILD_TESTS=OFF \
      -DGGML_BUILD_EXAMPLES=OFF \
      -DCMAKE_EXE_LINKER_FLAGS=-Wl,-rpath-link,/usr/local/cuda/lib64/stubs \
    && cmake --build /src/qwen3-tts.cpp/ggml/build --parallel
COPY cpp /src/qwen3-tts-worker
RUN cmake -S /src/qwen3-tts-worker -B /src/qwen3-tts-worker/build -G Ninja \
      -DCMAKE_BUILD_TYPE=Release \
      -DQWEN3_TTS_SOURCE_DIR=/src/qwen3-tts.cpp \
      -DCMAKE_EXE_LINKER_FLAGS=-Wl,-rpath-link,/usr/local/cuda/lib64/stubs \
    && cmake --build /src/qwen3-tts-worker/build \
      --target test_worker_protocol qwen3-tts-worker qwen3-tts-cli --parallel \
    && ctest --test-dir /src/qwen3-tts-worker/build -R worker_protocol_test --output-on-failure \
    && mkdir -p /out/bin /out/lib \
    && cp /src/qwen3-tts-worker/build/qwen3-tts-worker /out/bin/ \
    && cp /src/qwen3-tts-worker/build/qwen3-tts-upstream/qwen3-tts-cli /out/bin/ \
    && find /src/qwen3-tts.cpp/ggml/build -type f -name '*.so*' -exec cp -L {} /out/lib/ \;

FROM rust:1.85-bookworm@sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4 AS rust-builder
WORKDIR /build
COPY gateway/Cargo.toml gateway/rustfmt.toml ./
COPY gateway/Cargo.lock ./
COPY gateway/src ./src
RUN cargo test --release --locked && cargo build --release --locked

FROM nvidia/cuda:${CUDA_VERSION}-runtime-ubuntu24.04@sha256:ebef3c171eeef0298e4eb2e4be843105edf3b8b0ac45e0b43acee358e8046867 AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl ffmpeg libgomp1 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=cpp-builder /out/bin/qwen3-tts-cli /usr/local/bin/qwen3-tts-cli
COPY --from=cpp-builder /out/bin/qwen3-tts-worker /usr/local/bin/qwen3-tts-worker
COPY --from=cpp-builder /out/lib/ /usr/local/lib/
COPY --from=rust-builder /build/target/release/qwen3-tts-gateway /usr/local/bin/qwen3-tts-gateway
COPY --chmod=755 docker/runtime-entrypoint.sh /usr/local/bin/runtime-entrypoint
RUN ldconfig \
    && useradd --create-home --uid 10001 tts \
    && mkdir -p /models /voices /tmp/tts-gateway \
    && chown -R tts:tts /tmp/tts-gateway
ENV LD_LIBRARY_PATH=/usr/local/lib \
    HOME=/tmp \
    QWEN3_TTS_WORKER=/usr/local/bin/qwen3-tts-worker \
    QWEN3_TTS_WORKER_SOCKET=/tmp/tts-gateway/qwen3-tts-worker.sock \
    MODEL_DIR=/models \
    VOICES_DIR=/voices \
    TEMP_DIR=/tmp/tts-gateway
USER 10001:10001
EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/runtime-entrypoint"]
CMD ["/usr/local/bin/qwen3-tts-gateway"]
