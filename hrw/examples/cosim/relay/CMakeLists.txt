# Build the relay. From the relay folder:
#
#   cmake -S . -B build && cmake --build build
#   ctest --test-dir build
#
# Needs a C++20 compiler, and Linux.

cmake_minimum_required(VERSION 3.20)
project(relay LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE RelWithDebInfo)
endif()
set(WARNINGS -Wall -Wextra -Wpedantic -Wconversion -Wshadow)

add_executable(relay main.cpp)
target_compile_options(relay PRIVATE ${WARNINGS})

enable_testing()
add_executable(test_relay test_relay.cpp)
target_compile_options(test_relay PRIVATE ${WARNINGS})
add_test(NAME relay COMMAND test_relay $<TARGET_FILE:relay>)
