// Which messages the relay treats badly, and how: named by direction and number, never by
// chance, so the same command makes the same faults again.
#pragma once

#include <charconv>
#include <chrono>
#include <cstdint>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

// Orders go from the controller to the plant, readings from the plant to the controller.
enum class Direction { order, reading };

constexpr std::string_view name(Direction d) {
    return d == Direction::order ? "order" : "reading";
}

// What the relay does with a message. Lose it, hold it back for `delay`, send it twice, or hold
// it back until the next message of its direction has left, so that the two change places.
enum class Kind { lose, delay, twice, swap };

struct Fault {
    Kind kind;
    std::chrono::milliseconds delay{0};
};

class Faults {
public:
    // "order:51": lose the 51st order that the relay receives.
    void lose(std::string_view which) { add(which, Fault{Kind::lose}, which); }

    // "reading:20": send the 20th reading, and the same bytes again at once.
    void twice(std::string_view which) { add(which, Fault{Kind::twice}, which); }

    // "order:51": order 51 leaves right after order 52.
    void swap(std::string_view which) { add(which, Fault{Kind::swap}, which); }

    // "reading:20:250": hold the 20th reading back for 250 ms.
    void delay(std::string_view which) {
        const auto colon = which.rfind(':');
        if (colon == std::string_view::npos) {
            refuse(which);
        }
        const auto ms = number(which.substr(colon + 1), which);
        add(which.substr(0, colon), Fault{Kind::delay, std::chrono::milliseconds(ms)}, which);
    }

    // What to do with this message, or nothing: pass it on.
    std::optional<Fault> find(Direction direction, std::uint64_t n) const {
        const auto found = faults_.find({direction, n});
        return found == faults_.end() ? std::nullopt : std::optional(found->second);
    }

private:
    void add(std::string_view which, Fault fault, std::string_view whole) {
        const auto colon = which.find(':');
        const auto word = which.substr(0, colon);
        if (colon == std::string_view::npos || (word != "order" && word != "reading")) {
            refuse(whole);
        }
        const auto direction = word == "order" ? Direction::order : Direction::reading;
        if (!faults_.emplace(std::pair{direction, number(which.substr(colon + 1), whole)}, fault).second) {
            throw std::runtime_error("two faults for one message: " + std::string(whole));
        }
    }

    // A whole number from 1 up to a million: of messages, or of milliseconds.
    static std::uint32_t number(std::string_view text, std::string_view whole) {
        std::uint32_t value = 0;
        const auto [end, error] = std::from_chars(text.data(), text.data() + text.size(), value);
        if (error != std::errc{} || end != text.data() + text.size() || value == 0 || value > 1'000'000) {
            refuse(whole);
        }
        return value;
    }

    [[noreturn]] static void refuse(std::string_view whole) {
        throw std::runtime_error("not a fault: \"" + std::string(whole) +
                                 "\" (write order:51 or reading:51, and for a delay its milliseconds: order:51:250)");
    }

    std::map<std::pair<Direction, std::uint64_t>, Fault> faults_;
};
