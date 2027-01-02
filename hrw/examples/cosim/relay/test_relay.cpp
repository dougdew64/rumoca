// Tests for the relay, run as the program it is: this test is the controller and the plant.
// Run with `ctest --test-dir build`.

#include <arpa/inet.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

#include <array>
#include <cerrno>
#include <chrono>
#include <csignal>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>
#include <thread>
#include <vector>

#include "faults.hpp"

namespace {

using namespace std::chrono_literals;
int failures = 0;

#define CHECK(condition)                                                              \
    do {                                                                              \
        if (!(condition)) {                                                           \
            std::cerr << __FILE__ << ':' << __LINE__ << ": failed: " #condition "\n"; \
            ++failures;                                                               \
        }                                                                             \
    } while (false)

// Not the tank's ports, so the tests can run beside a co-simulation.
constexpr std::uint16_t kController = 42421, kRelayFront = 42441, kRelayBack = 42431, kPlant = 42451;

// One program's end: a port, and the port it sends to.
struct End {
    int fd;
    End(std::uint16_t here, std::uint16_t there) : fd(::socket(AF_INET, SOCK_DGRAM, 0)) {
        const auto address = [](std::uint16_t p) {
            sockaddr_in a{};
            a.sin_family = AF_INET;
            a.sin_port = htons(p);
            a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
            return a;
        };
        const sockaddr_in h = address(here), t = address(there);
        CHECK(::bind(fd, reinterpret_cast<const sockaddr*>(&h), sizeof h) == 0);
        CHECK(::connect(fd, reinterpret_cast<const sockaddr*>(&t), sizeof t) == 0);
    }
    ~End() { ::close(fd); }
    End(const End&) = delete;
    End& operator=(const End&) = delete;

    bool send(const std::string& text) const {
        return ::send(fd, text.data(), text.size(), 0) == static_cast<ssize_t>(text.size());
    }
    // The next message, or "nothing" after `limit`, or "refused".
    std::string next(std::chrono::milliseconds limit = 1000ms) const {
        pollfd p{fd, POLLIN, 0};
        if (::poll(&p, 1, static_cast<int>(limit.count())) <= 0) return "nothing";
        std::array<char, 2048> buffer{};
        const ssize_t n = ::recv(fd, buffer.data(), buffer.size(), 0);
        if (n < 0) return errno == ECONNREFUSED ? "refused" : "error";
        return {buffer.data(), static_cast<std::size_t>(n)};
    }
};

struct RunningRelay {
    pid_t pid;
    RunningRelay(const char* program, std::vector<std::string> options) {
        options.insert(options.begin(), {program, "--controller-side", "42441:42421", "--plant-side", "42431:42451"});
        std::vector<char*> args;
        for (auto& o : options) args.push_back(o.data());
        args.push_back(nullptr);
        pid = ::fork();
        if (pid == 0) {
            ::execv(program, args.data());
            ::_exit(127);
        }
    }
    int stop() {
        if (pid > 0) ::kill(pid, SIGINT);
        return ended();
    }
    int ended() {
        int status = -1;
        if (pid > 0) ::waitpid(pid, &status, 0);
        pid = 0;
        return WIFEXITED(status) ? WEXITSTATUS(status) : -1;
    }
    ~RunningRelay() { stop(); }
};

// Send until the relay has opened the controller's side. Returns how often it was refused.
int knock(const End& controller, const End& plant) {
    for (int refused = 0; refused < 200; ++refused) {
        controller.send("first");
        if (plant.next(20ms) == "first") return refused;
        controller.next(0ms);  // takes the refusal
    }
    CHECK(!"the relay never opened");
    return -1;
}

std::vector<std::string> log_rows() {
    std::ifstream file("relay.csv");
    std::vector<std::string> rows;
    for (std::string line; std::getline(file, line);) rows.push_back(line);
    return rows;
}

void it_passes_everything_unchanged(const char* program) {
    End controller(kController, kRelayFront);
    End plant(kPlant, kRelayBack);
    RunningRelay relay(program, {});
    knock(controller, plant);
    const std::string odd("\0\xff order\0", 9);
    CHECK(controller.send(odd));
    CHECK(plant.next() == odd);
    CHECK(plant.send("reading"));
    CHECK(controller.next() == "reading");
    CHECK(relay.stop() == 0);
    const auto rows = log_rows();
    CHECK(rows.size() == 4);
    CHECK(rows[2].starts_with("order,2,9,") && rows[2].find(",passed,") != std::string::npos);
    CHECK(rows[3].starts_with("reading,1,7,"));
}

// Until the plant has its socket the controller must be refused, as it is without a relay.
void nobody_is_there_until_the_plant_is(const char* program) {
    End controller(kController, kRelayFront);
    RunningRelay relay(program, {});
    std::this_thread::sleep_for(100ms);
    controller.send("too early");
    CHECK(controller.next() == "refused");
    End plant(kPlant, kRelayBack);
    knock(controller, plant);
}

void it_loses_only_the_one_named(const char* program) {
    End controller(kController, kRelayFront);
    End plant(kPlant, kRelayBack);
    RunningRelay relay(program, {"--lose", "order:3", "--lose", "reading:2"});
    knock(controller, plant);  // order 1
    for (const char* text : {"o2", "o3", "o4"}) controller.send(text);
    CHECK(plant.next() == "o2");
    CHECK(plant.next() == "o4");
    for (const char* text : {"r1", "r2", "r3"}) plant.send(text);
    CHECK(controller.next() == "r1");
    CHECK(controller.next() == "r3");
    relay.stop();
    int lost = 0;
    for (const auto& row : log_rows()) lost += row.ends_with(",lost,");
    CHECK(lost == 2);
}

// Holding one back must not hold up the others, in either direction.
void a_delay_blocks_nothing_else(const char* program) {
    End controller(kController, kRelayFront);
    End plant(kPlant, kRelayBack);
    RunningRelay relay(program, {"--delay", "order:2:200", "--delay", "order:3:100"});
    knock(controller, plant);
    const auto begin = std::chrono::steady_clock::now();
    for (const char* text : {"o2", "o3", "o4"}) controller.send(text);
    plant.send("r1");
    CHECK(plant.next() == "o4");
    CHECK(controller.next() == "r1");
    CHECK(std::chrono::steady_clock::now() - begin < 90ms);
    CHECK(plant.next() == "o3");
    CHECK(std::chrono::steady_clock::now() - begin >= 100ms);
    CHECK(plant.next() == "o2");
    const auto took = std::chrono::steady_clock::now() - begin;
    CHECK(took >= 200ms && took < 290ms);
}

void it_sends_one_twice(const char* program) {
    End controller(kController, kRelayFront);
    End plant(kPlant, kRelayBack);
    RunningRelay relay(program, {"--twice", "order:2", "--twice", "reading:1"});
    knock(controller, plant);
    for (const char* text : {"o2", "o3"}) controller.send(text);
    for (const char* text : {"o2", "o2", "o3", "nothing"}) CHECK(plant.next(100ms) == text);
    plant.send("r1");
    for (const char* text : {"r1", "r1", "nothing"}) CHECK(controller.next(100ms) == text);
    relay.stop();
    int copies = 0;
    for (const auto& row : log_rows()) copies += row.find(",copy,") != std::string::npos;
    CHECK(copies == 2);
}

void two_change_places(const char* program) {
    End controller(kController, kRelayFront);
    End plant(kPlant, kRelayBack);
    RunningRelay relay(program, {"--swap", "order:2", "--swap", "reading:1", "--swap", "order:5"});
    knock(controller, plant);
    controller.send("o2");
    CHECK(plant.next(100ms) == "nothing");  // it waits for order 3, however long that takes
    for (const char* text : {"o3", "o4"}) controller.send(text);
    for (const char* text : {"o3", "o2", "o4"}) CHECK(plant.next() == text);
    for (const char* text : {"r1", "r2"}) plant.send(text);
    for (const char* text : {"r2", "r1"}) CHECK(controller.next() == text);
    controller.send("o5");
    CHECK(plant.next(100ms) == "nothing");
    relay.stop();
    const auto rows = log_rows();
    CHECK(rows.back().starts_with("order,5,2,") && rows.back().ends_with(",held,"));
}

// A plant that has closed its port ends the relay, so the controller is refused again.
void it_ends_with_its_plant(const char* program) {
    End controller(kController, kRelayFront);
    RunningRelay relay(program, {});
    {
        End plant(kPlant, kRelayBack);
        knock(controller, plant);
    }
    controller.send("to nobody");
    CHECK(relay.ended() == 0);
    controller.send("again");
    CHECK(controller.next() == "refused");
}

void a_fault_is_refused_when_it_makes_no_sense() {
    for (const char* wrong : {"", "order", "order:", "order:0", "order:3x", "orders:3", "order:-1", "order:3:4"}) {
        bool threw = false;
        try {
            Faults().lose(wrong);
        } catch (const std::runtime_error&) {
            threw = true;
        }
        CHECK(threw);
    }
    Faults faults;
    faults.lose("order:3");
    CHECK(faults.find(Direction::order, 3) && faults.find(Direction::order, 3)->kind == Kind::lose);
    CHECK(!faults.find(Direction::reading, 3) && !faults.find(Direction::order, 2));
    bool threw = false;
    try {
        faults.delay("order:3:50");  // the same message again
    } catch (const std::runtime_error&) {
        threw = true;
    }
    CHECK(threw);
}

}  // namespace

int main(int argc, char** argv) {
    if (argc != 2) {
        std::cerr << "usage: test_relay <the relay program>\n";
        return 2;
    }
    a_fault_is_refused_when_it_makes_no_sense();
    it_passes_everything_unchanged(argv[1]);
    nobody_is_there_until_the_plant_is(argv[1]);
    it_loses_only_the_one_named(argv[1]);
    a_delay_blocks_nothing_else(argv[1]);
    it_sends_one_twice(argv[1]);
    two_change_places(argv[1]);
    it_ends_with_its_plant(argv[1]);
    std::cout << (failures == 0 ? "All tests passed\n" : "Some tests failed\n");
    return failures == 0 ? 0 : 1;
}
