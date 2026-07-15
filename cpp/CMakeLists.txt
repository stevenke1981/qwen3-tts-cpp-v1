cmake_minimum_required(VERSION 3.14)
project(qwen3-tts-worker VERSION 0.2.0 LANGUAGES CXX)

if(NOT UNIX)
    message(FATAL_ERROR "qwen3-tts-worker currently requires Unix domain sockets")
endif()

if(NOT DEFINED QWEN3_TTS_SOURCE_DIR)
    message(FATAL_ERROR "QWEN3_TTS_SOURCE_DIR must point to the pinned qwen3-tts.cpp checkout")
endif()

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
find_package(Threads REQUIRED)

add_subdirectory("${QWEN3_TTS_SOURCE_DIR}" qwen3-tts-upstream)

add_library(qwen3_tts_worker_protocol STATIC
    worker_protocol.cpp
)
target_include_directories(qwen3_tts_worker_protocol PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}
)
target_compile_options(qwen3_tts_worker_protocol PRIVATE
    -Wall -Wextra -Wpedantic -Werror
)

add_executable(qwen3-tts-worker
    worker_main.cpp
)
target_include_directories(qwen3-tts-worker PRIVATE
    ${QWEN3_TTS_SOURCE_DIR}/src
)
target_link_libraries(qwen3-tts-worker PRIVATE
    qwen3_tts_worker_protocol
    qwen3_tts
    Threads::Threads
)
target_compile_options(qwen3-tts-worker PRIVATE
    -Wall -Wextra -Wpedantic -Werror
)

enable_testing()
add_executable(test_worker_protocol
    tests/test_worker_protocol.cpp
)
target_link_libraries(test_worker_protocol PRIVATE
    qwen3_tts_worker_protocol
    Threads::Threads
)
target_compile_options(test_worker_protocol PRIVATE
    -Wall -Wextra -Wpedantic -Werror
)
add_test(NAME worker_protocol_test COMMAND test_worker_protocol)
