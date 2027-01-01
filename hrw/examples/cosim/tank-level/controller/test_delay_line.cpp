// Unit tests for DelayLine: run with `ctest --test-dir build`.

#include <iostream>

#include "delay_line.hpp"

int main() {
    DelayLine none(0, 9.0f);
    const bool passes_through = none.through(1.0f) == 1.0f && none.through(2.0f) == 2.0f;

    DelayLine two(2, 9.0f);
    const bool first_comes_first = two.through(1.0f) == 9.0f && two.through(2.0f) == 9.0f;
    const bool then_in_order = two.through(3.0f) == 1.0f && two.through(4.0f) == 2.0f;

    if (!passes_through || !first_comes_first || !then_in_order) {
        std::cerr << "DelayLine: failed\n";
        return 1;
    }
    std::cout << "DelayLine: all tests passed\n";
    return 0;
}
