// The tank-level controller: the C++ half of a co-simulation with Rumoca, which runs the
// plant (TankLevel.mo).
//
// This program does not know which pacing Rumoca was given (`mode` in rumoca-scenario.toml).
// Its own loop, drawn above `while (true)`, is the same under each. The plant's is not:
//
//     lockstep:  wait for a Command  ->  set q_in from it  ->  advance dt  ->  send a Sensor
//     realtime:  set q_in from the newest Command, or keep the old q_in if none has come
//                ->  advance dt  ->  send a Sensor  ->  sleep for what is left of the period
//
// So in lockstep each command acts on the step that starts at the level it was computed from:
// sample-and-hold, as in an embedded controller at 10 Hz. In realtime a command that misses
// its step can only act on a later one.
//
// Time is read from each Sensor, not from a clock here: in lockstep the plant takes exactly
// dt per step however long either side spends computing.
//
// Settings, from the environment, so a terminal or a launcher can set them:
//
//   TANK_PERIOD_MS   0 (default): answer each Sensor at once; 60 s of lockstep take ~40 ms.
//                    100: one Command per 100 ms, as in an embedded 10 Hz task; in lockstep
//                    the plant then keeps that pace too.
//   TANK_SLOW_MS     0 (default). Otherwise take this long to work out each Command, to watch
//                    what a late one does in realtime. Leave TANK_PERIOD_MS at 0 with it.
//   TANK_DURATION    seconds of plant time to run (default 60); 0 runs until q is pressed.
//   TANK_TIMEOUT_MS  how long to wait for a Sensor once the plant has answered (default
//                    1000); 0 waits for ever. From here a paused plant and a dead one look the
//                    same, so VS Code's controller debug entry sets 0.
//
// Keys, in a terminal: + and - move the setpoint by 0.1 m, a returns it to the schedule, m
// switches the pump between automatic and manual, u and d move the manual command, q quits.
// Ctrl-C stops at once, and loses the rows not yet written to controller.csv.
//
// Output: controller.csv, one row per Sensor, in the folder it is run from.

#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <thread>

#include "flatbuffers/flatbuffers.h"
#include "operator_console.hpp"
#include "periodic_timer.hpp"
#include "pi_controller.hpp"
#include "tank_generated.h"  // written by flatc from ../tank.fbs, into the build folder
#include "udp_socket.hpp"

namespace {

// Each end listens on one port and sends to the other's; [transport.udp] in
// rumoca-scenario.toml has the same two, the other way round.
//
//   this program  4242  <------- Sensor --------  4244  Rumoca
//                 4242  -------- Command ------>  4244
constexpr const char* kHost = "127.0.0.1";
constexpr std::uint16_t kListenPort = 4242;  // Rumoca's `send`
constexpr std::uint16_t kPlantPort = 4244;   // Rumoca's `listen`

// The setpoint, unless the operator sets one.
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

// ForceDefaults matters: FlatBuffers normally leaves out a field equal to its default (0 for
// inflow), and Rumoca silently ignores a packet whose size differs from its fixed layout.
flatbuffers::DetachedBuffer pack_command(float inflow) {
    flatbuffers::FlatBufferBuilder builder(64);
    builder.ForceDefaults(true);
    builder.Finish(tank::CreateCommand(builder, inflow));
    return builder.Release();
}

// The Sensor in a datagram, or null if it is malformed: the Verifier checks that every offset
// stays inside the datagram. GetRoot<T>, because flatc writes a GetSensor() only for a schema's
// root_type, and this one, with two messages, declares none.
const tank::Sensor* read_sensor(std::span<const std::uint8_t> datagram) {
    flatbuffers::Verifier verifier(datagram.data(), datagram.size());
    if (!verifier.VerifyBuffer<tank::Sensor>(nullptr)) {
        return nullptr;
    }
    return flatbuffers::GetRoot<tank::Sensor>(datagram.data());
}

}  // namespace

int main() try {
    const double period_ms = setting("TANK_PERIOD_MS", 0.0);
    const double slow_ms = std::max(0.0, setting("TANK_SLOW_MS", 0.0));
    const double duration = setting("TANK_DURATION", 60.0);
    // Never negative: the socket would refuse it.
    const std::chrono::milliseconds patience(
        static_cast<long>(std::max(0.0, setting("TANK_TIMEOUT_MS", 1000.0))));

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

    // Received datagrams land here. FlatBuffers reads fields in place, so the buffer must be
    // aligned for them: these need 4, and 8 would do for a double too.
    alignas(8) std::array<std::uint8_t, 512> buffer{};

    // Speak first, before anything is measured, or in lockstep both sides would wait for ever.
    float inflow = 0.0f;  // the pump is off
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

    // One pass of the loop. Down the middle is the normal path; to the right, the ways out.
    //
    //   +-> receive a Sensor ------- none? --+-- plant never heard from: wait 20 ms, resend, retry
    //   |         |                          +-- our last send was refused: Rumoca has exited; stop
    //   |         |                          +-- silence for 'patience': paused, stuck or dead; stop
    //   |   the first Sensor? ------ start the timer (only when paced)
    //   |   check the packet ------- not a valid Sensor: stop (a skipped step only warns)
    //   |   apply the operator's keys
    //   |   log a row
    //   |   finished? -------------- q pressed, or time is up: stop
    //   |   COMPUTE THE COMMAND      <-- the controller (in manual, the operator)
    //   |   sleep TANK_SLOW_MS       (only when set)
    //   |   wait for the deadline    (only when paced)
    //   +-- send the Command ------> lockstep: the plant was waiting; it steps and answers
    //                                realtime: the plant did not wait; its next pass uses this
    //
    // So q is not read while the plant is silent. Any other socket error throws, and stops.
    while (true) {
        // Before the first Sensor, wait for ever (0): Rumoca may be compiling, or paused.
        //
        // How can receive() know that nobody is listening? It can't. It reports what became of
        // our last send:
        //
        //   this program            kernel                              error on our socket
        //   send()     ---------->  no socket has port 4244: drop it    REFUSED
        //              <- success -                                     REFUSED
        //   receive()  ---------->  an error is waiting: report, clear  none
        //              <- refused -
        //
        // If Rumoca is busy or paused, its port is still open: nothing is refused, and we wait.
        const auto received =
            socket.receive(buffer, heard_from_plant ? patience : std::chrono::milliseconds(0));
        if (!received) {
            // Rumoca was not listening yet. Send again, or both sides wait for ever. But never
            // once it listens: an extra command makes the plant take an extra step, and the
            // controller then stays a step behind.
            // Only 20 ms, so that in realtime we start with the plant's newest Sensor.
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
        // Deadlines count from the first Sensor, so waiting for Rumoca is not lateness.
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

        while (const auto key = console.key()) {
            const std::string said = apply_key(*key, op, controller, setpoint, level, inflow);
            if (!said.empty()) {
                std::cout << "t = " << t << " s: " << said << "\n";
            }
        }
        setpoint = op.setpoint.value_or(scheduled_setpoint(t));

        // A row mixes two passes, because this pass has not computed or waited yet:
        //
        //   last pass:  receive -> keys -> log -> compute -> wait -> send
        //                                            |         |
        //                                         inflow    late_us
        //                                            |         |
        //   this pass:  receive -> keys -> LOG <-----+---------+
        //                  |         |
        //   time, step, level       setpoint, mode
        //
        // In lockstep the plant used that inflow for the step that just ended. In realtime it may
        // have used an older one.
        csv << t << ',' << step << ',' << setpoint << ',' << level << ',' << inflow << ','
            << (op.manual ? "manual" : "auto") << ',' << late_us << '\n';

        if (op.quit || (duration > 0.0 && t >= duration)) {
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
        command = pack_command(inflow);

        if (slow_ms > 0.0) {
            std::this_thread::sleep_for(std::chrono::duration<double, std::milli>(slow_ms));
        }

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
