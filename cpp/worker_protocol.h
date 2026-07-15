#pragma once

#include <cstddef>
#include <cstdint>
#include <string>
#include <vector>

namespace qwen3_tts::worker {

constexpr uint32_t protocol_magic = 0x51545453U;
constexpr uint16_t protocol_version = 1;
constexpr size_t request_header_size = 48;
constexpr size_t frame_header_size = 12;
constexpr uint32_t request_flag_reference = 1U;
constexpr uint32_t max_error_message_bytes = 4096;
constexpr uint32_t max_control_payload_bytes = 64 * 1024;

enum class request_kind : uint16_t {
    synthesize = 1,
    health = 2,
};

enum class frame_type : uint16_t {
    ready = 1,
    meta = 2,
    pcm = 3,
    done = 4,
    error = 5,
};

enum class error_code : uint32_t {
    invalid_request = 1,
    queue_full = 2,
    queue_timeout = 3,
    backend_unavailable = 4,
    backend_failed = 5,
    shutting_down = 6,
    protocol_error = 7,
};

struct request {
    request_kind kind = request_kind::health;
    std::string text;
    std::vector<int16_t> reference_pcm;
    uint32_t max_audio_tokens = 4096;
    uint32_t top_k = 50;
    uint32_t n_threads = 4;
    uint32_t language_id = 2055;
    uint32_t queue_timeout_ms = 60000;
    float temperature = 0.9f;
    float repetition_penalty = 1.05f;
};

struct ready_payload {
    bool loaded = false;
    uint32_t queue_depth = 0;
    uint32_t queue_capacity = 0;
    bool active = false;
    uint64_t completed_requests = 0;
};

struct meta_payload {
    uint32_t sample_rate = 24000;
    uint16_t channels = 1;
    uint16_t sample_format = 1; // signed 16-bit little-endian
    uint64_t sample_count = 0;
    uint64_t queue_wait_ms = 0;
    uint64_t synthesis_ms = 0;
};

struct frame {
    frame_type type = frame_type::error;
    std::vector<uint8_t> payload;
};

bool read_request(int fd, size_t max_text_bytes, size_t max_reference_samples,
                  request & out, std::string & error);
bool write_request(int fd, const request & value, std::string & error);

bool read_frame(int fd, uint32_t max_payload_bytes, frame & out, std::string & error);
bool write_ready_frame(int fd, const ready_payload & value);
bool write_meta_frame(int fd, const meta_payload & value);
bool write_pcm_frame(int fd, const uint8_t * data, uint32_t size);
bool write_done_frame(int fd);
bool write_error_frame(int fd, error_code code, const std::string & message);

} // namespace qwen3_tts::worker
