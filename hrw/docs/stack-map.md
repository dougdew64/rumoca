# The map of the stack

**Purpose:** the ideas HRW helps teach, from evidence down to hardware, and how they depend on one another.
**Status:** accepted by Doug on 2026-12-30, so every ID in it is permanent.
**Read when:** choosing what a feature or a walk should teach, or looking up an ID.

*Generated from [`stack-map.json`](stack-map.json) by `cargo run -p hrw --example gen_stack_map`. Edit that file, not this one.*

74 ideas in 8 layers, and 23 links. Sources were checked on 2026-12-30; whatever was not checked says so.

## The grid

![The grid: layers as rows, ideas as cells, links as lines](stack-map.svg)

**The colors describe HRW, never its user.** *Shows it*: Doug has agreed that HRW really teaches the idea: it can be seen happening in a real run, HRW explains it there, and changing something changes the result. *Not reviewed*: Claude has named a view, a walk or code that might, and the two have not reviewed it yet. *Points to it*: a document here names a source for it. *None*: nothing, or a review found that a part of that test is missing; each layer's table says which part. The sources this map was checked against do not count, or no cell would be empty. An empty cell is not a task. Numbers in a cell are its links.

| Layer | shows it | not reviewed | points to it | none |
|---|---|---|---|---|
| Evidence (VVUQ) | 0 | 3 | 6 | 1 |
| Controls | 0 | 6 | 0 | 5 |
| Modeling | 0 | 7 | 0 | 0 |
| Mathematics | 0 | 5 | 0 | 6 |
| Compilation and simulation | 0 | 9 | 0 | 0 |
| Controller software | 0 | 0 | 0 | 8 |
| Linux | 0 | 0 | 0 | 9 |
| Hardware | 0 | 2 | 0 | 7 |
| *Links* | 0 | 11 | 0 | 12 |

## Links

### 1. A late wake-up costs stability margin

`link.late-command`: `hardware.interrupts` → `linux.timers` → `linux.scheduling` → `rumoca.pacing` → `controls.margins`

A timer expires, but the scheduler runs the controller late, so its command leaves late. Delay in a loop uses up its delay margin.

- **Where it applies:** Realtime pacing only: in lockstep the plant waits, so lateness costs nothing. In realtime, Rumoca reads commands at the start of each pass, so a command that is late but still in time for its pass also costs nothing. One that misses the pass waits a whole pass. The tank may be too slow to show the loss clearly.
- **HRW today:** none
- **Could be shown with:** none yet: needs a plant faster than the tank
- **Checked against:** Linux manual pages: clock_nanosleep(2), sched(7); Åström and Murray, Feedback Systems, second edition: 10.3, Stability Margins; Rumoca's source, in this repository: scheduled_sim/executor.rs, run_one_frame

### 2. A page fault can make a controller late

`link.page-fault-late`: `hardware.virtual-memory` → `linux.memory-locking` → `controls.sampling`

If a page the controller needs is not in memory, the program stops until it is. Locking its memory removes that cause of delay.

- **Where it applies:** Realtime pacing and real hardware.
- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Linux manual pages: mlock(2)

### 3. Hardware in the loop needs real time

`link.hil-needs-time`: `evidence.in-the-loop` → `rumoca.pacing` → `linux.scheduling`

Real hardware does not wait for a simulation. A lockstep test can show that a control law is right, but not that the controller is fast enough.

- **Where it applies:** Lockstep tests the logic; realtime tests the timing.
- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 6
- **Could be shown with:** TankLevel, walk stop 6
- **Checked against:** Rumoca's source, in this repository: scheduled_sim/executor.rs, run_one_frame; Åström and Murray, Feedback Systems, second edition: 15.2, System and Control Design

### 4. Each new command restarts the solver

`link.command-restarts-solver`: `controls.sampling` → `rumoca.cosimulation` → `rumoca.integration`

A held command changes in jumps. Each jump gives the plant's equation a new slope, so the solver's history no longer fits and Rumoca restarts it at low order. An unchanged command does not.

- **Where it applies:** Any co-simulation. How often commands change affects the solver's work as well as the control.
- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-648209e301eb88b4/walk.json), stop 3
- **Could be shown with:** TankLevel: the walk on what each command does to the solver
- **Checked against:** Rumoca's source, in this repository: rumoca-solver: fmi_me/session/inputs.rs

### 5. Unchanged means the same bits

`link.same-bits`: `hardware.floating-point` → `software.messages` → `rumoca.integration`

Rumoca compares a new command with the last one bit for bit. A difference too small to matter to the tank still restarts the solver.

- **Where it applies:** Any co-simulation.
- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-648209e301eb88b4/walk.json), stop 4
- **Could be shown with:** TankLevel near its setpoint
- **Checked against:** Rumoca's source, in this repository: rumoca-solver: fmi_me/session/inputs.rs

### 6. The controller's integral is a sum

`link.integral-is-a-sum`: `controls.integral` → `math.integral` → `controls.sampling`

The control law contains an integral, but the program adds error times gain times the time step on each pass. A shorter step brings the sum closer to the integral.

- **Where it applies:** Every sampled controller.
- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 3
- **Could be shown with:** TankLevel
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 11.5, Implementation, equation 11.17; HRW's examples and test models, in this repository: pi_controller.hpp, update

### 7. Gains are chosen from a linearized plant

`link.gains-from-slope`: `modeling.conservation` → `math.linearization` → `controls.stability`

The tank's outflow follows a square root. Near one level it is almost a straight line, whose slope gives the time constant the gains were chosen for. At another level the slope differs, and so does the response.

- **Where it applies:** Any nonlinear plant with a linear controller.
- **HRW today:** none
- **Could be shown with:** TankLevel at 0.5 m and at 1 m
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 6.4, Linearization; HRW's examples and test models, in this repository: main.cpp, the comment on kGains

### 8. Eigenvalues decide stability

`link.eigenvalues-stability`: `math.eigenvalues` → `controls.stability`

A linear system settles when every eigenvalue of its matrix has a negative real part. Feedback works by moving them.

- **Where it applies:** Linear systems, and nonlinear ones near an equilibrium.
- **HRW today:** none
- **Could be shown with:** TankLevel, linearized
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 5.3, Stability, and chapter 7, State Feedback

### 9. Far-apart rates make a model stiff

`link.stiffness`: `math.eigenvalues` → `modeling.abstraction` → `rumoca.integration`

When one part of a model settles far faster than the rest, an explicit method must take steps small enough for the fast part long after it has died away. An implicit method such as BDF need not. Leaving the fast part out of the model is the other cure.

- **Where it applies:** Models that mix, for example, electrical and mechanical parts.
- **HRW today:** none
- **Could be shown with:** BenchActuator; StiffDecay
- **Checked against:** VanderZee and Heath, Interactive Educational Modules in Scientific Computing: Stiff ODEs; HRW's examples and test models, in this repository: test-models/BenchActuator.mo and StiffDecay.mo

### 10. A connection becomes conservation equations

`link.connect-to-equations`: `modeling.connections` → `modeling.conservation` → `rumoca.flattening`

The modeler draws a connection. Flattening writes the equations it stands for: across variables equal, through variables summing to zero.

- **Where it applies:** Every model with a connect.
- **HRW today:** not reviewed; the closest is the `Flatten/Connections` view
- **Could be shown with:** RotationalInertia; ScopedConnect
- **Checked against:** Tiller, Modelica by Example: Component Models; Rumoca's source, in this repository: rumoca-phase-flatten: connections/equation_generation.rs

### 11. A rigid coupling raises the index

`link.rigid-means-index`: `modeling.abstraction` → `math.chain-rule` → `rumoca.index-reduction`

Modeling a gear as perfectly rigid ties two states together. The solver then needs derivatives of that constraint, which the model never wrote. A little flexibility removes the problem, but may make the model stiff.

- **Where it applies:** Mechanical models with ideal gears, links or closed chains.
- **HRW today:** none
- **Could be shown with:** Drivetrain; CartesianPendulum
- **Checked against:** HRW's examples and test models, in this repository: test-models/Drivetrain.mo and CartesianPendulum.mo
- **Unchecked:** The last sentence is the map's own reasoning.

### 12. Each implicit step is solved by Newton's method

`link.newton-in-the-solver`: `math.partial-derivatives` → `math.newton` → `math.linear-systems` → `rumoca.integration`

BDF's new point satisfies an equation that contains it. Newton's method solves that equation, using the Jacobian and one linear system for each iteration.

- **Where it applies:** Runs that use the BDF solver.
- **HRW today:** none
- **Could be shown with:** TankLevel; NonlinearLoop
- **Checked against:** VanderZee and Heath, Interactive Educational Modules in Scientific Computing: BDF Methods; Rumoca's source, in this repository: rumoca-solver-diffsol: me_integrator.rs

### 13. The chain rule computes the Jacobian

`link.chain-rule-ad`: `math.chain-rule` → `math.partial-derivatives` → `rumoca.integration`

Rumoca does not estimate its derivatives from differences. It applies the chain rule to each operation of the compiled equations, which is automatic differentiation.

- **Where it applies:** Every model Rumoca simulates with an implicit solver.
- **HRW today:** none
- **Could be shown with:** NonlinearLoop
- **Checked against:** Rumoca's source, in this repository: rumoca-eval-solve: ad.rs, reverse.rs

### 14. Dropped Taylor terms set the step size

`link.taylor-step`: `math.taylor` → `rumoca.integration` → `evidence.verification`

A method's error at each step comes from the Taylor terms it leaves out. The solver keeps its estimate of that error below a tolerance by changing the step, so the tolerance is part of the evidence for a result.

- **Where it applies:** Every run with an adaptive solver.
- **HRW today:** none
- **Could be shown with:** HarmonicOscillator at several tolerances
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 10.2, Taylor Polynomials; NASA-STD-7009B, Standard for Models and Simulations (2024): numerical error estimates

### 15. An event ends one smooth problem and starts another

`link.events-restart`: `modeling.events` → `rumoca.events` → `math.differential-equations`

A solver assumes smooth behavior. At an event the equations or the values jump, so the solver stops exactly there and starts again from new initial values.

- **Where it applies:** Models with conditions, when or reinit.
- **HRW today:** not reviewed; the closest is [walk Night](../walks/HCF/Night/Night-7984f09d5d0c970b/walk.json), stop 2
- **Could be shown with:** BouncingBall
- **Checked against:** Tiller, Modelica by Example: Events; Rumoca's source, in this repository: rumoca-solver: fmi_me/kernel.rs

### 16. A limit must live somewhere

`link.limit-lives-somewhere`: `modeling.abstraction` → `controls.saturation` → `evidence.validation`

TankLevel accepts any inflow; the pump's limit is only in the controller. Take it out of the controller, and the simulated pump delivers whatever is asked. A test cannot reveal a problem with a limit that neither side contains.

- **Where it applies:** Every plant with an actuator.
- **HRW today:** none
- **Could be shown with:** TankLevel
- **Checked against:** HRW's examples and test models, in this repository: TankLevel.mo; main.cpp, kGains

### 17. Uncertain parameters test robustness

`link.parameters-to-robustness`: `modeling.parameters` → `evidence.uncertainty` → `controls.robustness`

A real plant's parameters are known only within a range. Running one controller across that range shows whether it works for the plant, or only for the model.

- **Where it applies:** Every plant.
- **HRW today:** none
- **Could be shown with:** TankLevel with A and k varied
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 13.1, Modeling Uncertainty; NASA-STD-7009B, Standard for Models and Simulations (2024): Uncertainty Characterization

### 18. Verify before validating

`link.verify-first`: `rumoca.integration` → `evidence.verification` → `evidence.validation`

If a simulation disagrees with a measurement, the physics may be wrong or the arithmetic may be. Bounding the numerical error first leaves only the physics in question.

- **Where it applies:** Any comparison with measured data.
- **HRW today:** none
- **Could be shown with:** none yet: needs measured data
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): verification prior to validation

### 19. Separate logic is testable logic

`link.testable-law`: `software.pure-logic` → `software.testing` → `evidence.verification`

Because the control law knows nothing of sockets, its tests need no plant and no network. A failure then points at the law itself.

- **Where it applies:** Every controller.
- **HRW today:** not reviewed; the closest is [test_pi_controller.cpp](../examples/cosim/tank-level/controller/test_pi_controller.cpp)
- **Could be shown with:** TankLevel's PiController
- **Checked against:** HRW's examples and test models, in this repository: pi_controller.hpp, test_pi_controller.cpp

### 20. An object owns the descriptor

`link.owned-descriptor`: `software.ownership` → `linux.descriptors`

The kernel tracks a descriptor only as a number, so a program can forget to close it, or close it twice. A class that owns it closes it exactly once.

- **Where it applies:** Every socket, file and timer.
- **HRW today:** not reviewed; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** UdpSocket
- **Checked against:** C++ Core Guidelines: R.1, C.21; HRW's examples and test models, in this repository: udp_socket.hpp

### 21. A lost message can stop a lockstep run

`link.lost-datagram`: `linux.sockets` → `rumoca.cosimulation` → `software.errors`

UDP may lose a message. In lockstep the plant waits for a command and the controller waits for a reading, so losing either one leaves both waiting. The controller needs a timeout to notice.

- **Where it applies:** Lockstep. In realtime the plant goes on with the old command.
- **HRW today:** not reviewed; the closest is [main.cpp](../examples/cosim/tank-level/controller/main.cpp)
- **Could be shown with:** TankLevel: its first command is sent again until the plant answers
- **Checked against:** Linux manual pages: udp(7); HRW's examples and test models, in this repository: main.cpp, the receive loop

### 22. Pausing in a debugger can look like an error

`link.interrupted-wait`: `linux.signals` → `linux.waiting` → `software.errors`

When a program is paused and resumed, a waiting call may return early with EINTR. Nothing failed, so correct code waits again.

- **Where it applies:** Any program that waits, above all one being debugged.
- **HRW today:** not reviewed; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** UdpSocket::receive
- **Checked against:** Linux manual pages: signal(7); HRW's examples and test models, in this repository: udp_socket.hpp, receive

### 23. Types become bytes both sides must agree on

`link.bytes-on-the-wire`: `hardware.byte-order` → `software.messages` → `rumoca.cosimulation`

A port number is sent in network byte order, and a FlatBuffers number in little-endian. Rumoca accepts only a message of exactly the size it expects.

- **Where it applies:** Any co-simulation over a network interface.
- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 6; [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** tank.fbs; pack_command in main.cpp
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 4.7, Integer Byte Order; FlatBuffers documentation: Internals; Rumoca's source, in this repository: scheduled_sim/executor.rs, drain_udp

## Evidence (VVUQ)

Whether a simulation's result deserves to be believed, and for what purpose. The programme is in vvuq-programme.md.

**Requirements and acceptance criteria** (`evidence.requirements`). Say what the system must do in terms that can be checked, before running anything. A result is then accepted or rejected by a stated rule, not by eye.

- **HRW today:** none
- **Could be shown with:** TankLevel: a stated overshoot and settling time for the step at 5 s
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 15.2, System and Control Design; NASA-STD-7009B, Standard for Models and Simulations (2024): acceptance criteria

**Verification** (`evidence.verification`). Did we build it right? Check that a model or program does what its specification says, and that the numerical answer is close to the exact solution of its equations.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 6; [test_pi_controller.cpp](../examples/cosim/tank-level/controller/test_pi_controller.cpp)
- **Could be shown with:** HarmonicOscillator, whose exact solution is known; test_pi_controller.cpp
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Verification; Åström and Murray, Feedback Systems, second edition: 15.2, System and Control Design

**The referent** (`evidence.referent`). The data, knowledge or theory a simulation is compared against. A comparison is worth no more than its referent.

- **HRW today:** not reviewed; the closest is [walk Night-model](../walks/HCF/Night/Night-model-283d7776b2db53dd/walk.json), stop 1
- **Could be shown with:** a closed-form solution; the same model in System Modeler; measurements from a robot, later
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Referent

**Calibration** (`evidence.calibration`). Adjust a model's parameters until it agrees better with a referent. Agreement with the data used for tuning does not show that the model predicts anything else.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** TankLevel: fitting the outflow coefficient k to a recorded run
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Calibration; the second sentence is the map's own reasoning

**Validation** (`evidence.validation`). Did we build the right thing? Find how well a model represents the real world, for the use it is meant for.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** a robot's joint, once one can be measured
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Validation; Åström and Murray, Feedback Systems, second edition: 15.2, System and Control Design

**Uncertainty** (`evidence.uncertainty`). Name every source of doubt in a result: natural variation, imprecise parameters, measurement and numerical error. Then say how large each one is.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** TankLevel: A and k known only within a range
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definitions of Uncertainty Characterization and Aleatory Uncertainty

**Sensitivity analysis** (`evidence.sensitivity`). Find which inputs and parameters the result depends on most, so that effort goes to the ones that matter.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** TankLevel: runs with k, A, kp and ki varied one at a time
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Sensitivity Analysis

**Domain of validation and coverage** (`evidence.domain`). The set of conditions for which a model has been shown to agree with its referent. Coverage asks how much of the intended use those conditions reach.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** TankLevel: the levels and setpoints actually tried
- **Checked against:** NASA-STD-7009B, Standard for Models and Simulations (2024): definition of Domain of Validation
- **Unchecked:** Coverage of an operating domain is ISO 34502 and ISO 34503, whose text has not been read.

**Software and hardware in the loop** (`evidence.in-the-loop`). Test the real controller against a simulated plant. First the software alone, then the hardware too, as real parts replace their models.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 1
- **Could be shown with:** TankLevel, which is software in the loop
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 15.2, System and Control Design

**The safety case** (`evidence.safety-case`). A structured argument that the evidence supports the claim that a system is acceptably safe.

- **HRW today:** points to it: [vvuq-programme.md](../docs/vvuq-programme.md)
- **Could be shown with:** none yet
- **Unchecked:** UL 4600 is the source, and its text has not been read.

## Controls

How a controller makes a physical system do what is asked of it.

**Dynamics and state** (`controls.state`). The state is the smallest useful summary of a system's past: with it and the inputs to come, the future can be predicted. For a physical system it accounts for stored mass, momentum and energy.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 2
- **Could be shown with:** TankLevel: the level h; SingleInertia: two states
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 3.2, State Space Models

**Feedback** (`controls.feedback`). Measure the result, and let it change the command. Plant and controller then influence each other, so neither can be understood alone.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 2
- **Could be shown with:** TankLevel
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 1.1, What Is Feedback?

**Proportional action** (`controls.proportional`). A command in proportion to the present error. Alone, it can leave a steady error, which shrinks as the gain grows.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 3
- **Could be shown with:** TankLevel, walk stop 3
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 11.1, Basic Control Functions

**Integral action** (`controls.integral`). A command that accumulates past error, so it can supply what is needed even when the present error is zero.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 3
- **Could be shown with:** TankLevel, walk stop 3
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 7.4, Integral Action, and 11.1, Basic Control Functions

**Limits and windup** (`controls.saturation`). Every actuator has limits. While a command is held at one, an integral that keeps growing is useless and has to be undone later, unless the controller prevents it.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 4; [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 5
- **Could be shown with:** TankLevel, walk stops 4 and 5
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 11.4, Integral Windup

**Sampling and delay** (`controls.sampling`). A computer reads, computes and commands at intervals. Between commands the plant runs on the last one, and the time from reading to acting is a delay inside the loop.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-648209e301eb88b4/walk.json), stop 1
- **Could be shown with:** TankLevel: one command per 0.1 s
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 11.5, Implementation, and 14.1, System Design Considerations

**Disturbances and noise** (`controls.disturbances`). A load disturbance pushes the plant; measurement noise corrupts the reading. A controller that reacts strongly to the first tends to react to the second too.

- **HRW today:** none
- **Could be shown with:** none yet: TankLevel has neither
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 12.1, Sensitivity Functions
- **Deferred:** Noise as a random process is deferred by the charter (section 2).

**Equilibrium and stability** (`controls.stability`). An equilibrium is a state the system stays in if left alone. It is asymptotically stable if the system returns to it after a small push. Feedback can create stability or destroy it.

- **HRW today:** none
- **Could be shown with:** TankLevel at a steady level; CartesianPendulum
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 5.2, Qualitative Analysis, and 5.3, Stability

**Frequency response and margins** (`controls.margins`). How a system answers a steady oscillation at each frequency. For a closed loop, the margins say how much extra gain, lag or delay it can take before it becomes unstable.

- **HRW today:** none
- **Could be shown with:** none yet: a plant faster than the tank would show it better
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 9.1, Frequency Domain Modeling, and 10.3, Stability Margins

**Robustness** (`controls.robustness`). A controller is designed for a model and meets a real plant. Robustness is keeping stability and performance when the two differ.

- **HRW today:** none
- **Could be shown with:** TankLevel with A or k changed and the gains left alone
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 13.1, Modeling Uncertainty

**Estimation** (`controls.estimation`). Work out states that are not measured, from the ones that are and a model. The Kalman filter is the best-known method.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 8.2, State Estimation
- **Deferred:** Deferred by the charter (section 2).

## Modeling

How a physical system is written down as equations, in Modelica.

**Choosing what to model** (`modeling.abstraction`). A model leaves things out on purpose. What may be left out depends on the question the model has to answer.

- **HRW today:** not reviewed; the closest is [walk Night-model](../walks/HCF/Night/Night-model-283d7776b2db53dd/walk.json), stop 9
- **Could be shown with:** TankLevel leaves out the pump's limit
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 3.1, Modeling Concepts

**Conservation** (`modeling.conservation`). Mass, energy, momentum and charge are neither made nor lost, so what is stored changes at the rate in minus the rate out. Many plant equations begin as this balance.

- **HRW today:** not reviewed; the closest is [walk Night-model](../walks/HCF/Night/Night-model-283d7776b2db53dd/walk.json), stop 5
- **Could be shown with:** TankLevel: A * der(h) = q_in - q_out
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 3.1, Modeling Concepts; Tiller, Modelica by Example: Components, Heat Transfer

**Acausal connections** (`modeling.connections`). A connection says what two parts share, not which drives which. Across variables become equal, and through variables sum to zero.

- **HRW today:** not reviewed; the closest is the `Flatten/Connections` view
- **Could be shown with:** RotationalInertia; Drivetrain
- **Checked against:** Tiller, Modelica by Example: Connectors, and Simple Domains

**Components and reuse** (`modeling.components`). Write one physical effect once, as a model, and build systems by connecting instances of it.

- **HRW today:** not reviewed; the closest is the `Instantiate/Anatomy` view; [walk Night-model](../walks/HCF/Night/Night-model-283d7776b2db53dd/walk.json), stop 3
- **Could be shown with:** MotorWithBrake; HCF's Night, built from Rbmk.mo
- **Checked against:** Tiller, Modelica by Example: Component Models, and Heat Transfer

**Variables, parameters and units** (`modeling.parameters`). Variables change during a run; parameters are fixed before it. Units show whether an equation could be true at all.

- **HRW today:** not reviewed; the closest is [walk Night-model](../walks/HCF/Night/Night-model-283d7776b2db53dd/walk.json), stop 5
- **Could be shown with:** TankLevel: A and k
- **Checked against:** Tiller, Modelica by Example: Variables, and Getting Physical

**Initial conditions** (`modeling.initial`). The equations say how a system changes, not where it starts. A model must also settle the starting value of each state.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 3
- **Could be shown with:** RcCircuit; OverInitRc
- **Checked against:** Tiller, Modelica by Example: Initialization

**Discrete behavior** (`modeling.events`). Some things happen at an instant: a ball lands, a brake locks, a clock ticks. Modelica writes them with conditions and when.

- **HRW today:** not reviewed; the closest is [walk Night](../walks/HCF/Night/Night-7984f09d5d0c970b/walk.json), stop 2
- **Could be shown with:** BouncingBall; ThresholdCounter
- **Checked against:** Tiller, Modelica by Example: Events, and When

## Mathematics

What the equations mean, and how their solutions are approximated.

**The derivative** (`math.derivative`). How fast one quantity changes as another does. Modelica writes the rate of change in time as der(x).

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 2
- **Could be shown with:** TankLevel: der(h)
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 3.3, The Derivative

**Differential equations** (`math.differential-equations`). An equation that gives a quantity's rate of change. With a starting value, it determines what happens next. A continuous model is a system of them, usually with algebraic equations beside them.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 1
- **Could be shown with:** every model with a der()
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 4.1, Modelling with Differential Equations, and 4.2, Solutions of Differential Equations

**Solving by small steps** (`math.successive-approximation`). Follow the rate of change for a short step, then ask again. Smaller steps come closer to the solution. This is Euler's method, the ancestor of every solver.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 4
- **Could be shown with:** HarmonicOscillator; lecture-01-euler.md
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 2.2, Euler's Method

**The integral** (`math.integral`). The accumulated total of a changing quantity. The fundamental theorem links it to the derivative: accumulating a rate gives the change.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 3
- **Could be shown with:** TankLevel: the controller's integral term
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 6.3, The Integral, and 6.4, The Fundamental Theorem of Calculus

**The chain rule** (`math.chain-rule`). When one quantity depends on another that depends on a third, the rates multiply.

- **HRW today:** not reviewed; the closest is [walk TankLevel2-cosim](../walks/plain/TankLevel2/TankLevel2-cosim-d027b04863a645d2/walk.json), stop 4
- **Could be shown with:** CartesianPendulum: differentiating its length constraint
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 3.6, The Chain Rule

**Partial derivatives and the Jacobian** (`math.partial-derivatives`). How a result changes with one input while the others stay fixed. The Jacobian is the table of all of them for a system of equations.

- **HRW today:** none
- **Could be shown with:** NonlinearLoop
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 3.7, Partial Derivatives; Åström and Murray, Feedback Systems, second edition: 6.4, Linearization (for the Jacobian)

**Local linearity** (`math.linearization`). Seen closely enough, a smooth curve looks straight. So a nonlinear system near an operating point can be studied as a linear one.

- **HRW today:** none
- **Could be shown with:** TankLevel near 1 m: the square root becomes a straight line
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 3.2, Microscopes and Local Linearity; Åström and Murray, Feedback Systems, second edition: 6.4, Linearization

**Newton's method** (`math.newton`). Solve an equation by replacing the curve with its tangent, solving that, and repeating from the answer.

- **HRW today:** none
- **Could be shown with:** NonlinearLoop
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 5.5, Newton's Method

**Taylor polynomials** (`math.taylor`). Approximate a function near a point by a polynomial that matches its derivatives there. The terms left out are the error.

- **HRW today:** none
- **Could be shown with:** HarmonicOscillator: error against step size
- **Checked against:** Callahan and others, Calculus in Context (2008 edition): 10.2, Taylor Polynomials

**Systems of linear equations** (`math.linear-systems`). Several equations in several unknowns, written as one matrix equation. There may be one solution, none, or infinitely many.

- **HRW today:** none
- **Could be shown with:** ProportionalLoop; OverDeterminedShaft
- **Checked against:** Margalit and Rabinoff, Interactive Linear Algebra: Systems of Linear Equations, and Matrix Equations

**Eigenvalues** (`math.eigenvalues`). Directions a matrix only stretches, and by how much. For a linear differential equation they give the rates at which its parts grow, decay or oscillate.

- **HRW today:** none
- **Could be shown with:** BenchActuator: a fast and a slow rate; StiffDecay
- **Checked against:** Margalit and Rabinoff, Interactive Linear Algebra: Eigenvalues and Eigenvectors; Åström and Murray, Feedback Systems, second edition: 6.2, The Matrix Exponential

## Compilation and simulation

What Rumoca does with a model. The first seven ideas are the charter's seven arcs (CHARTER.md, 4.2), which says what each covers; the last two are co-simulation, which the arcs do not cover.

**Parse, resolve, typecheck** (`rumoca.names`). Turn text into a tree, connect every name to its declaration, and check that types agree. Charter arc 1.

- **HRW today:** not reviewed; the closest is the `Parse` view; the `Resolve` view; the `Typecheck` view
- **Could be shown with:** SingleInertia; UndefinedRef
- **Checked against:** Rumoca's source, in this repository: rumoca-phase-parse, rumoca-phase-resolve, rumoca-phase-typecheck

**Instantiate and flatten** (`rumoca.flattening`). Turn a hierarchy of components into one flat list of variables and equations. Charter arc 2.

- **HRW today:** not reviewed; the closest is the `Instantiate/Anatomy` view; the `Flatten/FlatEquations` view
- **Could be shown with:** Drivetrain; ScopedConnect
- **Checked against:** Rumoca's source, in this repository: rumoca-phase-instantiate, rumoca-phase-flatten

**Matching and ordering** (`rumoca.matching`). Decide which equation determines which unknown, then the order to solve them in, finding the groups that must be solved together. Charter arc 3.

- **HRW today:** not reviewed; the closest is the `Structural/MatchingAnim` view; the `Structural/TarjanAnim` view
- **Could be shown with:** ProportionalLoop; TwoLoops
- **Checked against:** Rumoca's source, in this repository: rumoca-phase-structural: matching.rs, tarjan.rs, blt.rs, tearing.rs

**Index reduction** (`rumoca.index-reduction`). Handle a constraint that ties states together, which an ordinary solver cannot take as it stands. Charter arc 4.

- **HRW today:** not reviewed; the closest is the `IndexReduction` view
- **Could be shown with:** CartesianPendulum; Drivetrain
- **Checked against:** Rumoca's source, in this repository: rumoca-phase-solve: state_selection.rs

**Initialization** (`rumoca.initialization`). Find a consistent set of values for every variable at the start. Charter arc 5.

- **HRW today:** not reviewed; the closest is the `Initialization` view
- **Could be shown with:** MeasuredOscillator; OverInitRc
- **Checked against:** Rumoca's source, in this repository: rumoca-solver: fmi_me/kernel.rs, enter_initialization_mode

**Events** (`rumoca.events`). Find the instant a condition changes, stop there, apply what the model says, and start again. Charter arc 6.

- **HRW today:** not reviewed; the closest is the `Events` view; [walk Night](../walks/HCF/Night/Night-7984f09d5d0c970b/walk.json), stop 4
- **Could be shown with:** BouncingBall; GearWithBrake
- **Checked against:** Rumoca's source, in this repository: rumoca-solver: fmi_me/kernel.rs, event indicators and event mode

**Integration** (`rumoca.integration`). Advance the states through time, choosing step size and order to keep the error small. BDF uses several past points and solves an equation at each step, which suits stiff models. Charter arc 7.

- **HRW today:** not reviewed; the closest is [walk FirstOrder](../walks/plain/FirstOrder/FirstOrder-d939b76899649909/walk.json), stop 5
- **Could be shown with:** StiffDecay; BenchActuator; TankLevel
- **Checked against:** Rumoca's source, in this repository: rumoca-solver-diffsol: me_integrator.rs; VanderZee and Heath, Interactive Educational Modules in Scientific Computing: BDF Methods, and Stiff ODEs

**Co-simulation** (`rumoca.cosimulation`). Rumoca runs the plant and another program runs the controller. They exchange values only at the boundaries between passes; a command is held until the next pass.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 2
- **Could be shown with:** TankLevel; TankLevel2
- **Checked against:** Rumoca's source, in this repository: rumoca-sim: scheduled_sim/executor.rs, run_one_frame

**Pacing** (`rumoca.pacing`). What makes the plant take its next pass. In lockstep it waits for a command. In realtime it follows the clock, and uses the newest command that has arrived when the pass starts.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 2; [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-7db7470acb1eeb39/walk.json), stop 6
- **Could be shown with:** TankLevel in each pacing
- **Checked against:** Rumoca's source, in this repository: rumoca-sim: scheduled_sim/executor.rs, run_one_frame and drain_udp

## Controller software

How a controller is built in C++ so that it can be trusted, tested and changed.

| Idea | See it in a run | HRW explains it | Change it, see the result | Agreed |
|---|---|---|---|---|
| Ownership | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Interfaces | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Classes and invariants | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Error handling | **partly**: the controller's messages when Rumoca stops | no | **yes**: stop Rumoca during a run | 2026-12-30 |
| Logic apart from input and output | no | **partly**: tank walk, stop 1 | **yes**: with the unit tests | 2026-12-30 |
| Testing | **yes**: by running the tests outside HRW | no | **yes**: break the law and a test fails | 2026-12-30 |
| Buffers and bounds | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Message formats | no: a wrong-size packet is ignored silently | **partly**: tank walk, stop 6 | **yes**: remove `ForceDefaults` | 2026-12-30 |

**Ownership** (`software.ownership`). Every resource has one clear owner, and is released when that owner is destroyed. C++ calls the technique RAII; Rust's Drop does the same.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** udp_socket.hpp; operator_console.hpp
- **Checked against:** C++ Core Guidelines: R.1, C.31, P.8

**Interfaces** (`software.interfaces`). A function's signature should say what it needs and what it gives, in types that make wrong calls hard to write.

- **HRW today:** none; the closest is [pi_controller.hpp](../examples/cosim/tank-level/controller/pi_controller.hpp)
- **Could be shown with:** PiController::update; PeriodicTimer's std::chrono period
- **Checked against:** C++ Core Guidelines: I.1, I.4, I.5

**Classes and invariants** (`software.invariants`). A class protects a fact about its data that must always hold. The constructor establishes it, and nothing outside can break it.

- **HRW today:** none; the closest is [pi_controller.hpp](../examples/cosim/tank-level/controller/pi_controller.hpp)
- **Could be shown with:** PiController: its integral is private
- **Checked against:** C++ Core Guidelines: C.2, C.40, C.9

**Error handling** (`software.errors`). Decide early how failure is reported, and keep an expected outcome, such as a timeout, apart from a real failure.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** UdpSocket::receive returns nothing on a timeout and throws on an error
- **Checked against:** C++ Core Guidelines: E.1, E.2, E.3

**Logic apart from input and output** (`software.pure-logic`). Keep the control law free of sockets and clocks. It can then be tested alone, and moved to another machine unchanged.

- **HRW today:** none; the closest is [pi_controller.hpp](../examples/cosim/tank-level/controller/pi_controller.hpp)
- **Could be shown with:** pi_controller.hpp
- **Checked against:** C++ Core Guidelines: F.8, Prefer pure functions, which is the nearest rule; HRW's examples and test models, in this repository: pi_controller.hpp

**Testing** (`software.testing`). State a property the code must have and check it automatically, so that a change that breaks it is caught at once.

- **HRW today:** none; the closest is [test_pi_controller.cpp](../examples/cosim/tank-level/controller/test_pi_controller.cpp)
- **Could be shown with:** test_pi_controller.cpp
- **Unchecked:** The Core Guidelines have no rule on how to test. A source has to be chosen.

**Buffers and bounds** (`software.bounds`). Pass a block of memory together with its length, so that code cannot run past its end.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** std::span in udp_socket.hpp
- **Checked against:** C++ Core Guidelines: I.13, R.14, F.24

**Message formats** (`software.messages`). Two programs agree on the exact bytes they exchange. A schema that generates both sides keeps them in agreement.

- **HRW today:** none; the closest is [tank.fbs](../examples/cosim/tank-level/tank.fbs)
- **Could be shown with:** tank.fbs
- **Checked against:** FlatBuffers documentation: Internals; HRW's examples and test models, in this repository: tank.fbs

## Linux

What the operating system gives a controller, and when.

| Idea | See it in a run | HRW explains it | Change it, see the result | Agreed |
|---|---|---|---|---|
| File descriptors | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Sockets and UDP | **partly**: "Waiting for Rumoca…" when the controller starts first | **partly**: one sentence, tank walk, stop 6 | **yes**: change which program starts first | 2026-12-30 |
| Waiting for input | **partly**: "Waiting for Rumoca…" when the controller starts first | no | **yes**: with `TANK_TIMEOUT_MS` | 2026-12-30 |
| Clocks | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Timers | **partly**: `late_us` in `controller.csv`, not in HRW | no | **yes**: with `TANK_PERIOD_MS` | 2026-12-30 |
| Scheduling | **partly**: `late_us` in `controller.csv`, not in HRW | no | **partly**: load the machine; not tried yet | 2026-12-30 |
| Signals | **partly**: only by pausing in a debugger | no | no: only by editing the code | 2026-12-30 |
| System call errors | no | no: only code comments | no: only by editing the code | 2026-12-30 |
| Locking memory | no | no | no | 2026-12-30 |

**File descriptors** (`linux.descriptors`). A small number that stands for something the process has open: a file, a socket, a terminal, a timer.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** udp_socket.hpp: fd_
- **Checked against:** Linux manual pages: open(2), timerfd_create(2)

**Sockets and UDP** (`linux.sockets`). How two processes exchange messages. UDP keeps each message whole, but does not promise that it arrives, or in what order.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** udp_socket.hpp
- **Checked against:** Linux manual pages: udp(7), socket(7)

**Waiting for input** (`linux.waiting`). A read may block until data arrives, give up after a time, or be asked first whether anything is ready.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** UdpSocket::receive; OperatorConsole::key
- **Checked against:** Linux manual pages: poll(2), socket(7) on SO_RCVTIMEO

**Clocks** (`linux.clocks`). The time of day can be set and can jump. The monotonic clock only goes forward, so intervals are measured with it.

- **HRW today:** none; the closest is [periodic_timer.hpp](../examples/cosim/tank-level/controller/periodic_timer.hpp)
- **Could be shown with:** periodic_timer.hpp
- **Checked against:** Linux manual pages: clock_gettime(2)

**Timers** (`linux.timers`). Ask the kernel to wake a thread at a time. Sleeping until an absolute deadline keeps a period from drifting, as repeated relative sleeps do.

- **HRW today:** none; the closest is [periodic_timer.hpp](../examples/cosim/tank-level/controller/periodic_timer.hpp)
- **Could be shown with:** PeriodicTimer::wait
- **Checked against:** Linux manual pages: clock_nanosleep(2), nanosleep(2)

**Scheduling** (`linux.scheduling`). The kernel decides which ready thread runs next. A thread whose timer has expired may still wait for a processor; a real-time priority lets it go ahead of ordinary threads.

- **HRW today:** none; the closest is [periodic_timer.hpp](../examples/cosim/tank-level/controller/periodic_timer.hpp)
- **Could be shown with:** the late_us column of controller.csv
- **Checked against:** Linux manual pages: sched(7), clock_nanosleep(2)

**Signals** (`linux.signals`). A message from the kernel or another process that can interrupt a program almost anywhere. A waiting call may return early because of one.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** EINTR in udp_socket.hpp and periodic_timer.hpp
- **Checked against:** Linux manual pages: signal(7), signal-safety(7)

**System call errors** (`linux.errno`). A failing call returns a special value and leaves the reason in errno, which the next call may overwrite. So it is read at once.

- **HRW today:** none; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** udp_socket.hpp: bind_errno
- **Checked against:** Linux manual pages: errno(3)

**Locking memory** (`linux.memory-locking`). Keep a program's pages in memory, so that it never has to wait for one while meeting a deadline.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Linux manual pages: mlock(2)

## Hardware

What the machine underneath does, and what it costs in time.

**The processor's clock** (`hardware.clock`). A steady signal that starts each stage of executing instructions. It sets the grain of everything the machine does.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 5.6, The Processor's Execution of Program Instructions

**Interrupts** (`hardware.interrupts`). A device signals the processor, which leaves what it is doing and runs the operating system. A timer and a network card both get attention this way.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 13.1.2, Interrupts and Traps (for the network card)
- **Unchecked:** The timer as a source of interrupts is not in the section read.

**Context switches** (`hardware.context-switch`). The processor stops running one process and starts another, saving the first one's place. Each switch takes time.

- **HRW today:** none
- **Could be shown with:** the tank's two programs taking turns on one machine
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 13.2.1, Multiprogramming and Context Switching

**Caches** (`hardware.caches`). Small fast memory that keeps what was used recently. The same code can take very different times, depending on whether its data is there.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 11.3, Locality, and 11.4, Caching

**Virtual memory** (`hardware.virtual-memory`). Each process sees its own addresses, translated to real ones as it runs. A page that is not in memory causes a fault, and the operating system must act before the program goes on.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 13.3, Virtual Memory

**Buses** (`hardware.buses`). The channels that carry data between processor, memory and devices. Reading memory means putting an address on one and waiting for the value.

- **HRW today:** none
- **Could be shown with:** none yet
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 5.2, The von Neumann Architecture, and 11.2, Storage Devices
- **Unchecked:** The buses that carry sensor and actuator signals (such as CAN, SPI and I2C) need another source.

**Floating point** (`hardware.floating-point`). Real numbers stored in a fixed number of bits, so most are rounded. Fewer bits mean coarser rounding.

- **HRW today:** not reviewed; the closest is [walk TankLevel-cosim](../walks/plain/TankLevel/TankLevel-cosim-648209e301eb88b4/walk.json), stop 3; [main.cpp](../examples/cosim/tank-level/controller/main.cpp)
- **Could be shown with:** TankLevel: double in the controller, float in the message
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 4.8, Real Numbers in Binary

**Byte order** (`hardware.byte-order`). Which end of a multi-byte number is stored first. Two machines must agree on it before they exchange numbers.

- **HRW today:** not reviewed; the closest is [udp_socket.hpp](../examples/cosim/tank-level/controller/udp_socket.hpp)
- **Could be shown with:** htons in udp_socket.hpp
- **Checked against:** Matthews, Newhall and Webb, Dive into Systems: 4.7, Integer Byte Order

**Converters** (`hardware.converters`). Between a physical signal and a program sits a converter: analog to digital for a sensor, digital to analog for an actuator.

- **HRW today:** none
- **Could be shown with:** none yet: the tank's sensor and pump are only messages
- **Checked against:** Åström and Murray, Feedback Systems, second edition: 11.5, Implementation

## Sources

- [NASA-STD-7009B, Standard for Models and Simulations (2024)](https://standards.nasa.gov/standard/NASA/NASA-STD-7009)
- [Åström and Murray, Feedback Systems, second edition](https://fbswiki.org/wiki/index.php/Feedback_Systems:_An_Introduction_for_Scientists_and_Engineers)
- [Tiller, Modelica by Example](https://mbe.modelica.university/)
- [Callahan and others, Calculus in Context (2008 edition)](https://www.science.smith.edu/~callahan/intromine.html)
- [Margalit and Rabinoff, Interactive Linear Algebra](https://textbooks.math.gatech.edu/ila/)
- [VanderZee and Heath, Interactive Educational Modules in Scientific Computing](https://heath.cs.illinois.edu/iem/ode/)
- [Rumoca's source, in this repository](../../crates)
- [HRW's examples and test models, in this repository](../)
- [C++ Core Guidelines](https://isocpp.github.io/CppCoreGuidelines/CppCoreGuidelines)
- [FlatBuffers documentation](https://flatbuffers.dev/internals/)
- [Linux manual pages](https://man7.org/linux/man-pages/)
- [Matthews, Newhall and Webb, Dive into Systems](https://diveintosystems.org/book/)
