#include "worker_protocol.h"

#include <array>
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <cassert>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <string>

#include <sys/socket.h>
#include <unistd.h>

namespace {

void test_request_round_trip() {
    int sockets[2] = {-1, -1};
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);

    qwen3_tts::worker::request input;
    input.kind = qwen3_tts::worker::request_kind::synthesize;
    input.text = "你好，persistent worker";
    input.reference_pcm = {-32768, -1, 0, 1, 32767};
    input.max_audio_tokens = 512;
    input.top_k = 25;
    input.n_threads = 6;
    input.language_id = 2055;
    input.queue_timeout_ms = 12345;
    input.temperature = 0.25f;
    input.repetition_penalty = 1.1f;

    std::string error;
    assert(qwen3_tts::worker::write_request(sockets[0], input, error));
    qwen3_tts::worker::request output;
    assert(qwen3_tts::worker::read_request(sockets[1], 1024, 1024, output, error));
    assert(output.kind == input.kind);
    assert(output.text == input.text);
    assert(output.reference_pcm == input.reference_pcm);
    assert(output.max_audio_tokens == input.max_audio_tokens);
    assert(output.top_k == input.top_k);
    assert(output.n_threads == input.n_threads);
    assert(output.language_id == input.language_id);
    assert(output.queue_timeout_ms == input.queue_timeout_ms);
    assert(std::fabs(output.temperature - input.temperature) < 0.0001f);
    assert(std::fabs(output.repetition_penalty - input.repetition_penalty) < 0.0001f);
    close(sockets[0]);
    close(sockets[1]);
}

void test_frame_sequence() {
    int sockets[2] = {-1, -1};
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);

    qwen3_tts::worker::meta_payload meta;
    meta.sample_count = 4;
    meta.queue_wait_ms = 10;
    meta.synthesis_ms = 20;
    const std::array<uint8_t, 8> pcm = {0, 0, 1, 0, 0xff, 0x7f, 0, 0x80};
    assert(qwen3_tts::worker::write_meta_frame(sockets[0], meta));
    assert(qwen3_tts::worker::write_pcm_frame(sockets[0], pcm.data(), pcm.size()));
    assert(qwen3_tts::worker::write_done_frame(sockets[0]));

    std::string error;
    qwen3_tts::worker::frame frame;
    assert(qwen3_tts::worker::read_frame(sockets[1], 1024, frame, error));
    assert(frame.type == qwen3_tts::worker::frame_type::meta);
    assert(frame.payload.size() == 32);
    assert(qwen3_tts::worker::read_frame(sockets[1], 1024, frame, error));
    assert(frame.type == qwen3_tts::worker::frame_type::pcm);
    assert(frame.payload.size() == pcm.size());
    assert(std::memcmp(frame.payload.data(), pcm.data(), pcm.size()) == 0);
    assert(qwen3_tts::worker::read_frame(sockets[1], 1024, frame, error));
    assert(frame.type == qwen3_tts::worker::frame_type::done);
    assert(frame.payload.empty());
    close(sockets[0]);
    close(sockets[1]);
}

void test_rejects_invalid_magic() {
    int sockets[2] = {-1, -1};
    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    std::array<uint8_t, qwen3_tts::worker::request_header_size> zeros{};
    assert(send(sockets[0], zeros.data(), zeros.size(), 0) == static_cast<ssize_t>(zeros.size()));
    qwen3_tts::worker::request output;
    std::string error;
    assert(!qwen3_tts::worker::read_request(sockets[1], 1024, 1024, output, error));
    assert(error == "invalid request magic");
    close(sockets[0]);
    close(sockets[1]);
}

} // namespace

int main() {
    test_request_round_trip();
    test_frame_sequence();
    test_rejects_invalid_magic();
    std::puts("worker protocol tests passed");
    return 0;
}
