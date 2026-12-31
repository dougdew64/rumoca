// A PI controller with output limits and anti-windup.
//
// It knows nothing about tanks, sockets or Rumoca: it turns a setpoint and a measurement
// into a command. Keeping it pure is what lets test_pi_controller.cpp check it without a
// plant, and what would let the same class run on an embedded target unchanged.
#pragma once

#include <algorithm>

class PiController {
public:
    struct Gains {
        double kp;     // proportional gain: command per unit of error
        double ki;     // integral gain: command per unit of error per second
        double u_min;  // the actuator's limits; the command never leaves [u_min, u_max]
        double u_max;
    };

    explicit PiController(Gains gains) : gains_(gains) {}

    // One control step: the command to apply for the next dt seconds.
    //
    // u = kp*e + integral, clamped to the limits; the integral accumulates ki*e*dt, except:
    //
    //   kp*e + integral is     below the setpoint (e > 0)     above it (e < 0)
    //   above u_max            u_max,  integral FROZEN        u_max,  integral falls
    //   within the limits      as is,  integral rises         as is,  integral falls
    //   below u_min            u_min,  integral rises         u_min,  integral FROZEN
    //
    // That is anti-windup. Unfrozen, the integral would keep growing while the pump is
    // already flat out, and the level would overshoot badly once it got there.
    double update(double setpoint, double measurement, double dt) {
        const double error = setpoint - measurement;
        const double candidate = integral_ + gains_.ki * error * dt;
        const double unclamped = gains_.kp * error + candidate;
        const double u = std::clamp(unclamped, gains_.u_min, gains_.u_max);

        const bool pinned_high = unclamped > gains_.u_max && error > 0.0;
        const bool pinned_low = unclamped < gains_.u_min && error < 0.0;
        if (!pinned_high && !pinned_low) {
            integral_ = candidate;
        }
        return u;
    }

    // Bumpless transfer, on the way back from manual: set the integral so that the next output
    // equals the command the operator left. A stale integral would make the output jump.
    void take_over_from(double manual_command, double setpoint, double measurement) {
        const double u = std::clamp(manual_command, gains_.u_min, gains_.u_max);
        integral_ = u - gains_.kp * (setpoint - measurement);
    }

    double integral() const { return integral_; }

private:
    Gains gains_;
    double integral_ = 0.0;
};
