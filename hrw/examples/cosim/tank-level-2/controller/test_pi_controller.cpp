// Unit tests for PiController, with no plant and no network: run with `ctest --test-dir build`.
//
// A five-line CHECK rather than a test framework, to keep the example free of dependencies
// beyond FlatBuffers. Not assert(): an optimised build defines NDEBUG, which compiles every
// assert away, and the tests would then pass without checking anything. Each check states a
// property, not a number copied from a run.

#include <cmath>
#include <iostream>

#include "pi_controller.hpp"

namespace {

int failures = 0;

#define CHECK(condition)                                                              \
    do {                                                                              \
        if (!(condition)) {                                                           \
            std::cerr << __FILE__ << ':' << __LINE__ << ": failed: " #condition "\n"; \
            ++failures;                                                               \
        }                                                                             \
    } while (false)

constexpr PiController::Gains kGains{.kp = 2.0, .ki = 0.4, .u_min = 0.0, .u_max = 1.0};

// With no error there is nothing to correct: the command is whatever the integral holds,
// which starts at zero.
void no_error_no_command() {
    PiController pi(kGains);
    CHECK(pi.update(1.0, 1.0, 0.1) == 0.0);
}

// Proportional action: a small error gives kp*e plus one step of integral.
void small_error_is_proportional_plus_integral() {
    PiController pi(kGains);
    const double u = pi.update(1.0, 0.9, 0.1);  // e = 0.1
    const double expected = 2.0 * 0.1 + 0.4 * 0.1 * 0.1;
    CHECK(std::abs(u - expected) < 1e-12);
}

// The command never leaves the actuator's limits, however large the error.
void output_stays_within_limits() {
    PiController pi(kGains);
    CHECK(pi.update(100.0, 0.0, 0.1) == 1.0);
    CHECK(pi.update(-100.0, 0.0, 0.1) == 0.0);
}

// Anti-windup: while the output is pinned high by a positive error, the integral does not
// grow. Without the guard it would reach 0.4 * 5 * 0.1 * 100 = 20 here.
void integral_freezes_while_saturated() {
    PiController pi(kGains);
    for (int i = 0; i < 100; ++i) {
        pi.update(5.0, 0.0, 0.1);
    }
    CHECK(pi.integral() == 0.0);
}

// Integral action removes steady error: held at a constant error below saturation, the
// integral, and so the command, keeps rising.
void integral_accumulates_below_saturation() {
    PiController pi(kGains);
    const double first = pi.update(1.0, 0.95, 0.1);
    double last = first;
    for (int i = 0; i < 10; ++i) {
        last = pi.update(1.0, 0.95, 0.1);
    }
    CHECK(last > first);
    CHECK(pi.integral() > 0.0);
}

// Bumpless transfer: right after taking over from manual, the output (before any new
// integration) equals the command the operator left, not a jump.
void taking_over_from_manual_starts_where_the_operator_left_off() {
    PiController pi(kGains);
    for (int i = 0; i < 50; ++i) {
        pi.update(1.0, 0.95, 0.1);  // wind up some integral first
    }
    pi.take_over_from(0.3, 1.0, 0.9);
    // With dt = 0 nothing integrates, so the output is kp*e + integral alone.
    CHECK(std::abs(pi.update(1.0, 0.9, 0.0) - 0.3) < 1e-12);
}

}  // namespace

int main() {
    no_error_no_command();
    small_error_is_proportional_plus_integral();
    output_stays_within_limits();
    integral_freezes_while_saturated();
    integral_accumulates_below_saturation();
    taking_over_from_manual_starts_where_the_operator_left_off();
    if (failures > 0) {
        std::cerr << "PiController: " << failures << " check(s) failed\n";
        return 1;
    }
    std::cout << "PiController: all tests passed\n";
    return 0;
}
