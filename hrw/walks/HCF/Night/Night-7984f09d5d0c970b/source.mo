// How Chernobyl Failed: Chernobyl Unit 4, 26 April 1986, from 01:23:00 to 01:23:50.
//
// Time zero is 01:23:00, so the clock's seconds read directly: t = 4 is 01:23:04, t = 40 is
// 01:23:40. The run is an account of the last fifty seconds, driven only by recorded or
// published inputs. Two things are disputed in the sources. How much reactivity the emergency
// rods added in their first seconds, the "positive scram". And whether the power rose before the
// button. So the run carries six copies of the same core: one per published scram value, each
// once with the power flat until the button and once with it rising (the _rise copies), and each
// can be checked against the record.
//
//   soviet  The Soviet curve as the US Department of Energy team read it: a ramp of 1.5
//           thousandths of reactivity per second for 3 s, from t = 40.25 (DOE/NE-0076, 1986,
//           PDF page 40). A Pacific Northwest Laboratory hypothesis used about the same, 0.0045
//           in 3 s (PDF page 37).
//   doe     The DOE team's own calculation: "may have totaled only about 0.5 millik" (PDF page
//           40); its RAMONA runs found under 10 cents (Appendix H, PDF page 183).
//   grs     The curve GRS published in 1996 for the night (GRS-121, Fig. 7-4, "26.4.1986 (ORM
//           = 7)"), read by eye from the figure, to about 0.2 s and 0.05 beta.
//
// The soviet and doe inputs are published only for their first 3 s; after that each is held at
// its final value, ignoring the rods' later negative effect. That is an assumption, and it
// favors a runaway: the doe_rise copy's late excursion depends on it.
//
// Whether the power rose before the button. INSAG-7's Soviet commission says the recordings show
// no rise during the coastdown (Annex I, section I-4.6.2). INSAG-1 (1986) had the power rising
// slowly from 01:23:31, and GRS-S-40 (1987, p. 27) agrees: a slow rise from 01:23:31, which the
// automatic regulation "was no longer able to compensate" (translated from the German), to
// "Ca. 10 % - 11 %" of rated at 01:23:40.
// NUREG-1250 Table 4.1 (p. 4-18) lists 200 MW at 01:23:21 and "Increasing" from 01:23:31,
// "Control rods were unable to balance reactivity additions". The plain copies
// stay at 200 MW; the _rise copies rise steadily from 200 MW at 01:23:31 to 336 MW (10.5%) at
// 01:23:40.
//
// Until the button the power follows that recorded or published course, held there by a
// stand-in (rho_hold), because the model lacks what held it: the drum pressure rose from about
// 01:23:10 and collapsed steam (NUREG-1250 Table 4.1), and the automatic regulator's rods moved
// (same table). Neither has a published curve. Left out, the falling flow alone raises the power all through the rundown, and
// past 530 MW at about 01:23:41 with no rods moving; INSAG-7's recordings show no such rise. rho_hold_dollars shows how much the stand-in absorbed; at the button its
// rods stop, as the emergency rods take over.
//
// What the record says, to check each copy against (INSAG-7 Annex I, Table I-I; GRS-121 App.):
//   01:23:04  t = 4   turbine stop valves closed; four of the eight pumps begin to coast down
//   01:23:04 to 01:23:40   no rise in reactor power (INSAG-7 Annex I, section I-4.6.2)
//   01:23:43  (NUREG-1250 Table 4.1 marks it estimated) power above 530 MW
//   01:23:40  t = 40  EPS-5 button pressed; rods begin to move in
//   01:23:43  t = 43  power excursion rate and power protection signals; power above 530 MW
//   01:23:46  t = 46  the coasting pumps disconnected
//   01:23:47  t = 47  sharp fall in the other pumps' flow; sharp rise in drum pressure
//   01:23:49  t = 49  "pressure increase in reactor space (rupture of a fuel channel)"
//
// Each copy marks when its average fuel reaches the energy at which the DOE estimated the fuel
// failed, 1242 J/g (DOE/NE-0076 Table 3, PDF page 46): fuel_failed turns true. After that, that copy's numbers
// are not an account of anything: the fuel broke and the model goes on as if it had not.
// fuel_breaking marks 920 J/g (220 cal/g), where INSAG-7 (Annex I, 1-4.6.3, p. 67) says fuel begins to
// disintegrate; that threshold applies to the hottest fuel, which this model cannot show.
//
// The model's limits. The whole core is one point. The real power moved to the bottom of the core
// as the rods went in (INSAG-7 Annex II), and a DOE calculation found the hottest channels' fuel
// about 2000 degrees hotter than the core's centre (DOE/NE-0076, PDF page 184); one point shows
// neither. Drum pressure is held constant,
// though it rose from 01:23:10 and partly offset the steam (INSAG-7). The automatic regulator's
// rods are left out. The void coefficient below 50% power was never measured (INSAG-7, p. 36).
//
// Where the numbers come from:
//   P_nom    3200 MW thermal: INSAG-7 Annex II, Table II-I.
//   P0       200 MW thermal at 01:23: INSAG-7 Annex I, p. 64; DOE/NE-0076 Table 2 (PDF page 32).
//   beta     0.0048, Lambda 0.77 ms: DOE/NE-0076 Appendix F (PDF page 165), from a WIMS
//            calculation; NUREG-1250 (1987) gives the same.
//   share, lam  Six groups of delayed neutrons: DOE/NE-0076 Table 8, p. 6-39 (PDF page 82).
//   c_void   0.03 per unit void fraction "at the start of the Chernobyl-4 accident sequence":
//            DOE/NE-0076, PDF page 23. (NUREG-1250: 2 to 3 x 10^-4 per percent at test conditions.)
//   alpha_D  -1.2 x 10^-5 per degree: INSAG-7 Annex II Table II-I; NUREG-1250 Table 2.4.
//   m_fuel   215 000 kg of uranium dioxide: DOE/NE-0076 Table 3 (PDF page 46).
//   cp, H    Heat capacity and enthalpy of uranium dioxide: IAEA-TECDOC-1496 (2006), p. 25,
//            equations 1 and 2.
//   mdot0    12 000 kg/s: DOE/NE-0076, PDF page 97 (BNL's MINET input); INSAG-7 gives 56 000 m3/h.
//   flow     Measured at 01:23:22: 27 900 and 27 000 m3/h on the two sides (GRS-121 App.), 2%
//            below the start; 10 to 15% below the start 35 s after 01:23:04 (INSAG-7, p. 65),
//            taken as 12.5%. Straight lines between those points, continued after t = 39.
//   dT_sub   3 K of inlet subcooling: INSAG-7 Annex I, p. 64.
//   rho_l, rho_g, h_fg, cp_l: saturated water and steam at 7 MPa, from the steam tables. The
//            drums were at 6.3 MPa (DOE/NE-0076 Table 2); the difference is small beside the
//            uncertainty in everything else.
//   T_c      Coolant at saturation, 558 K (7 MPa).
//   dT_nom   Average fuel above coolant at full power, 600 K: assumed. It sets how fast heat
//            leaves the fuel: with it, steam follows the power about 12 s late.
//   direct   Share of the heat made in the water itself, which makes steam at once: 5%, assumed. The rest is
//            made in the fuel and "must be conducted to the coolant from the fuel" (DOE/NE-0076, p. C-9).
//   tau_v    How fast the steam fraction follows the heat reaching the water, 1 s: assumed.
//
// Corrected 2026-12-20. Until then all the heat reached the water at once, so steam came too soon, and the
// delayed neutrons were one group (0.08 per second). tools/night.py runs and checks this file.
//
// Split into components on 2026-12-20: the chain reaction, the fuel and the steam are models/Rbmk.mo's Neutrons, Fuel and
// Boiling, and the constants above are passed to them by the core below. The results are the same to the last digit.
// Run with: rumoca sim models/Night.mo -m Night --source-root models/Rbmk.mo
//
//   kp, ki   The stand-in's gains: assumed. Halving them changes the 530 MW times by at most 0.02 s.

model Night "Chernobyl Unit 4, 01:23:00 to 01:23:50, one copy per published scram reactivity"
  RbmkNightCore soviet(scram = 1);
  RbmkNightCore doe(scram = 2);
  RbmkNightCore grs(scram = 3);
  RbmkNightCore soviet_rise(scram = 1, rising = true);
  RbmkNightCore doe_rise(scram = 2, rising = true);
  RbmkNightCore grs_rise(scram = 3, rising = true);
  annotation(experiment(StartTime = 0, StopTime = 50));
end Night;

function grsScram "GRS-121 Fig. 7-4, 26.4.1986 (ORM = 7): rods' reactivity in beta, s after the button"
  input Real s;
  output Real r;
algorithm
  if s < 0 then
    r := 0;
  elseif s < 0.55 then
    r := -0.15 * s / 0.55;
  elseif s < 1.0 then
    r := -0.15;
  elseif s < 1.5 then
    r := -0.15 + 0.05 * (s - 1.0) / 0.5;
  elseif s < 2.8 then
    r := -0.10 + 0.37 * (s - 1.5) / 1.3;
  elseif s < 3.8 then
    r := 0.27 + 0.26 * (s - 2.8) / 1.0;
  elseif s < 5.2 then
    r := 0.53 + 0.10 * (s - 3.8) / 1.4;
  elseif s < 6.5 then
    r := 0.63 - 0.055 * (s - 5.2) / 1.3;
  elseif s < 7.8 then
    r := 0.575 - 0.245 * (s - 6.5) / 1.3;
  elseif s < 9.0 then
    r := 0.33 - 0.33 * (s - 7.8) / 1.2;
  elseif s < 9.7 then
    r := -0.5 * (s - 9.0) / 0.7;
  elseif s < 10.2 then
    r := -0.5 - 0.5 * (s - 9.7) / 0.5;
  else
    r := -1.0;
  end if;
end grsScram;

// The night's core is built from Rbmk.mo's components for the seconds: Rbmk.Neutrons, the chain reaction; Rbmk.Fuel, which
// stores heat and passes it to the water; and Rbmk.Boiling, the steam that heat makes. Two more are the night's own, below:
// the emergency rods, whose reactivity is the disputed input, and the stand-in that holds the power on its course until the
// button. Each puts a reactivity into the core; the core adds them up and gives the sum to Neutrons.

model EmergencyRods "The emergency rods' reactivity after the button: the disputed input"
  // scram = 1: the Soviet curve as the DOE team read it; 2: the DOE team's own; 3: GRS-121 Fig. 7-4. The sources of each are
  // at the top of this file. 4: rods with no water below their displacers, not that night: see NightPowers.mo's OneLess.
  parameter Integer scram = 1 "which published curve";
  parameter Real t_button(unit = "s") = 40 "EPS-5 pressed, 01:23:40";
  parameter Real beta = 0.0048 "delayed neutron fraction";
  Rbmk.ReactivityPort reactivity;
equation
  reactivity.rho = if scram == 1 then (if time < t_button + 0.25 then 0 else if time < t_button + 3.25 then 1.5e-3 * (time - t_button - 0.25) else 4.5e-3)
    else if scram == 2 then (if time < t_button + 0.25 then 0 else if time < t_button + 3.25 then 0.5e-3 * (time - t_button - 0.25) / 3 else 0.5e-3)
    else if scram == 4 then (if time < t_button then 0 else if time < t_button + 6 then -0.5 * beta * (time - t_button) / 6 else -0.5 * beta - beta * (time - t_button - 6) / 6)
    else beta * grsScram(time - t_button);
end EmergencyRods;

model Hold "Stand-in for what held the power on its recorded course until the button"
  // The model lacks what held the power: the drum pressure, which rose from about 01:23:10 and collapsed steam, and the
  // automatic regulator's rods (NUREG-1250 Table 4.1). Neither has a published curve. So this component puts in whatever
  // reactivity keeps the power on its course, flat at 200 MW, or rising steadily from 01:23:31 to 336 MW at the button.
  // It acts on how far the power is from that course and how fast the power is leaving it; its gains kp and ki are
  // ASSUMED, and halving them changes the 530 MW times by at most 0.02 s. At the button it stops, as the emergency rods take
  // over, and its reactivity stays where it was.
  parameter Real n0 = 1 / 16 "power at the start, fraction of rated";
  parameter Real kp = 0.02 "reactivity per unit relative power error";
  parameter Real ki(unit = "1/s") = 0.05 "reactivity per second per unit relative power error";
  parameter Real t_button(unit = "s") = 40 "EPS-5 pressed, 01:23:40";
  parameter Boolean rising = false "the power rose before the button";
  parameter Real t_rise(unit = "s") = 31 "start of the rise";
  parameter Real k_rise(unit = "1/s") = 0 "the rise's rate";
  Rbmk.PowerPort power;
  Rbmk.ReactivityPort reactivity;
  Real n_held "the power held to, fraction of rated";
  Real rho(start = 0, fixed = true) "the stand-in's reactivity";
equation
  n_held = if rising and time > t_rise then n0 * exp(k_rise * (min(time, t_button) - t_rise)) else n0;
  der(rho) = if time < t_button then kp * ((if rising and time > t_rise then k_rise * n_held else 0) - der(power.n)) / n0 + ki * (n_held - power.n) / n0 else 0;
  reactivity.rho = rho;
end Hold;

model RbmkNightCore "One-point RBMK core for the night: the chain reaction, the fuel, the steam, the rods and the stand-in"
  parameter Integer scram = 1 "1: Soviet curve as the DOE read it; 2: DOE team; 3: GRS; 4: not that night, see NightPowers.mo";
  parameter Real P_nom(unit = "W") = 3200e6 "rated thermal power";
  parameter Real P0(unit = "W") = 200e6 "power at 01:23";
  parameter Real beta = 0.0048 "delayed neutron fraction";
  parameter Real Lambda(unit = "s") = 0.77e-3 "prompt neutron generation time";
  parameter Real direct = 0.05 "share of the heat made in the water (assumed)";
  parameter Real c_void = 0.03 "reactivity per unit core-average void fraction";
  parameter Real alpha_D(unit = "1/K") = -1.2e-5 "fuel temperature coefficient";
  parameter Real dT_nom(unit = "K") = 600 "average fuel above coolant at full power (assumed)";
  parameter Real tau_v(unit = "s") = 1 "steam fraction response time (assumed)";
  parameter Real dT_sub(unit = "K") = 3 "inlet subcooling";
  parameter Real mdot0(unit = "kg/s") = 12000 "core flow at 01:23";
  parameter Real t_button(unit = "s") = 40 "EPS-5 pressed, 01:23:40";
  parameter Real kp = 0.02 "stand-in's reactivity per unit relative power error (assumed)";
  parameter Real ki(unit = "1/s") = 0.05 "stand-in's reactivity per second per unit relative power error (assumed)";
  parameter Boolean rising = false "the power rose before the button (GRS-S-40, INSAG-1)";
  parameter Real t_rise(unit = "s") = 31 "start of the rise, 01:23:31";
  parameter Real P_button(unit = "W") = 336e6 "power at the button if it rose: 10.5% of rated";
  parameter Real k_rise(unit = "1/s") = log(P_button / P0) / (t_button - t_rise) "steady exponential rise";
  parameter Real n0 = P0 / P_nom;

  Rbmk.Neutrons kin(n0 = n0, beta = beta, Lambda = Lambda) "the chain reaction";
  Rbmk.Fuel fuel(P_nom = P_nom, n0 = n0, alpha_f = alpha_D, dT_nom = dT_nom, direct = direct) "the fuel";
  Rbmk.Boiling steam(Q0 = P0, mdot0 = mdot0, dT_sub = dT_sub, tau_v = tau_v, c_void = c_void) "the steam";
  EmergencyRods rods(scram = scram, t_button = t_button, beta = beta) "the emergency rods";
  Hold hold(n0 = n0, kp = kp, ki = ki, t_button = t_button, rising = rising, t_rise = t_rise, k_rise = k_rise) "the stand-in";

  // The names the tools and pages read.
  Real n "power, fraction of rated";
  Real P_MW "power, MW thermal";
  Real flow_frac "core flow, fraction of the flow at 01:23";
  Real Q(unit = "W") "heat reaching the water";
  Real T_f(unit = "K") "average fuel temperature";
  Real a "core-average void fraction";
  Real rho_rods "reactivity from the emergency rods (the disputed input)";
  Real rho_rods_dollars "the same, in units of beta";
  Real rho_hold "the stand-in's reactivity";
  Real rho_hold_dollars "the same, in units of beta";
  Real rho_void "reactivity from steam";
  Real rho_fuel "reactivity from fuel temperature";
  Real rho "total reactivity";
  Real rho_dollars "total reactivity in units of beta";
  Real h_fuel "average fuel energy above 298 K, J/g";
  Boolean prompt_critical = rho >= beta "critical on prompt neutrons alone";
  Boolean above_530MW = P_MW > 530 "the record: above 530 MW by 01:23:43";
  Boolean fuel_breaking = fuel.breaking "average fuel at INSAG-7's onset of disintegration";
  Boolean fuel_failed = fuel.failed "average fuel at the DOE's failure estimate: after this, not an account";
equation
  // The recorded flow: 2% down at 01:23:22, 12.5% down 35 s after 01:23:04 (see the top of the file).
  flow_frac = if time < 4 then 1.0 else if time < 22 then 1.0 - 0.020 * (time - 4) / 18 else 0.980 - 0.105 * (time - 22) / 17;
  steam.flow_frac = flow_frac;
  connect(kin.power, fuel.power);
  connect(kin.power, hold.power);
  connect(fuel.heat, steam.heat);
  kin.reactivity.rho = rods.reactivity.rho + hold.reactivity.rho + steam.reactivity.rho + fuel.reactivity.rho;
  n = kin.n;
  P_MW = n * P_nom / 1e6;
  Q = fuel.heat.Q;
  T_f = fuel.T_f;
  a = steam.a;
  rho_rods = rods.reactivity.rho;
  rho_rods_dollars = rho_rods / beta;
  rho_hold = hold.rho;
  rho_hold_dollars = rho_hold / beta;
  rho_void = steam.reactivity.rho;
  rho_fuel = fuel.reactivity.rho;
  rho = kin.reactivity.rho;
  rho_dollars = rho / beta;
  h_fuel = fuel.h;
end RbmkNightCore;
