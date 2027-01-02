// A relay between a controller and a plant that causes faults on purpose.
//
// On one computer a message is hardly ever lost, so a fault has to be caused. The relay takes
// the plant's place for the controller, and the controller's place for the plant:
//
//     controller  <──>  relay  <──>  plant
//        4242        4244   4243      4245
//
// It copies each message from one side to the other without unpacking it, and it counts: the
// first order is order 1. The messages that the command line names are treated badly:
//
//     ./build/relay --lose order:51
//     ./build/relay --delay reading:20:250        (hold reading 20 back for 250 ms)
//     ./build/relay --twice order:51              (send it, and a copy at once)
//     ./build/relay --swap reading:51             (send it right after reading 52)
//
// Neither program is changed, and the plant's scenario names other ports
// (tank-level/rumoca-scenario-relay.toml). For another pair of programs give the ports, this
// side's first: --controller-side 4244:4242 --plant-side 4243:4245.
//
// **The controller's side opens only once the plant has its socket.** Otherwise the relay would
// hide that nobody is there: the controller would not be refused, and its first order would
// vanish. The relay looks in /proc/net/udp, and sends the plant nothing of its own.
//
// What it does not imitate: a real network loses messages in bursts, delays each by a different
// time, and decides nothing. And the relay takes time itself: every message is received and sent
// once more. record_relay.py measures how much.
//
// relay.csv, in the folder it is run from, has one row for each message that left or was lost (so
// a message sent twice has two), its times on CLOCK_MONOTONIC, the clock of the controller's
// deadlines. A message still held back when the relay ends has a row without a time of leaving.

#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <cerrno>
#include <csignal>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iostream>
#include <optional>
#include <sstream>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#include "faults.hpp"

namespace {

constexpr std::int64_t kNsPerSecond = 1'000'000'000;

volatile std::sig_atomic_t stop_requested = 0;
extern "C" void on_stop(int) { stop_requested = 1; }

[[noreturn]] void fail(const std::string& what) {
    throw std::runtime_error(what + ": " + std::strerror(errno));
}

std::int64_t now_ns() {
    timespec t{};
    ::clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * kNsPerSecond + t.tv_nsec;
}

timespec as_timespec(std::int64_t ns) {
    return {static_cast<time_t>(ns / kNsPerSecond), static_cast<long>(ns % kNsPerSecond)};
}

// One side of the relay: the port it has, and the port it talks to.
struct Side {
    std::uint16_t here;
    std::uint16_t there;
};

std::uint16_t port(const std::string& text) {
    std::size_t used = 0;
    int value = 0;
    try {
        value = std::stoi(text, &used);
    } catch (const std::exception&) {
        used = 0;
    }
    if (used == 0 || used != text.size() || value < 1 || value > 65535) {
        throw std::runtime_error("not a port: \"" + text + "\"");
    }
    return static_cast<std::uint16_t>(value);
}

Side side(const std::string& text) {
    const auto colon = text.find(':');
    if (colon == std::string::npos) {
        throw std::runtime_error("write this side's port and the other's, as 4244:4242, not \"" + text + "\"");
    }
    return {port(text.substr(0, colon)), port(text.substr(colon + 1))};
}

// A UDP socket that has one port and is tied to another: it hears only that one, and Linux
// tells it when a message it sent reached no socket there (ECONNREFUSED).
int open_socket(Side s) {
    const auto address = [](std::uint16_t p) {
        sockaddr_in a{};
        a.sin_family = AF_INET;
        a.sin_port = htons(p);
        a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        return a;
    };
    const sockaddr_in here = address(s.here);
    const sockaddr_in there = address(s.there);
    const int fd = ::socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) {
        fail("socket");
    }
    if (::bind(fd, reinterpret_cast<const sockaddr*>(&here), sizeof here) < 0) {
        fail("port " + std::to_string(s.here) + " (ss -uanp shows which program has it)");
    }
    if (::connect(fd, reinterpret_cast<const sockaddr*>(&there), sizeof there) < 0) {
        fail("connect");
    }
    return fd;
}

// Whether some program has this UDP port. /proc/net/udp lists the sockets, one to a line: a
// number, then the address and the port in hexadecimal, as 0100007F:1095.
bool has_socket(std::uint16_t wanted) {
    std::ifstream list("/proc/net/udp");
    std::string line;
    std::getline(list, line);  // the headings
    while (std::getline(list, line)) {
        std::istringstream words(line);
        std::string number, address;
        words >> number >> address;
        const auto colon = address.find(':');
        if (colon != std::string::npos && std::stoul(address.substr(colon + 1), nullptr, 16) == wanted) {
            return true;
        }
    }
    return false;
}

// A message on its way through: what it is, when it came, and when it should leave.
struct Message {
    Direction direction;
    std::uint64_t n;
    std::int64_t arrived;
    std::int64_t due;
    std::vector<std::uint8_t> bytes;
};

class Relay {
public:
    Relay(Side controller, Side plant, Faults faults)
        : controller_(controller), plant_(plant), faults_(std::move(faults)), log_("relay.csv") {
        log_ << "direction,number,bytes,arrived_ns,done,left_ns\n" << std::flush;
        plant_fd_ = open_socket(plant_);
    }

    // Until Ctrl-C, or until the plant is gone.
    void run(const sigset_t& while_waiting) {
        std::cout << "Waiting for the plant to open port " << plant_.there << "..." << std::endl;
        while (!has_socket(plant_.there)) {
            const timespec pause = as_timespec(20'000'000);
            ::ppoll(nullptr, 0, &pause, &while_waiting);
            if (stop_requested != 0) {
                return;
            }
        }
        controller_fd_ = open_socket(controller_);
        std::cout << "The plant is there. Passing messages on; port " << controller_.here
                  << " is open for the controller." << std::endl;

        while (stop_requested == 0 && !plant_gone_) {
            // One wait for three things: a message on either side, and the time at which the
            // next message held back has to leave. So holding one back delays no other.
            std::array<pollfd, 2> sides{{{controller_fd_, POLLIN, 0}, {plant_fd_, POLLIN, 0}}};
            timespec left{};
            if (!held_.empty()) {
                left = as_timespec(std::max<std::int64_t>(0, held_.front().due - now_ns()));
            }
            const int ready = ::ppoll(sides.data(), sides.size(), held_.empty() ? nullptr : &left, &while_waiting);
            if (ready < 0 && errno != EINTR) {
                fail("ppoll");
            }
            if (ready > 0 && sides[0].revents != 0) {
                take(Direction::order, controller_fd_);
            }
            if (ready > 0 && sides[1].revents != 0) {
                take(Direction::reading, plant_fd_);
            }
            while (!held_.empty() && held_.front().due <= now_ns()) {
                const Message message = std::move(held_.front());
                held_.erase(held_.begin());
                pass_on(message, "delayed");
            }
        }
        // What is still here never left.
        for (const auto& waiting : swapped_) {
            if (waiting) {
                write(*waiting, "held", std::nullopt);
            }
        }
        for (const auto& message : held_) {
            write(message, "held", std::nullopt);
        }
    }

    void say_the_end() const {
        std::cout << (plant_gone_ ? "\nThe plant has closed its port." : "\nStopped.") << " Orders: " << orders_
                  << ". Readings: " << readings_ << ". Lost on purpose: " << lost_
                  << ". Held back on purpose: " << delayed_ << ". Sent twice on purpose: " << doubled_ << ". Wrote relay.csv.\n";
    }

private:
    // Take one message out of a side's queue, and lose it, hold it back or pass it on.
    void take(Direction direction, int fd) {
        const ssize_t size = ::recv(fd, buffer_.data(), buffer_.size(), MSG_DONTWAIT);
        const std::int64_t arrived = now_ns();
        if (size < 0) {
            if (errno == ECONNREFUSED) {
                refused(direction);
            } else if (errno != EAGAIN && errno != EINTR) {
                fail("recv");
            }
            return;
        }
        const std::uint64_t n = direction == Direction::order ? ++orders_ : ++readings_;
        Message message{direction, n, arrived, arrived, {buffer_.begin(), buffer_.begin() + size}};
        const auto fault = faults_.find(direction, n);
        if (!fault) {
            pass_on(message, "passed");
        } else if (fault->kind == Kind::twice) {
            ++doubled_;
            std::cout << "Sending " << name(direction) << ' ' << n << " twice, on purpose." << std::endl;
            pass_on(message, "passed");
            pass_on(message, "copy");
        } else if (fault->kind == Kind::swap) {
            ++delayed_;
            std::cout << "Holding " << name(direction) << ' ' << n << " back until the next one has left, on purpose."
                      << std::endl;
            // Two in a row would leave as 3, 2, 1, or 3, 1, 2: nobody asked for either.
            if (place(direction)) {
                throw std::runtime_error("one message of each direction can change places at a time");
            }
            place(direction) = std::move(message);
            return;
        } else if (fault->kind == Kind::lose) {
            ++lost_;
            write(message, "lost", std::nullopt);
            std::cout << "Lost " << name(direction) << ' ' << n << " on purpose." << std::endl;
        } else {
            ++delayed_;
            message.due += std::chrono::nanoseconds(fault->delay).count();
            std::cout << "Holding " << name(direction) << ' ' << n << " back for " << fault->delay.count()
                      << " ms, on purpose." << std::endl;
            const auto later = std::upper_bound(held_.begin(), held_.end(), message.due,
                                                [](std::int64_t due, const Message& m) { return due < m.due; });
            held_.insert(later, std::move(message));
            return;
        }
        // Whatever became of this message, the one that changes places with it goes now.
        if (auto& earlier = place(direction)) {
            pass_on(*earlier, "swapped");
            earlier.reset();
        }
    }

    // The message of this direction that waits to change places with the next one, if any.
    std::optional<Message>& place(Direction direction) {
        return swapped_[direction == Direction::order ? 0 : 1];
    }

    void pass_on(const Message& message, std::string_view done) {
        const int to = message.direction == Direction::order ? plant_fd_ : controller_fd_;
        // A socket reports a refusal of an earlier message by failing the next send, which then
        // sent nothing. So send again.
        ssize_t sent = ::send(to, message.bytes.data(), message.bytes.size(), 0);
        if (sent < 0 && errno == ECONNREFUSED) {
            refused(message.direction == Direction::order ? Direction::reading : Direction::order);
            if (plant_gone_) {
                write(message, "refused", std::nullopt);
                return;
            }
            sent = ::send(to, message.bytes.data(), message.bytes.size(), 0);
        }
        if (sent < 0 && errno != ECONNREFUSED) {
            fail("send");
        }
        write(message, sent < 0 ? "refused" : done, sent < 0 ? std::nullopt : std::optional(now_ns()));
    }

    // Nobody had the port at the other end of this side. Without its plant the relay ends, so
    // that its port closes too and the controller is refused, as it would be without a relay.
    // A controller may come later, or come back.
    void refused(Direction from) {
        if (from == Direction::reading) {
            plant_gone_ = true;
        }
    }

    void write(const Message& m, std::string_view done, std::optional<std::int64_t> left) {
        log_ << name(m.direction) << ',' << m.n << ',' << m.bytes.size() << ',' << m.arrived << ',' << done << ',';
        if (left) {
            log_ << *left;
        }
        log_ << '\n' << std::flush;
    }

    Side controller_;
    Side plant_;
    Faults faults_;
    std::ofstream log_;
    int controller_fd_ = -1;  // both are closed by Linux when the program ends
    int plant_fd_ = -1;
    std::vector<Message> held_;  // the ones held back, the next to leave first
    std::array<std::optional<Message>, 2> swapped_;
    std::array<std::uint8_t, 65536> buffer_{};
    std::uint64_t orders_ = 0, readings_ = 0, lost_ = 0, delayed_ = 0, doubled_ = 0;
    bool plant_gone_ = false;
};

}  // namespace

int main(int argc, char** argv) try {
    Side controller{4244, 4242};
    Side plant{4243, 4245};
    Faults faults;
    for (int i = 1; i < argc; i += 2) {
        const std::string option = argv[i];
        if (i + 1 == argc) {
            throw std::runtime_error("usage: relay [--lose order:N] [--delay reading:N:MS] [--twice order:N] [--swap order:N] "
                                     "[--controller-side HERE:THERE] [--plant-side HERE:THERE]");
        }
        const std::string value = argv[i + 1];
        if (option == "--lose") {
            faults.lose(value);
        } else if (option == "--delay") {
            faults.delay(value);
        } else if (option == "--twice") {
            faults.twice(value);
        } else if (option == "--swap") {
            faults.swap(value);
        } else if (option == "--controller-side") {
            controller = side(value);
        } else if (option == "--plant-side") {
            plant = side(value);
        } else {
            throw std::runtime_error("no such option: " + option);
        }
    }

    // Ctrl-C is let in only while the relay waits, so one that comes between the look at
    // stop_requested and the wait is not missed (ppoll's own reason to exist).
    sigset_t stops, while_waiting;
    sigemptyset(&stops);
    sigaddset(&stops, SIGINT);
    sigaddset(&stops, SIGTERM);
    ::sigprocmask(SIG_BLOCK, &stops, &while_waiting);
    sigdelset(&while_waiting, SIGINT);
    sigdelset(&while_waiting, SIGTERM);
    struct sigaction action {};
    action.sa_handler = on_stop;
    ::sigaction(SIGINT, &action, nullptr);
    ::sigaction(SIGTERM, &action, nullptr);

    Relay relay(controller, plant, std::move(faults));
    relay.run(while_waiting);
    relay.say_the_end();
    return 0;
} catch (const std::exception& error) {
    std::cerr << "relay: " << error.what() << "\n";
    return 1;
}
