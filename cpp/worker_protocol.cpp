#include "worker_protocol.h"

#include <algorithm>
#include <array>
#include <cerrno>
#include <cmath>
#include <cstring>
#include <limits>

#include <sys/socket.h>
#include <unistd.h>

namespace qwen3_tts::worker {
namespace {

uint16_t decode_u16(const uint8_t * data) {
    return static_cast<uint16_t>((static_cast<uint16_t>(data[0]) << 8U) |
                                 static_cast<uint16_t>(data[1]));
}

uint32_t decode_u32(const uint8_t * data) {
    return (static_cast<uint32_t>(data[0]) << 24U) |
           (static_cast<uint32_t>(data[1]) << 16U) |
           (static_cast<uint32_t>(data[2]) << 8U) |
           static_cast<uint32_t>(data[3]);
}

void encode_u16(uint8_t * data, uint16_t value) {
    data[0] = static_cast<uint8_t>(value >> 8U);
    data[1] = static_cast<uint8_t>(value);
}

void encode_u32(uint8_t * data, uint32_t value) {
    data[0] = static_cast<uint8_t>(value >> 24U);
    data[1] = static_cast<uint8_t>(value >> 16U);
    data[2] = static_cast<uint8_t>(value >> 8U);
    data[3] = static_cast<uint8_t>(value);
}

void encode_u64(uint8_t * data, uint64_t value) {
    encode_u32(data, static_cast<uint32_t>(value >> 32U));
    encode_u32(data + 4, static_cast<uint32_t>(value));
}

float decode_f32(const uint8_t * data) {
    const uint32_t bits = decode_u32(data);
    float value = 0.0f;
    std::memcpy(&value, &bits, sizeof(value));
    return value;
}

void encode_f32(uint8_t * data, float value) {
    uint32_t bits = 0;
    std::memcpy(&bits, &value, sizeof(bits));
    encode_u32(data, bits);
}

bool read_exact(int fd, uint8_t * data, size_t size, std::string & error) {
    size_t offset = 0;
    while (offset < size) {
        const ssize_t count = recv(fd, data + offset, size - offset, 0);
        if (count == 0) {
            error = "connection closed before message completed";
            return false;
        }
        if (count < 0) {
            if (errno == EINTR) {
                continue;
            }
            error = std::string("socket read failed: ") + std::strerror(errno);
            return false;
        }
        offset += static_cast<size_t>(count);
    }
    return true;
}

bool write_exact(int fd, const uint8_t * data, size_t size) {
    size_t offset = 0;
    while (offset < size) {
        const ssize_t count = send(fd, data + offset, size - offset, MSG_NOSIGNAL);
        if (count < 0) {
            if (errno == EINTR) {
                continue;
            }
            return false;
        }
        if (count == 0) {
            return false;
        }
        offset += static_cast<size_t>(count);
    }
    return true;
}

bool valid_utf8(const std::string & value) {
    const auto * bytes = reinterpret_cast<const uint8_t *>(value.data());
    size_t index = 0;
    while (index < value.size()) {
        const uint8_t first = bytes[index];
        size_t continuation = 0;
        uint32_t codepoint = 0;
        if (first <= 0x7fU) {
            if (first == 0) {
                return false;
            }
            ++index;
            continue;
        }
        if ((first & 0xe0U) == 0xc0U) {
            continuation = 1;
            codepoint = first & 0x1fU;
        } else if ((first & 0xf0U) == 0xe0U) {
            continuation = 2;
            codepoint = first & 0x0fU;
        } else if ((first & 0xf8U) == 0xf0U) {
            continuation = 3;
            codepoint = first & 0x07U;
        } else {
            return false;
        }
        if (index + continuation >= value.size()) {
            return false;
        }
        for (size_t offset = 1; offset <= continuation; ++offset) {
            const uint8_t next = bytes[index + offset];
            if ((next & 0xc0U) != 0x80U) {
                return false;
            }
            codepoint = (codepoint << 6U) | (next & 0x3fU);
        }
        const uint32_t minimum = continuation == 1 ? 0x80U : continuation == 2 ? 0x800U : 0x10000U;
        if (codepoint < minimum || codepoint > 0x10ffffU ||
            (codepoint >= 0xd800U && codepoint <= 0xdfffU)) {
            return false;
        }
        index += continuation + 1;
    }
    return true;
}

bool valid_language_id(uint32_t value) {
    switch (value) {
        case 2050:
        case 2053:
        case 2054:
        case 2055:
        case 2058:
        case 2061:
        case 2064:
        case 2069:
            return true;
        default:
            return false;
    }
}

bool write_frame(int fd, frame_type type, const uint8_t * payload, uint32_t size) {
    std::array<uint8_t, frame_header_size> header{};
    encode_u32(header.data(), protocol_magic);
    encode_u16(header.data() + 4, protocol_version);
    encode_u16(header.data() + 6, static_cast<uint16_t>(type));
    encode_u32(header.data() + 8, size);
    return write_exact(fd, header.data(), header.size()) &&
           (size == 0 || write_exact(fd, payload, size));
}

} // namespace

bool read_request(int fd, size_t max_text_bytes, size_t max_reference_samples,
                  request & out, std::string & error) {
    std::array<uint8_t, request_header_size> header{};
    if (!read_exact(fd, header.data(), header.size(), error)) {
        return false;
    }
    if (decode_u32(header.data()) != protocol_magic) {
        error = "invalid request magic";
        return false;
    }
    if (decode_u16(header.data() + 4) != protocol_version) {
        error = "unsupported protocol version";
        return false;
    }

    const uint16_t kind_raw = decode_u16(header.data() + 6);
    if (kind_raw != static_cast<uint16_t>(request_kind::synthesize) &&
        kind_raw != static_cast<uint16_t>(request_kind::health)) {
        error = "unsupported request kind";
        return false;
    }
    out = request{};
    out.kind = static_cast<request_kind>(kind_raw);

    const uint32_t flags = decode_u32(header.data() + 8);
    const uint32_t text_size = decode_u32(header.data() + 12);
    const uint32_t reference_samples = decode_u32(header.data() + 16);
    out.max_audio_tokens = decode_u32(header.data() + 20);
    out.top_k = decode_u32(header.data() + 24);
    out.n_threads = decode_u32(header.data() + 28);
    out.language_id = decode_u32(header.data() + 32);
    out.queue_timeout_ms = decode_u32(header.data() + 36);
    out.temperature = decode_f32(header.data() + 40);
    out.repetition_penalty = decode_f32(header.data() + 44);

    if (out.kind == request_kind::health) {
        if (flags != 0 || text_size != 0 || reference_samples != 0) {
            error = "health request must not include a payload";
            return false;
        }
        return true;
    }

    if ((flags & ~request_flag_reference) != 0) {
        error = "unknown request flags";
        return false;
    }
    if (text_size == 0 || text_size > max_text_bytes) {
        error = "text length is outside configured bounds";
        return false;
    }
    if (reference_samples > max_reference_samples) {
        error = "reference sample count exceeds configured limit";
        return false;
    }
    const bool has_reference = (flags & request_flag_reference) != 0;
    if (has_reference != (reference_samples > 0)) {
        error = "reference flag and sample count disagree";
        return false;
    }
    if (out.max_audio_tokens < 64 || out.max_audio_tokens > 32768 || out.top_k > 1000 ||
        out.n_threads == 0 || out.n_threads > 1024 || out.queue_timeout_ms == 0 ||
        !std::isfinite(out.temperature) || out.temperature < 0.0f || out.temperature > 2.0f ||
        !std::isfinite(out.repetition_penalty) || out.repetition_penalty < 0.5f ||
        out.repetition_penalty > 2.0f || !valid_language_id(out.language_id)) {
        error = "generation parameters are outside protocol bounds";
        return false;
    }

    out.text.resize(text_size);
    if (!read_exact(fd, reinterpret_cast<uint8_t *>(out.text.data()), text_size, error)) {
        return false;
    }
    if (!valid_utf8(out.text)) {
        error = "text is not valid non-NUL UTF-8";
        return false;
    }

    if (reference_samples > 0) {
        if (reference_samples > std::numeric_limits<size_t>::max() / 2U) {
            error = "reference payload size overflow";
            return false;
        }
        std::vector<uint8_t> bytes(static_cast<size_t>(reference_samples) * 2U);
        if (!read_exact(fd, bytes.data(), bytes.size(), error)) {
            return false;
        }
        out.reference_pcm.resize(reference_samples);
        for (size_t index = 0; index < out.reference_pcm.size(); ++index) {
            const uint16_t raw = static_cast<uint16_t>(bytes[index * 2U]) |
                                 static_cast<uint16_t>(bytes[index * 2U + 1U] << 8U);
            std::memcpy(&out.reference_pcm[index], &raw, sizeof(raw));
        }
    }
    return true;
}

bool write_request(int fd, const request & value, std::string & error) {
    if (value.text.size() > std::numeric_limits<uint32_t>::max() ||
        value.reference_pcm.size() > std::numeric_limits<uint32_t>::max()) {
        error = "request payload is too large";
        return false;
    }
    std::array<uint8_t, request_header_size> header{};
    encode_u32(header.data(), protocol_magic);
    encode_u16(header.data() + 4, protocol_version);
    encode_u16(header.data() + 6, static_cast<uint16_t>(value.kind));
    encode_u32(header.data() + 8, value.reference_pcm.empty() ? 0U : request_flag_reference);
    encode_u32(header.data() + 12, static_cast<uint32_t>(value.text.size()));
    encode_u32(header.data() + 16, static_cast<uint32_t>(value.reference_pcm.size()));
    encode_u32(header.data() + 20, value.max_audio_tokens);
    encode_u32(header.data() + 24, value.top_k);
    encode_u32(header.data() + 28, value.n_threads);
    encode_u32(header.data() + 32, value.language_id);
    encode_u32(header.data() + 36, value.queue_timeout_ms);
    encode_f32(header.data() + 40, value.temperature);
    encode_f32(header.data() + 44, value.repetition_penalty);
    if (!write_exact(fd, header.data(), header.size()) ||
        (!value.text.empty() && !write_exact(fd,
            reinterpret_cast<const uint8_t *>(value.text.data()), value.text.size()))) {
        error = "failed to write request header or text";
        return false;
    }
    if (!value.reference_pcm.empty()) {
        std::vector<uint8_t> bytes(value.reference_pcm.size() * 2U);
        for (size_t index = 0; index < value.reference_pcm.size(); ++index) {
            uint16_t raw = 0;
            std::memcpy(&raw, &value.reference_pcm[index], sizeof(raw));
            bytes[index * 2U] = static_cast<uint8_t>(raw);
            bytes[index * 2U + 1U] = static_cast<uint8_t>(raw >> 8U);
        }
        if (!write_exact(fd, bytes.data(), bytes.size())) {
            error = "failed to write reference PCM";
            return false;
        }
    }
    return true;
}

bool read_frame(int fd, uint32_t max_payload_bytes, frame & out, std::string & error) {
    std::array<uint8_t, frame_header_size> header{};
    if (!read_exact(fd, header.data(), header.size(), error)) {
        return false;
    }
    if (decode_u32(header.data()) != protocol_magic ||
        decode_u16(header.data() + 4) != protocol_version) {
        error = "invalid frame header";
        return false;
    }
    const uint16_t type_raw = decode_u16(header.data() + 6);
    if (type_raw < static_cast<uint16_t>(frame_type::ready) ||
        type_raw > static_cast<uint16_t>(frame_type::error)) {
        error = "unknown frame type";
        return false;
    }
    const uint32_t size = decode_u32(header.data() + 8);
    if (size > max_payload_bytes) {
        error = "frame payload exceeds configured limit";
        return false;
    }
    out.type = static_cast<frame_type>(type_raw);
    out.payload.resize(size);
    return size == 0 || read_exact(fd, out.payload.data(), size, error);
}

bool write_ready_frame(int fd, const ready_payload & value) {
    std::array<uint8_t, 24> payload{};
    encode_u32(payload.data(), value.loaded ? 1U : 0U);
    encode_u32(payload.data() + 4, value.queue_depth);
    encode_u32(payload.data() + 8, value.queue_capacity);
    encode_u32(payload.data() + 12, value.active ? 1U : 0U);
    encode_u64(payload.data() + 16, value.completed_requests);
    return write_frame(fd, frame_type::ready, payload.data(), payload.size());
}

bool write_meta_frame(int fd, const meta_payload & value) {
    std::array<uint8_t, 32> payload{};
    encode_u32(payload.data(), value.sample_rate);
    encode_u16(payload.data() + 4, value.channels);
    encode_u16(payload.data() + 6, value.sample_format);
    encode_u64(payload.data() + 8, value.sample_count);
    encode_u64(payload.data() + 16, value.queue_wait_ms);
    encode_u64(payload.data() + 24, value.synthesis_ms);
    return write_frame(fd, frame_type::meta, payload.data(), payload.size());
}

bool write_pcm_frame(int fd, const uint8_t * data, uint32_t size) {
    return size > 0 && write_frame(fd, frame_type::pcm, data, size);
}

bool write_done_frame(int fd) {
    return write_frame(fd, frame_type::done, nullptr, 0);
}

bool write_error_frame(int fd, error_code code, const std::string & message) {
    const size_t message_size = std::min<size_t>(message.size(), max_error_message_bytes);
    std::vector<uint8_t> payload(4U + message_size);
    encode_u32(payload.data(), static_cast<uint32_t>(code));
    if (message_size > 0) {
        std::memcpy(payload.data() + 4, message.data(), message_size);
    }
    return write_frame(fd, frame_type::error, payload.data(), static_cast<uint32_t>(payload.size()));
}

} // namespace qwen3_tts::worker
