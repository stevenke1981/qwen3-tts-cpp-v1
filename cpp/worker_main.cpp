#include "worker_protocol.h"

#include "qwen3_tts.h"

#include <algorithm>
#include <atomic>
#include <cerrno>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <limits>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <csignal>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

namespace {

using clock_type = std::chrono::steady_clock;
using qwen3_tts::worker::error_code;
using qwen3_tts::worker::request_kind;

std::atomic<bool> signal_stop{false};
std::atomic<int> signal_listener{-1};

void handle_signal(int) {
    signal_stop.store(true);
    const int fd = signal_listener.exchange(-1);
    if (fd >= 0) {
        close(fd);
    }
}

struct options {
    std::string model_dir;
    std::string socket_path;
    size_t queue_capacity = 8;
    size_t max_text_bytes = 8192;
    size_t max_reference_samples = 720000;
    size_t pcm_chunk_samples = 4096;
};

void print_usage(const char * program) {
    fprintf(stderr,
            "Usage: %s --model DIR --socket PATH [options]\n"
            "  --queue-capacity N       Waiting requests, default 8\n"
            "  --max-text-bytes N       Maximum UTF-8 request bytes, default 8192\n"
            "  --max-reference-samples N Maximum 24 kHz PCM samples, default 720000\n"
            "  --pcm-chunk-samples N    Samples per response frame, default 4096\n",
            program);
}

bool parse_size(const char * value, size_t minimum, size_t maximum, size_t & out) {
    if (!value || value[0] == '\0' || value[0] == '-') {
        return false;
    }
    errno = 0;
    char * end = nullptr;
    const unsigned long long parsed = std::strtoull(value, &end, 10);
    if (errno != 0 || !end || *end != '\0' || parsed < minimum || parsed > maximum) {
        return false;
    }
    out = static_cast<size_t>(parsed);
    return true;
}

bool parse_options(int argc, char ** argv, options & out) {
    for (int index = 1; index < argc; ++index) {
        const std::string arg = argv[index];
        if (arg == "--help" || arg == "-h") {
            print_usage(argv[0]);
            std::exit(0);
        }
        if (index + 1 >= argc) {
            fprintf(stderr, "fatal: missing value for %s\n", arg.c_str());
            return false;
        }
        const char * value = argv[++index];
        if (arg == "--model") {
            out.model_dir = value;
        } else if (arg == "--socket") {
            out.socket_path = value;
        } else if (arg == "--queue-capacity") {
            if (!parse_size(value, 1, 1024, out.queue_capacity)) {
                fprintf(stderr, "fatal: invalid queue capacity\n");
                return false;
            }
        } else if (arg == "--max-text-bytes") {
            if (!parse_size(value, 1, 16 * 1024 * 1024, out.max_text_bytes)) {
                fprintf(stderr, "fatal: invalid max text bytes\n");
                return false;
            }
        } else if (arg == "--max-reference-samples") {
            if (!parse_size(value, 1, 24ULL * 60ULL * 60ULL * 1000ULL,
                            out.max_reference_samples)) {
                fprintf(stderr, "fatal: invalid max reference samples\n");
                return false;
            }
        } else if (arg == "--pcm-chunk-samples") {
            if (!parse_size(value, 256, 65536, out.pcm_chunk_samples)) {
                fprintf(stderr, "fatal: invalid PCM chunk size\n");
                return false;
            }
        } else {
            fprintf(stderr, "fatal: unknown argument %s\n", arg.c_str());
            return false;
        }
    }
    if (out.model_dir.empty() || out.socket_path.empty()) {
        fprintf(stderr, "fatal: --model and --socket are required\n");
        return false;
    }
    return true;
}

bool prepare_socket_path(const std::string & path) {
    struct stat status = {};
    if (lstat(path.c_str(), &status) == 0) {
        if (!S_ISSOCK(status.st_mode)) {
            fprintf(stderr, "fatal: refusing to remove non-socket path: %s\n", path.c_str());
            return false;
        }
        if (unlink(path.c_str()) != 0) {
            fprintf(stderr, "fatal: cannot remove stale socket: %s\n", std::strerror(errno));
            return false;
        }
    } else if (errno != ENOENT) {
        fprintf(stderr, "fatal: cannot inspect socket path: %s\n", std::strerror(errno));
        return false;
    }
    return true;
}

void set_socket_timeouts(int fd) {
    timeval receive_timeout{};
    receive_timeout.tv_sec = 10;
    timeval send_timeout{};
    send_timeout.tv_sec = 30;
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &receive_timeout, sizeof(receive_timeout));
    setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &send_timeout, sizeof(send_timeout));
}

bool client_disconnected(int fd) {
    uint8_t byte = 0;
    const ssize_t result = recv(fd, &byte, 1, MSG_PEEK | MSG_DONTWAIT);
    return result == 0 || (result < 0 && errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR);
}

struct job {
    int fd = -1;
    qwen3_tts::worker::request value;
    clock_type::time_point enqueued_at;
};

class active_scope {
public:
    explicit active_scope(std::atomic<bool> & active) : active_(active) {
        active_.store(true);
    }

    ~active_scope() {
        active_.store(false);
    }

    active_scope(const active_scope &) = delete;
    active_scope & operator=(const active_scope &) = delete;

private:
    std::atomic<bool> & active_;
};

class worker_server {
public:
    explicit worker_server(options settings) : settings_(std::move(settings)) {}

    ~worker_server() {
        stop();
    }

    bool run() {
        fprintf(stderr, "Loading persistent Qwen3-TTS models from %s\n", settings_.model_dir.c_str());
        if (!engine_.load_models(settings_.model_dir)) {
            fprintf(stderr, "fatal: model load failed: %s\n", engine_.get_error().c_str());
            return false;
        }
        if (!open_listener()) {
            return false;
        }
        inference_thread_ = std::thread([this] { inference_loop(); });
        fprintf(stderr, "qwen3-tts-worker ready on %s (queue=%zu, chunk_samples=%zu)\n",
                settings_.socket_path.c_str(), settings_.queue_capacity,
                settings_.pcm_chunk_samples);
        accept_loop();
        stop();
        return true;
    }

private:
    bool open_listener() {
        if (!prepare_socket_path(settings_.socket_path)) {
            return false;
        }
        if (settings_.socket_path.size() >= sizeof(sockaddr_un::sun_path)) {
            fprintf(stderr, "fatal: Unix socket path is too long\n");
            return false;
        }
        listener_ = socket(AF_UNIX, SOCK_STREAM, 0);
        if (listener_ < 0) {
            fprintf(stderr, "fatal: socket() failed: %s\n", std::strerror(errno));
            return false;
        }
        sockaddr_un address{};
        address.sun_family = AF_UNIX;
        std::memcpy(address.sun_path, settings_.socket_path.c_str(), settings_.socket_path.size() + 1);
        if (bind(listener_, reinterpret_cast<sockaddr *>(&address), sizeof(address)) != 0) {
            fprintf(stderr, "fatal: cannot bind worker socket: %s\n", std::strerror(errno));
            close(listener_);
            listener_ = -1;
            return false;
        }
        struct stat path_status = {};
        if (lstat(settings_.socket_path.c_str(), &path_status) != 0) {
            fprintf(stderr, "fatal: cannot verify ownership of worker socket: %s\n",
                    std::strerror(errno));
            close(listener_);
            listener_ = -1;
            return false;
        }
        if (!S_ISSOCK(path_status.st_mode)) {
            fprintf(stderr, "fatal: bound worker path is not a Unix socket\n");
            close(listener_);
            listener_ = -1;
            return false;
        }
        socket_dev_ = path_status.st_dev;
        socket_ino_ = path_status.st_ino;
        owns_socket_ = true;
        if (chmod(settings_.socket_path.c_str(), 0600) != 0 || listen(listener_, 64) != 0) {
            fprintf(stderr, "fatal: cannot configure worker socket: %s\n", std::strerror(errno));
            unlink_owned_socket();
            close(listener_);
            listener_ = -1;
            return false;
        }
        signal_listener.store(listener_);
        return true;
    }

    void accept_loop() {
        while (!stopping_.load() && !signal_stop.load()) {
            const int fd = accept(listener_, nullptr, nullptr);
            if (fd < 0) {
                if (errno == EINTR) {
                    continue;
                }
                if (stopping_.load() || signal_stop.load() || errno == EBADF) {
                    break;
                }
                fprintf(stderr, "warning: accept failed: %s\n", std::strerror(errno));
                continue;
            }
            set_socket_timeouts(fd);
            receive_client(fd);
        }
    }

    void receive_client(int fd) {
        qwen3_tts::worker::request request;
        std::string error;
        if (!qwen3_tts::worker::read_request(fd, settings_.max_text_bytes,
                                             settings_.max_reference_samples,
                                             request, error)) {
            qwen3_tts::worker::write_error_frame(fd, error_code::invalid_request, error);
            close(fd);
            return;
        }
        if (request.kind == request_kind::health) {
            qwen3_tts::worker::ready_payload ready;
            ready.loaded = engine_.is_loaded();
            {
                std::lock_guard<std::mutex> lock(queue_mutex_);
                ready.queue_depth = static_cast<uint32_t>(queue_.size());
            }
            ready.queue_capacity = static_cast<uint32_t>(settings_.queue_capacity);
            ready.active = active_.load();
            ready.completed_requests = completed_.load();
            qwen3_tts::worker::write_ready_frame(fd, ready);
            close(fd);
            return;
        }

        error_code rejection_code = error_code::protocol_error;
        const char * rejection_message = nullptr;
        bool queued = false;
        {
            std::lock_guard<std::mutex> lock(queue_mutex_);
            if (stopping_.load()) {
                rejection_code = error_code::shutting_down;
                rejection_message = "worker is shutting down";
            } else if (queue_.size() >= settings_.queue_capacity) {
                rejection_code = error_code::queue_full;
                rejection_message = "worker queue is full";
            } else {
                queue_.push_back(job{fd, std::move(request), clock_type::now()});
                queued = true;
            }
        }
        if (queued) {
            queue_cv_.notify_one();
            return;
        }
        qwen3_tts::worker::write_error_frame(fd, rejection_code, rejection_message);
        close(fd);
    }

    void inference_loop() {
        while (true) {
            job current;
            {
                std::unique_lock<std::mutex> lock(queue_mutex_);
                queue_cv_.wait(lock, [this] { return stopping_.load() || !queue_.empty(); });
                if (stopping_.load() && queue_.empty()) {
                    return;
                }
                current = std::move(queue_.front());
                queue_.pop_front();
            }
            process_job(current);
        }
    }

    void process_job(job & current) {
        const auto started = clock_type::now();
        const auto wait_ms = std::chrono::duration_cast<std::chrono::milliseconds>(
            started - current.enqueued_at).count();
        if (wait_ms > current.value.queue_timeout_ms) {
            qwen3_tts::worker::write_error_frame(current.fd, error_code::queue_timeout,
                                                 "worker queue timeout elapsed");
            close(current.fd);
            return;
        }
        if (client_disconnected(current.fd)) {
            close(current.fd);
            return;
        }

        active_scope active(active_);
        qwen3_tts::tts_params params;
        params.max_audio_tokens = static_cast<int32_t>(current.value.max_audio_tokens);
        params.temperature = current.value.temperature;
        params.top_k = static_cast<int32_t>(current.value.top_k);
        params.n_threads = static_cast<int32_t>(current.value.n_threads);
        params.repetition_penalty = current.value.repetition_penalty;
        params.language_id = static_cast<int32_t>(current.value.language_id);
        params.print_progress = false;
        params.print_timing = false;

        qwen3_tts::tts_result result;
        if (current.value.reference_pcm.empty()) {
            result = engine_.synthesize(current.value.text, params);
        } else {
            std::vector<float> samples(current.value.reference_pcm.size());
            for (size_t index = 0; index < samples.size(); ++index) {
                samples[index] = static_cast<float>(current.value.reference_pcm[index]) / 32768.0f;
            }
            result = engine_.synthesize_with_voice(current.value.text, samples.data(),
                                                   static_cast<int32_t>(samples.size()), params);
        }
        const auto finished = clock_type::now();
        if (!result.success || result.audio.empty()) {
            const std::string message = result.error_msg.empty() ? "synthesis returned no audio" : result.error_msg;
            qwen3_tts::worker::write_error_frame(current.fd, error_code::backend_failed, message);
            close(current.fd);
            return;
        }

        qwen3_tts::worker::meta_payload meta;
        meta.sample_rate = static_cast<uint32_t>(result.sample_rate);
        meta.sample_count = result.audio.size();
        meta.queue_wait_ms = static_cast<uint64_t>(std::max<int64_t>(wait_ms, 0));
        meta.synthesis_ms = static_cast<uint64_t>(std::chrono::duration_cast<std::chrono::milliseconds>(
            finished - started).count());
        bool connected = qwen3_tts::worker::write_meta_frame(current.fd, meta);

        std::vector<uint8_t> pcm(settings_.pcm_chunk_samples * 2U);
        for (size_t offset = 0; connected && offset < result.audio.size();
             offset += settings_.pcm_chunk_samples) {
            const size_t count = std::min(settings_.pcm_chunk_samples, result.audio.size() - offset);
            for (size_t index = 0; index < count; ++index) {
                const float clamped = std::max(-1.0f, std::min(1.0f, result.audio[offset + index]));
                const int32_t scaled = static_cast<int32_t>(std::lrint(clamped * 32767.0f));
                const int16_t sample = static_cast<int16_t>(std::max(-32768, std::min(32767, scaled)));
                uint16_t raw = 0;
                std::memcpy(&raw, &sample, sizeof(raw));
                pcm[index * 2U] = static_cast<uint8_t>(raw);
                pcm[index * 2U + 1U] = static_cast<uint8_t>(raw >> 8U);
            }
            connected = qwen3_tts::worker::write_pcm_frame(
                current.fd, pcm.data(), static_cast<uint32_t>(count * 2U));
        }
        if (connected) {
            qwen3_tts::worker::write_done_frame(current.fd);
        }
        close(current.fd);
        completed_.fetch_add(1);
    }

    void stop() {
        if (stopping_.exchange(true)) {
            return;
        }
        const int listener = listener_;
        listener_ = -1;
        const int registered_listener = signal_listener.exchange(-1);
        if (listener >= 0 && registered_listener == listener) {
            close(listener);
        }
        unlink_owned_socket();
        std::deque<job> pending;
        {
            std::lock_guard<std::mutex> lock(queue_mutex_);
            pending.swap(queue_);
        }
        for (job & queued : pending) {
            qwen3_tts::worker::write_error_frame(queued.fd, error_code::shutting_down,
                                                 "worker is shutting down");
            close(queued.fd);
        }
        queue_cv_.notify_all();
        if (inference_thread_.joinable()) {
            inference_thread_.join();
        }
    }

    void unlink_owned_socket() {
        if (!owns_socket_) {
            return;
        }
        struct stat path_status = {};
        if (lstat(settings_.socket_path.c_str(), &path_status) == 0) {
            if (path_status.st_dev == socket_dev_ && path_status.st_ino == socket_ino_) {
                if (unlink(settings_.socket_path.c_str()) != 0 && errno != ENOENT) {
                    fprintf(stderr, "warning: cannot remove worker socket: %s\n",
                            std::strerror(errno));
                }
            } else {
                fprintf(stderr, "warning: worker socket path changed; refusing to unlink it\n");
            }
        } else if (errno != ENOENT) {
            fprintf(stderr, "warning: cannot inspect worker socket during cleanup: %s\n",
                    std::strerror(errno));
        }
        owns_socket_ = false;
    }

    options settings_;
    qwen3_tts::Qwen3TTS engine_;
    int listener_ = -1;
    std::atomic<bool> stopping_{false};
    std::atomic<bool> active_{false};
    std::atomic<uint64_t> completed_{0};
    std::mutex queue_mutex_;
    std::condition_variable queue_cv_;
    std::deque<job> queue_;
    std::thread inference_thread_;
    bool owns_socket_ = false;
    dev_t socket_dev_ = 0;
    ino_t socket_ino_ = 0;
};

} // namespace

int main(int argc, char ** argv) {
    options settings;
    if (!parse_options(argc, argv, settings)) {
        print_usage(argv[0]);
        return 64;
    }
    std::signal(SIGINT, handle_signal);
    std::signal(SIGTERM, handle_signal);
    worker_server server(std::move(settings));
    return server.run() ? 0 : 70;
}
