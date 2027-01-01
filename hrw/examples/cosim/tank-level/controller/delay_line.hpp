// Hold every command back for a fixed number of cycles, to see what a delay does to the loop.
//
// The commands still leave one per cycle, in the order they were worked out, and none is
// lost: each only leaves later. That is what a long pipe, a slow network or a slow actuator
// does. TANK_SLOW_MS is another thing: there the controller itself is slow.
#pragma once

#include <cstddef>
#include <queue>

class DelayLine {
public:
    // `first` leaves until the first command has waited its cycles.
    DelayLine(std::size_t cycles, float first) {
        for (std::size_t i = 0; i < cycles; ++i) held_.push(first);
    }

    // Take this cycle's command in, and give back the one whose wait is over.
    float through(float command) {
        held_.push(command);
        const float due = held_.front();
        held_.pop();
        return due;
    }

private:
    std::queue<float> held_;
};
