ARG QWEN3_TTS_CPP_REPO=https://github.com/predict-woo/qwen3-tts.cpp.git
ARG QWEN3_TTS_CPP_REF=b9763a1af4e6f9de2ffabda0613e398727ab318e
FROM python:3.12-slim-bookworm@sha256:8a7e7cc04fd3e2bd787f7f24e22d5d119aa590d429b50c95dfe12b3abe52f48b
ARG QWEN3_TTS_CPP_REPO
ARG QWEN3_TTS_CPP_REF
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates git git-lfs \
    && rm -rf /var/lib/apt/lists/*
RUN git clone --recursive "${QWEN3_TTS_CPP_REPO}" /opt/qwen3-tts.cpp \
    && cd /opt/qwen3-tts.cpp \
    && git fetch --depth 1 origin "${QWEN3_TTS_CPP_REF}" \
    && git checkout FETCH_HEAD \
    && git submodule update --init --recursive
RUN python -m pip install --no-cache-dir --upgrade pip \
    && python -m pip install --no-cache-dir \
      huggingface_hub gguf torch safetensors numpy tqdm
COPY --chmod=755 docker/model-tools-entrypoint.sh /usr/local/bin/model-tools-entrypoint
WORKDIR /opt/qwen3-tts.cpp
ENTRYPOINT ["/usr/local/bin/model-tools-entrypoint"]
CMD ["--coreml", "off"]
