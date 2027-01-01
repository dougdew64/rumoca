// The tank-level controller: the C++ half of a co-simulation with Rumoca.
//
// This loop behaves differently in different situations. ../../timelines.html draws them from
// recorded runs (open it in a browser):
// lockstep unpaced and paced, controller first, plant frozen, Rumoca crashed or stopped, Ctrl-C,
// manual, realtime early and late.
//
// Rumoca runs the plant (TankLevel.mo). This program does not know which pacing Rumoca was
// given (`mode` in rumoca-scenario.toml), and its own loop is the same under each:
//
//     send a Command  ->  wait for the Sensor  ->  compute the next Command  ->  send it ...
//
// The plant's cycle does depend on the pacing. The two that suit a controller are:
//
//     lockstep:  wait for a Command  ->  set q_in from it  ->  advance dt  ->  send a Sensor
//     realtime:  set q_in from the newest Command, or keep the old q_in if none has come
//                ->  advance dt  ->  send a Sensor  ->  sleep for what is left of the period
//
// The controller speaks first, before it has measured anything, because in lockstep Rumoca
// waits for a Command before its first step. That first command is u = 0 (pump off).
//
// In lockstep the command applied over each step is computed from the level at the start of
// that step: a sample-and-hold controller, which is what an embedded controller running at
// 10 Hz is. In realtime nothing guarantees that: a command that misses its step can only
// act on a later one.
//
// Time comes from the plant: the controller reads it from each Sensor, not from a clock of
// its own. In lockstep the plant takes exactly dt per step however long either side spends
// computing. In realtime Rumoca aims to keep the plant level with the wall clock, and does
// not wait for a slow controller.
//
// Settings, from the environment, so a terminal or a launcher can set them:
//
//   TANK_PERIOD_MS   0 (default): answer each sensor packet at once, so a lockstep run goes
//                    as fast as the two processes can exchange packets (60 s in ~40 ms).
//                    100: hold each cycle to a 100 ms period with a periodic timer
//                    (periodic_timer.hpp), the way an embedded 10 Hz task runs. In lockstep
//                    the plant then advances in real time, paced by the controller.
//   TANK_SLOW_MS     0 (default). Otherwise take this many milliseconds to work out each
//                    command, as a controller with too much to compute would. It is for
//                    watching what a late command does under Rumoca's realtime pacing, where
//                    the plant does not wait. Leave TANK_PERIOD_MS at 0 with it.
//   TANK_DELAY_PASSES
//                    0 (default). Otherwise every command leaves this many cycles after the
//                    one that worked it out (delay_line.hpp). One cycle is one pass of the
//                    plant, 0.1 s of plant time. For seeing how much delay the loop survives.
//   TANK_DURATION    seconds of plant time to run (default 60); 0 runs until q is pressed.
//   TANK_TIMEOUT_MS  how long to wait for a sensor packet before giving up, once the plant
//                    has answered (default 1000); 0 waits for ever. Use 0 when the plant's
//                    side may stop at a breakpoint: to this program a paused plant and a
//                    dead one look the same. VS Code's controller debug entry sets it.
//
// When run in a terminal, the operator's keys act while the loop keeps its period
// (operator_console.hpp): + and - move the setpoint by 0.1 m, a returns to the schedule,
// m switches the pump between automatic and manual, u and d raise and lower the manual
// pump command, q quits. Ctrl-C still works.
//
// Output: controller.csv, one row per sensor packet, in the folder it is run from.

#include <algorithm>
#include <array>
#include <chrono>
#include <csignal>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <thread>

#include "delay_line.hpp"
#include "flatbuffers/flatbuffers.h"
#include "operator_console.hpp"
#include "periodic_timer.hpp"
#include "pi_controller.hpp"
#include "tank_generated.h"  // written by flatc from ../tank.fbs, into the build folder
#include "udp_socket.hpp"

namespace {

// Where the two ends listen; these must mirror [transport.udp] in rumoca-scenario.toml
// (swapped: what Rumoca sends to, the controller listens on).
constexpr const char* kHost = "127.0.0.1";
constexpr std::uint16_t kListenPort = 4242;  // Rumoca's `send`
constexpr std::uint16_t kPlantPort = 4244;   // Rumoca's `listen`

// The setpoint the controller tracks unless the operator sets one: a step up at 5 s and
// a step down at 35 s.
double scheduled_setpoint(double t) {
    if (t < 5.0) return 0.5;
    if (t < 35.0) return 1.0;
    return 0.7;
}

// Gains for this plant. Around a 1 m level, the tank behaves like a first-order lag with a
// time constant of about A / (k / (2*sqrt(h))) = 2 / 0.2 = 10 s; these gains bring it to
// a new setpoint in a few seconds without much overshoot. The pump delivers 0 to 1 m3/s.
constexpr PiController::Gains kGains{.kp = 2.0, .ki = 0.4, .u_min = 0.0, .u_max = 1.0};

// A number from the environment, or the default when it is unset or not a number.
double setting(const char* name, double fallback) {
    const char* text = std::getenv(name);
    if (text == nullptr) return fallback;
    try {
        return std::stod(text);
    } catch (const std::exception&) {
        std::cerr << name << "=" << text << " is not a number; using " << fallback << "\n";
        return fallback;
    }
}

// What the operator has set, changed only by keys.
struct Operator {
    std::optional<double> setpoint;  // nullopt: follow the schedule
    bool manual = false;             // true: the pump runs at `manual_command`
    double manual_command = 0.0;     // m3/s
    bool quit = false;
};

// Apply one key to the operator's settings. `setpoint_now` and `level_now` are what the
// loop is using, so a change starts from where things are. Returns a line to print, or an
// empty string for a key that does nothing.
std::string apply_key(char key, Operator& op, PiController& controller, double setpoint_now,
                      double level_now, double inflow_now) {
    switch (key) {
        case '+':
        case '=':
            op.setpoint = std::clamp(setpoint_now + 0.1, 0.0, 2.0);
            return "setpoint " + std::to_string(*op.setpoint) + " m (operator)";
        case '-':
            op.setpoint = std::clamp(setpoint_now - 0.1, 0.0, 2.0);
            return "setpoint " + std::to_string(*op.setpoint) + " m (operator)";
        case 'a':
            op.setpoint.reset();
            return "setpoint follows the schedule";
        case 'm':
            op.manual = !op.manual;
            if (op.manual) {
                op.manual_command = inflow_now;  // start manual where the pump is
                return "pump manual at " + std::to_string(op.manual_command) + " m3/s (u, d)";
            }
            // Back to automatic without a jump in the pump command.
            controller.take_over_from(op.manual_command, setpoint_now, level_now);
            return "pump automatic";
        case 'u':
        case 'd':
            if (!op.manual) return "u and d move the pump in manual (press m)";
            op.manual_command =
                std::clamp(op.manual_command + (key == 'u' ? 0.05 : -0.05), 0.0, 1.0);
            return "pump " + std::to_string(op.manual_command) + " m3/s (manual)";
        case 'q':
            op.quit = true;
            return "quitting";
        default:
            return "";
    }
}

// Build a Command packet. ForceDefaults matters: FlatBuffers normally leaves out a field
// whose value equals its default (0 for inflow), which makes the packet shorter, and Rumoca
// silently ignores any packet whose size differs from its fixed layout.
flatbuffers::DetachedBuffer pack_command(float inflow) {
    flatbuffers::FlatBufferBuilder builder(64);
    builder.ForceDefaults(true);
    builder.Finish(tank::CreateCommand(builder, inflow));
    return builder.Release();
}

// Check a received datagram is a well-formed Sensor before reading it. The Verifier follows
// every offset in the buffer and confirms it stays inside the datagram.
//
// GetRoot<T> rather than a generated GetSensor(): flatc writes those helpers only for the
// schema's single root_type, and this schema has two messages, so it declares none.
const tank::Sensor* read_sensor(std::span<const std::uint8_t> datagram) {
    flatbuffers::Verifier verifier(datagram.data(), datagram.size());
    if (!verifier.VerifyBuffer<tank::Sensor>(nullptr)) {
        return nullptr;
    }
    return flatbuffers::GetRoot<tank::Sensor>(datagram.data());
}

// Ctrl-C only sets this flag, and the loop ends when it sees it: little else is allowed in a
// signal handler, and returning from main is what writes the log and restores the terminal.
volatile std::sig_atomic_t stop_requested = 0;

extern "C" void on_ctrl_c(int) { stop_requested = 1; }

void catch_ctrl_c() {
    struct sigaction action {};
    action.sa_handler = on_ctrl_c;
    // Once only, so a second Ctrl-C kills a program that is stuck. No SA_RESTART, so that a
    // waiting receive() is interrupted.
    action.sa_flags = SA_RESETHAND;
    ::sigaction(SIGINT, &action, nullptr);
}

}  // namespace

int main() try {
    const double period_ms = setting("TANK_PERIOD_MS", 0.0);
    const double slow_ms = std::max(0.0, setting("TANK_SLOW_MS", 0.0));
    const long delay_passes = std::max(0L, static_cast<long>(setting("TANK_DELAY_PASSES", 0.0)));
    const double duration = setting("TANK_DURATION", 60.0);
    // Never negative: the socket would refuse it.
    const std::chrono::milliseconds patience(
        static_cast<long>(std::max(0.0, setting("TANK_TIMEOUT_MS", 1000.0))));

    catch_ctrl_c();
    UdpSocket socket(kHost, kListenPort, kHost, kPlantPort);
    PiController controller(kGains);
    OperatorConsole console;
    Operator op;
    std::optional<PeriodicTimer> timer;  // started by the first Sensor, below
    std::ofstream csv("controller.csv");
    csv << "time,step,setpoint,level,inflow,mode,late_us\n";

    if (console.active()) {
        std::cout << "Keys: + - setpoint, a schedule, m manual/auto, u d manual pump, q quit\n";
    }
    if (period_ms > 0.0) {
        std::cout << "Pacing each cycle to " << period_ms << " ms.\n";
    }
    if (slow_ms > 0.0) {
        std::cout << "Taking " << slow_ms << " ms to work out each command.\n";
    }
    if (delay_passes > 0) {
        std::cout << "Sending each command " << delay_passes << " passes late.\n";
    }

    // Received datagrams land here. alignas(8): FlatBuffers reads fields in place, so the
    // buffer must be aligned at least as strictly as the widest field.
    alignas(8) std::array<std::uint8_t, 512> buffer{};

    float inflow = 0.0f;  // the first command: nothing measured yet, so the pump is off
    DelayLine delay(static_cast<std::size_t>(delay_passes), inflow);
    auto command = pack_command(inflow);
    std::cout << "Command packets are " << command.size()
              << " bytes (Rumoca prints the size it expects as it starts).\n";
    socket.send({command.data(), command.size()});

    double previous_time = 0.0;
    long previous_step = -1;
    bool heard_from_plant = false;
    bool said_waiting = false;
    std::int64_t late_us = 0;
    std::int64_t worst_late_us = 0;

    while (true) {
        // Until the plant answers, wait for ever: Rumoca may be compiling, or held at a
        // breakpoint. When nothing is listening yet, receive() returns at once.
        const auto received =
            socket.receive(buffer, heard_from_plant ? patience : std::chrono::milliseconds(0),
                           stop_requested);
        if (!received) {
            if (stop_requested != 0) {
                std::cout << "\nStopped by Ctrl-C; wrote controller.csv.\n";
                return 0;
            }
            // Before the first Sensor, nothing received means Rumoca was not listening when the
            // first Command went out, and UDP does not queue for a socket that does not exist.
            // Both sides would then wait forever, so send the command again.
            // Only then: a command sent twice to a Rumoca that is listening makes the plant take
            // an extra step, and the controller stays a step behind for the rest of the run.
            // The pause is short because in realtime pacing Rumoca does not wait, and the
            // controller should start with the plant's newest Sensor, not an earlier one.
            if (!heard_from_plant) {
                if (!said_waiting) {
                    std::cout << "Waiting for Rumoca (start it with rumoca sim -c "
                                 "rumoca-scenario.toml, or Start co-simulation in HRW)..."
                              << std::endl;
                    said_waiting = true;
                }
                std::this_thread::sleep_for(std::chrono::milliseconds(20));
                socket.send({command.data(), command.size()});
                continue;
            }
            if (socket.refused()) {
                std::cerr << "Rumoca stopped listening after step " << previous_step << "\n";
                return 1;
            }
            std::cerr << "No sensor packet for " << patience.count() << " ms after step "
                      << previous_step << "; did Rumoca stop? (TANK_TIMEOUT_MS=0 waits for ever)\n";
            return 1;
        }
        // The first deadline is counted from the first Sensor. Counted from when this program
        // started, the time spent waiting for Rumoca would make every cycle late.
        if (!heard_from_plant && period_ms > 0.0) {
            timer.emplace(std::chrono::microseconds(static_cast<long>(period_ms * 1000.0)));
        }
        heard_from_plant = true;

        const tank::Sensor* sensor = read_sensor({buffer.data(), *received});
        if (sensor == nullptr) {
            std::cerr << "Received a " << *received << "-byte packet that is not a valid Sensor\n";
            return 1;
        }

        // Rumoca numbers its packets; a gap would mean a lost packet (UDP does not retry).
        const long step = static_cast<long>(sensor->step());
        if (previous_step >= 0 && step != previous_step + 1) {
            std::cerr << "Warning: step " << step << " followed step " << previous_step << "\n";
        }

        const double t = sensor->time();
        const double level = sensor->level();
        double setpoint = op.setpoint.value_or(scheduled_setpoint(t));

        // The operator's keys, all that arrived since the last cycle.
        while (const auto key = console.key()) {
            const std::string said = apply_key(*key, op, controller, setpoint, level, inflow);
            if (!said.empty()) {
                std::cout << "t = " << t << " s: " << said << "\n";
            }
        }
        setpoint = op.setpoint.value_or(scheduled_setpoint(t));

        // `inflow` here is still the command the previous cycle sent. In lockstep the plant
        // applied it over the step that just ended; in realtime it may have come too late for
        // that step, and the plant then used an older one.
        csv << t << ',' << step << ',' << setpoint << ',' << level << ',' << inflow << ','
            << (op.manual ? "manual" : "auto") << ',' << late_us << '\n';

        if (op.quit || stop_requested != 0 || (duration > 0.0 && t >= duration)) {
            std::cout << "Done at t = " << t << " s; wrote controller.csv.";
            if (timer) {
                std::cout << " Latest wake-up: " << worst_late_us << " us late at worst.";
            }
            std::cout << "\nStop the plant: q in Rumoca's terminal, or Stop in HRW.\n";
            return 0;
        }

        const double dt = t - previous_time;  // plant time since the last packet: Rumoca's dt
        if (op.manual) {
            inflow = static_cast<float>(op.manual_command);
        } else {
            inflow = static_cast<float>(controller.update(setpoint, level, dt));
        }
        command = pack_command(delay.through(inflow));

        // Slow on purpose: the command is worked out, and leaves this much later.
        if (slow_ms > 0.0) {
            std::this_thread::sleep_for(std::chrono::duration<double, std::milli>(slow_ms));
        }

        // Paced: hold the command until this cycle's deadline, so in lockstep the plant
        // advances one step per period.
        if (timer) {
            late_us = timer->wait();
            worst_late_us = std::max(worst_late_us, late_us);
        }
        socket.send({command.data(), command.size()});

        previous_time = t;
        previous_step = step;
    }
} catch (const std::exception& error) {
    std::cerr << "tank_controller: " << error.what() << "\n";
    return 1;
}
