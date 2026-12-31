// Tests for UdpSocket, with no Rumoca: a failed constructor leaves nothing open, and what
// ends a wait. Run with `ctest --test-dir build`. The CHECK macro is test_pi_controller.cpp's.

#include <signal.h>
#include <unistd.h>

#include <array>
#include <chrono>
#include <csignal>
#include <iostream>
#include <stdexcept>

#include "udp_socket.hpp"

namespace {

int failures = 0;

#define CHECK(condition)                                                              \
    do {                                                                              \
        if (!(condition)) {                                                           \
            std::cerr << __FILE__ << ':' << __LINE__ << ": failed: " #condition "\n"; \
            ++failures;                                                               \
        }                                                                             \
    } while (false)

// Not the tank's ports, so the tests can run beside a co-simulation.
constexpr std::uint16_t kHere = 42420;
constexpr std::uint16_t kNobody = 42440;

volatile std::sig_atomic_t stop = 0;
extern "C" void set_stop(int) { stop = 1; }
extern "C" void do_nothing(int) {}

// SIGALRM arrives after one second, while receive() waits.
void alarm_in_one_second(void (*handler)(int)) {
    struct sigaction action {};
    action.sa_handler = handler;
    ::sigaction(SIGALRM, &action, nullptr);
    ::alarm(1);
}

// The kernel hands out the lowest free descriptor, so a leak would raise the next one.
int next_descriptor() {
    const int fd = ::dup(STDERR_FILENO);
    ::close(fd);
    return fd;
}

void a_failed_constructor_leaves_nothing_open() {
    const int before = next_descriptor();
    for (const auto& [listen, send] : {std::pair{"nonsense", "127.0.0.1"},
                                       std::pair{"127.0.0.1", "nonsense"}}) {
        bool threw = false;
        try {
            UdpSocket socket(listen, kHere, send, kNobody);
        } catch (const std::runtime_error&) {
            threw = true;
        }
        CHECK(threw);
        CHECK(next_descriptor() == before);
    }
}

void a_refused_send_ends_the_wait_at_once() {
    UdpSocket socket("127.0.0.1", kHere, "127.0.0.1", kNobody);
    std::array<std::uint8_t, 8> buffer{};
    socket.send(buffer);
    CHECK(!socket.receive(buffer, std::chrono::milliseconds(0), stop));  // 0: for ever
    CHECK(socket.refused());
}

// Any signal interrupts recv. One that sets the flag ends the wait; any other must not.
void only_a_signal_that_sets_stop_ends_the_wait() {
    using Clock = std::chrono::steady_clock;
    UdpSocket socket("127.0.0.1", kHere, "127.0.0.1", kNobody);
    std::array<std::uint8_t, 8> buffer{};

    alarm_in_one_second(do_nothing);
    const auto start = Clock::now();
    CHECK(!socket.receive(buffer, std::chrono::milliseconds(1500), stop));
    CHECK(Clock::now() - start > std::chrono::milliseconds(1400));

    alarm_in_one_second(set_stop);
    CHECK(!socket.receive(buffer, std::chrono::milliseconds(0), stop));
    CHECK(stop == 1);
    CHECK(!socket.refused());
}

}  // namespace

int main() {
    a_failed_constructor_leaves_nothing_open();
    a_refused_send_ends_the_wait_at_once();
    only_a_signal_that_sets_stop_ends_the_wait();
    if (failures > 0) {
        std::cerr << "UdpSocket: " << failures << " check(s) failed\n";
        return 1;
    }
    std::cout << "UdpSocket: all tests passed\n";
    return 0;
}
