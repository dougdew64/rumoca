// The tank-level controller: the C++ half of a lockstep co-simulation with Rumoca.
//
// Rumoca runs the plant (TankLevel.mo) and, in lockstep mode, repeats one cycle per step:
//
//     wait for a Command  ->  set q_in from it  ->  advance the plant dt  ->  send a Sensor
//
// This program is the other half of that cycle:
//
//     send a Command  ->  wait for the Sensor  ->  compute the next Command  ->  send it ...
//
// Because Rumoca waits for a Command before its first step, the controller must speak
// first, before it has measured anything; that first command is u = 0 (pump off) and holds
// for the first step only. After that, the command applied over each step is computed from
// the level at the start of that step: a sample-and-hold controller, which is what an
// embedded controller running at 10 Hz is.
//
// Time comes from the plant. In lockstep there is no wall clock: the plant takes exactly dt
// per step however long either side spends computing, so the controller reads time from each
// Sensor rather than from a clock of its own. (Rumoca's "realtime" mode is the other choice:
// the plant keeps wall-clock pace and a slow controller simply misses steps.)
//
// Output: controller.csv, one row per sensor packet, in the folder it is run from.

#include <array>
#include <chrono>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <span>
#include <stdexcept>

#include "flatbuffers/flatbuffers.h"
#include "pi_controller.hpp"
#include "tank_generated.h"  // written by flatc from ../tank.fbs, into the build folder
#include "udp_socket.hpp"

namespace {

// Where the two ends listen; these must mirror [transport.udp] in rumoca-scenario.toml
// (swapped: what Rumoca sends to, the controller listens on).
constexpr const char* kHost = "127.0.0.1";
constexpr std::uint16_t kListenPort = 4242;  // Rumoca's `send`
constexpr std::uint16_t kPlantPort = 4244;   // Rumoca's `listen`

// How long the run lasts, in plant time.
constexpr double kDuration = 60.0;  // s

// The setpoint the controller tracks: a step up at 5 s and a step down at 35 s.
double setpoint_at(double t) {
    if (t < 5.0) return 0.5;
    if (t < 35.0) return 1.0;
    return 0.7;
}

// Gains for this plant. Around a 1 m level, the tank behaves like a first-order lag with a
// time constant of about A / (k / (2*sqrt(h))) = 2 / 0.2 = 10 s; these gains bring it to
// a new setpoint in a few seconds without much overshoot. The pump delivers 0 to 1 m3/s.
constexpr PiController::Gains kGains{.kp = 2.0, .ki = 0.4, .u_min = 0.0, .u_max = 1.0};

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

}  // namespace

int main() try {
    UdpSocket socket(kHost, kListenPort, kHost, kPlantPort);
    PiController controller(kGains);

    std::ofstream csv("controller.csv");
    csv << "time,step,setpoint,level,inflow\n";

    // Received datagrams land here. alignas(8): FlatBuffers reads fields in place, so the
    // buffer must be aligned at least as strictly as the widest field.
    alignas(8) std::array<std::uint8_t, 512> buffer{};

    float inflow = 0.0f;  // the first command: nothing measured yet, so the pump is off
    auto command = pack_command(inflow);
    std::cout << "Command packets are " << command.size()
              << " bytes (Rumoca prints the size it expects as it starts).\n";
    socket.send({command.data(), command.size()});

    double previous_time = 0.0;
    long previous_step = -1;
    bool heard_from_plant = false;

    while (true) {
        const auto received = socket.receive(buffer, std::chrono::milliseconds(1000));
        if (!received) {
            // Before the first Sensor, a timeout usually means Rumoca was not listening yet
            // when the first Command went out, and UDP does not queue for a socket that does
            // not exist. Both sides would then wait forever, so send the command again. Once
            // the plant has answered, a resend could make it take an extra step, so a timeout
            // then is an error.
            if (!heard_from_plant) {
                std::cout << "Waiting for Rumoca (start it with rumoca sim -c rumoca-scenario.toml)...\n";
                socket.send({command.data(), command.size()});
                continue;
            }
            std::cerr << "No sensor packet for 1 s after step " << previous_step
                      << "; did Rumoca stop?\n";
            return 1;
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
        const double setpoint = setpoint_at(t);
        // `inflow` here is still the command that was applied over the step that just ended.
        csv << t << ',' << step << ',' << setpoint << ',' << level << ',' << inflow << '\n';

        if (t >= kDuration) {
            std::cout << "Done at t = " << t << " s; wrote controller.csv. "
                      << "Press q in Rumoca's terminal to stop the plant.\n";
            return 0;
        }

        const double dt = t - previous_time;  // plant time since the last packet: Rumoca's dt
        inflow = static_cast<float>(controller.update(setpoint, level, dt));
        command = pack_command(inflow);
        socket.send({command.data(), command.size()});

        previous_time = t;
        previous_step = step;
    }
} catch (const std::exception& error) {
    std::cerr << "tank_controller: " << error.what() << "\n";
    return 1;
}
