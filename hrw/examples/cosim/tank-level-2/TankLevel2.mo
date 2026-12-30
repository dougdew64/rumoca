// The plant: a tank whose level a C++ controller holds at a setpoint.

// The water flows in through a pump the controller commands (q_in) and drains out
// through a hole in the bottom. Torricelli's law says the outflow grows with
// the square root of the level, so a fuller tank drains faster.

// The plant knows nothing about the controller. Its one input, q_in, is set by
// Rumoca from each command packet the controller sends; its level h goes back
// to the controller in each sensor packet. See rumoca-scenario.toml.

model TankLevel2

    parameter Real A = 2.0 "Tank cross-section area (m2)";
    parameter Real k = 0.4 "Outflow coefficient (m2.5/s): q_out = k * sqrt(h)";

    input Real q_in "Inflow the pump delivers (m3/s); commanded by the controller";

    Real h(start = 0.5, fixed = true) "Water level (m)";
    Real q_out "Outflow through the drain (m3/s)";

equation

    q_out = k * sqrt(max(h, 0));
    A * der(h) = q_in - q_out;

end TankLevel2;