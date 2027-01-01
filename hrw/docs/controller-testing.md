# Controller testing — the everyday skills HRW teaches

**Purpose:** the controller-testing skills Doug learns with HRW by writing controllers in C++ and
testing them against Rumoca simulations, and the order they are learned in.
**Status:** plan. Doug's learning goals, stated 2026-12-17; within CHARTER §2's existing scope (the
full pipeline from Modelica source to simulation results), so no amendment.
**Read when:** planning controller work in HRW, or choosing which test a controller needs next.

## How a controller meets a simulation

There are two routes. On the first, the plant is a Modelica model compiled by Rumoca and exported as
an FMU (Functional Mock-up Unit), and the controller is C++ that steps alongside it through the FMI
interface. This is software-in-the-loop
testing: the same arrangement as hardware-in-the-loop, with the controller running on the same
computer as the plant instead of on its own hardware. Learning how the two communicate is learning
how Rumoca works. Doug's earlier co-simulation work, and what Rumoca emits today, are in
[`vvuq-programme.md`](vvuq-programme.md).

**The second route, since 2026-12-26, is the one in use:** Rumoca's own lockstep coupling,
`rumoca sim -c <rumoca-scenario.toml>`, with the C++ controller as its own process speaking UDP and
FlatBuffers. Its worked example is `hrw/examples/cosim/tank-level`, and HRW runs it in its window
(*File → Open scenario…*; [`cosimulation-plan.md`](cosimulation-plan.md)).

## The skills

Each is checked against a stated requirement, never judged by eye.

| Skill | What it checks |
|---|---|
| **Response to a commanded change** | Rise time, overshoot, settling time and steady-state error after a step in the command. |
| **Disturbance rejection** | How far and for how long the output strays under a load, such as a torque on the pedestal. |
| **Limits** | Actuator saturation, integrator windup and rate limits. |
| **Timing** | Sample rate, computation delay, and how a sampled controller differs from the continuous-time design it came from. FMI co-simulation makes the controller a sampled loop. |
| **Robustness to the model** | The same tests with the plant's parameters changed (inertia, friction, gain), which connects to the uncertainty work in [`vvuq-programme.md`](vvuq-programme.md). |
| **Regression** | Saved baseline runs, compared with tolerances chosen deliberately, so a change to the controller shows what it broke. |
| **Sensor faults** | Noise, a stale reading or a sign error, injected on purpose. |

## The order

Each skill is learned with HRW, by hand, one test at a time.

## Where the files live

It depends on what a plant or controller is for (Doug, 2026-12-31), and its tests live with it.

| What it is for | Where it lives |
|---|---|
| Investigating a failure | How Controlled Systems Fail (HCSF), a separate public project that builds on HRW |
| A controller Doug writes from a blank file | HCSF |
| Explaining an idea | HRW, beside its walk |
| Demonstrating or testing a feature of HRW | HRW |

HCSF's will later include systematic ones: plants and controllers produced at scale, including
deliberately flawed controllers, with the failures they cause shown in HRW's views.
`hrw/examples/cosim/tank-level`, the worked example of co-simulation, is HRW's, and HCSF uses it at a
recorded commit. The rule is [`CHARTER.md`](CHARTER.md) §5, *To HCSF*.
