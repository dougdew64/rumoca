// A periodic timer, the way an embedded control task keeps its rate on Linux.
//
// The deadlines are fixed, one period apart. Here one cycle of a 100 ms loop takes 250 ms
// (= is the loop at work, . is wait() asleep):
//
//   deadline (ms)   300       400       500       600       700
//                    |         |         |         |         |
//   the loop         =========================.....=.........=
//                                             ^    ^
//                       400 and 500 have passed    asleep until 600:
//                       no sleep: 150, 50 late     0 late
//
// So the loop runs without a pause until it has caught up, and after a miss "late" means
// how far behind the loop is, not how late a wake-up was. Sleeping "100 ms from now" instead
// would add each delay to every later cycle.
//
// Wake-ups are late too: on a desktop kernel by tens of microseconds, occasionally by
// milliseconds. SCHED_FIFO and a PREEMPT_RT kernel bring down the worst case.
#pragma once

#include <time.h>

#include <cerrno>
#include <chrono>
#include <cstdint>

class PeriodicTimer {
public:
    explicit PeriodicTimer(std::chrono::nanoseconds period) : period_(period) {
        clock_gettime(CLOCK_MONOTONIC, &deadline_);
    }

    // Sleep until the next deadline, unless it has passed. Returns how late, in microseconds.
    std::int64_t wait() {
        advance(deadline_, period_);
        // EINTR: a signal interrupted the sleep. The deadline is absolute, so sleep to it again.
        while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &deadline_, nullptr) == EINTR) {
        }
        timespec now{};
        clock_gettime(CLOCK_MONOTONIC, &now);
        return (to_ns(now) - to_ns(deadline_)) / 1000;
    }

private:
    static std::int64_t to_ns(const timespec& t) {
        return static_cast<std::int64_t>(t.tv_sec) * 1'000'000'000 + t.tv_nsec;
    }

    static void advance(timespec& t, std::chrono::nanoseconds by) {
        const std::int64_t total = to_ns(t) + by.count();
        t.tv_sec = static_cast<time_t>(total / 1'000'000'000);
        t.tv_nsec = static_cast<long>(total % 1'000'000'000);
    }

    std::chrono::nanoseconds period_;
    timespec deadline_{};
};
