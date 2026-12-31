// A periodic timer, the way an embedded control task keeps its rate on Linux.
//
// Each cycle sleeps until an absolute deadline (clock_nanosleep with TIMER_ABSTIME on
// CLOCK_MONOTONIC), and the next deadline is the last one plus the period, not "now plus
// the period". So time spent computing, or a late wake-up, never pushes later cycles
// back: the error does not accumulate. Sleeping for a relative interval would drift by
// the computation time every cycle.
//
// How late each wake-up was (the jitter) is measured against the deadline. On a desktop
// kernel it is typically tens of microseconds and occasionally milliseconds; SCHED_FIFO
// priority and a PREEMPT_RT kernel are what bring the worst case down on a real target.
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

    // Sleep until the next deadline. Returns how late the wake-up was, in microseconds.
    std::int64_t wait() {
        advance(deadline_, period_);
        // clock_nanosleep returns EINTR if a signal interrupts it; the deadline is absolute,
        // so sleeping again to the same deadline is correct.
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
