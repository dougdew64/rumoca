# Build the tank-level controller. From the tank-level folder:
#
#   cmake -S controller -B build
#   cmake --build build
#   ctest --test-dir build        # the PI controller's, the socket's and the delay's tests
#
# Needs a C++20 compiler and FlatBuffers (Fedora: flatbuffers-compiler flatbuffers-devel).

cmake_minimum_required(VERSION 3.20)
project(tank_controller LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
# compile_commands.json in the build folder lets the editor's clangd see the real flags.
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE RelWithDebInfo)  # optimised, and still steppable in a debugger
endif()

find_package(flatbuffers CONFIG REQUIRED)
find_program(FLATC flatc REQUIRED)
# The library target's name depends on how FlatBuffers was packaged: Fedora ships only the
# shared library (flatbuffers::flatbuffers_shared), a source build gives the static one.
if(TARGET flatbuffers::flatbuffers)
  set(FLATBUFFERS_LIB flatbuffers::flatbuffers)
else()
  set(FLATBUFFERS_LIB flatbuffers::flatbuffers_shared)
endif()

# One schema, two outputs: the C++ header the controller includes, and the binary schema
# (tank.bfbs) Rumoca loads at run time. Both land in the build folder.
set(SCHEMA ${CMAKE_CURRENT_SOURCE_DIR}/../tank.fbs)
set(GENERATED_HEADER ${CMAKE_BINARY_DIR}/tank_generated.h)
set(BINARY_SCHEMA ${CMAKE_BINARY_DIR}/tank.bfbs)
add_custom_command(
  OUTPUT ${GENERATED_HEADER} ${BINARY_SCHEMA}
  COMMAND ${FLATC} --cpp -o ${CMAKE_BINARY_DIR} ${SCHEMA}
  COMMAND ${FLATC} --binary --schema -o ${CMAKE_BINARY_DIR} ${SCHEMA}
  DEPENDS ${SCHEMA}
  COMMENT "flatc: tank.fbs -> tank_generated.h and tank.bfbs")
add_custom_target(tank_schema DEPENDS ${GENERATED_HEADER} ${BINARY_SCHEMA})

set(WARNINGS -Wall -Wextra -Wpedantic -Wconversion -Wshadow)

add_executable(tank_controller main.cpp)
add_dependencies(tank_controller tank_schema)
target_include_directories(tank_controller PRIVATE ${CMAKE_BINARY_DIR})
target_link_libraries(tank_controller PRIVATE ${FLATBUFFERS_LIB})
target_compile_options(tank_controller PRIVATE ${WARNINGS})

enable_testing()
add_executable(test_pi_controller test_pi_controller.cpp)
target_compile_options(test_pi_controller PRIVATE ${WARNINGS})
add_test(NAME pi_controller COMMAND test_pi_controller)
add_executable(test_udp_socket test_udp_socket.cpp)
target_compile_options(test_udp_socket PRIVATE ${WARNINGS})
add_test(NAME udp_socket COMMAND test_udp_socket)
add_executable(test_delay_line test_delay_line.cpp)
target_compile_options(test_delay_line PRIVATE ${WARNINGS})
add_test(NAME delay_line COMMAND test_delay_line)
