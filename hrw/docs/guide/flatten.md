# Flatten

## The problem Flatten solves

A Modelica model is a tree. Drivetrain is a voltage source, a resistor, an inductor, a motor
(`emf`), a gear and a few mechanical parts, each an instance of a class from the Modelica
Standard Library (MSL), and each class has members and equations of its own. Instantiate has
already worked out every instance and every modification, so by now the tree is complete. But it
is still a tree.

```example
drivetrain-instance-tree
```

<details><summary>Question: why is a class instance "owned" by a component? That is not how Java works.</summary>

**Two kinds of instance.** Instantiate makes two kinds of thing, and both draw their ids
([`InstanceId`](<code:crates/rumoca-core/src/ir_primitives.rs#pub struct InstanceId>)) from one
counter:

- A **component instance**
  ([`InstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct InstanceData>)) is one
  occurrence of a declaration, such as `R` or `R.v`. Its link up the tree is `owner_class_id`:
  the class body that declares it.
- A **class instance**
  ([`ClassInstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct ClassInstanceData>))
  is one copy of a class body (its equations, connects and inner declarations), made because one
  component has that type. Its link is `owner_component_id`: the component whose type it is.
  The root model has none, since no declaration made it.

In Drivetrain: class 1 (the model's body) declares component 15 (`R`). Component 15 has class
16, its own copy of the Resistor body, which declares component 18 (`R.v`).

**Why "owned" fits.** Java objects are made with `new` and only referred to by fields, so they
can be shared, reassigned and outlive the field. Modelica has none of that: a declaration *is*
its part. So a class instance is the body that one declaration expands into; it is never shared
and means nothing without that declaration. "Owner" here means parent in a tree, not lifetime.
*(An analogy, not Rumoca's wording: a C++ member held by value, or a template stamped out once
per use.)*

**Types are shared; class instances are not.** Each class instance names the definition it
copies (`class_def_id`). In Drivetrain four components (`src.p`, `R.p`, `L.p`, `emf.p`) share one
pin definition and still get four class instances, each with its own `v` and `i`.

**A modification is stored on the component it sets, not on the class instance.** Drivetrain
writes `Resistor R(R = 0.5)`. Class 16 has no field for modifiers. The `0.5` becomes the
`binding` of the component `R.R`, marked
[`binding_from_modification`](<code:crates/rumoca-ir-ast/src/instance.rs#pub binding_from_modification>).
*(Seen for this simple case; nested and `redeclare` modifiers have not been checked.)*

**Instantiate does not rename; Flatten does.** Class 16 still holds the Resistor's equations as
the library writes them (`R_actual`, `T_heatPort`, `i`, unprefixed). What the class instance
supplies is the context: its place in the tree, which becomes the prefix `R.`, and the scope
its names are looked up in. Flatten applies it in
[`qualify_cr_inner`](<code:crates/rumoca-phase-flatten/src/qualify.rs#fn qualify_cr_inner(>).
The model ends up in one namespace because it is one system of equations, and every unknown
needs a unique name.

**But copies exist for more than names.** Renaming alone would need no stored copies, only a
walk that adds prefixes. Copies are needed because two uses of one class can have different
*structure*. Class 16 records a
[branch selection](<code:crates/rumoca-ir-ast/src/instance.rs#pub parameter_branch_selections>)
on `not useHeatPort`: with `useHeatPort = false`, `R` has no heat port and supplies
`T_heatPort = T` itself. A resistor with `useHeatPort = true` would get different equations.
Parameters that size arrays or bound `for` loops, and `redeclare`, change structure the same
way.

**A dotted name is spelling, not identity.** Rumoca does not use names like `R.v` to decide
what is the same variable. The `InstanceId` comment says ids are carried through Flat "so phase
boundaries never reconstruct occurrence identity from rendered names." `R.v` is how the variable
is written; instance 18 is what it is.

</details>

A simulator cannot work with a tree. It needs **one flat list of unknowns and one flat list of
equations**, and nothing else. Flatten makes those two lists. Everything that follows (the DAE,
structural analysis, the solver) starts from what it produces.

Three things have to happen:

1. **Every variable gets one name** that says where it lives in the tree.
2. **Every instance contributes its class's equations**, rewritten with those names.
3. **Every `connect` becomes ordinary equations**, because a simulator has no idea what a
   connection is.

Here is all of it at once, for Drivetrain: the Flatten stage of its compilation report shows
the model as written beside the 94 equations Flatten makes of it.

```example
drivetrain-flatten
```

The compile calls Flatten through
[`flatten_ref_in_closure_with_connector_quantity_policy`](<code:crates/rumoca-phase-flatten/src/lib.rs#pub fn flatten_ref_in_closure_with_connector_quantity_policy>)
([called here](<code:crates/rumoca-compile/src/session/compile_support.rs#flatten_ref_in_closure_with_connector_quantity_policy(>)),
and its output type is [`Model`](<code:crates/rumoca-ir-flat/src/lib.rs#pub struct Model>) in
`rumoca-ir-flat`.

## Names

Flatten names each variable by its **path**: the component names from the model down to the
variable, joined with dots. The resistor `R`'s voltage is `R.v`; the voltage at its positive pin
is `R.p.v`.

**A path can name something the model's source never writes.** Drivetrain.mo declares `R` but
never writes `R.v`. The member `v` is declared in the MSL resistor's base class, and Flatten
gives each instance its own copy. If Drivetrain had two resistors, there would be two
variables, `R1.v` and `R2.v`.

```example
drivetrain-r-v
```

## Equations that components bring

Each instance brings its class's equations, with the class's local names replaced by paths. The
resistor class says `v = p.v - n.v` and `v = R_actual*i`; the instance `R` contributes
`R.v = R.p.v - R.n.v` and `R.v = R.R_actual*R.i`.

Flatten writes every equation in **residual form**: instead of `a = b` it stores the expression
`a - b`, which must be zero. So Ohm's law appears as `R.v - R.R_actual*R.i`. One form for every
equation is simpler for every later phase, which can treat "equation" and "expression that must
be zero" as the same thing.

Each equation also records **why it exists**, its
[`EquationOrigin`](<code:crates/rumoca-ir-flat/src/lib.rs#pub enum EquationOrigin>). Ohm's law
says `ComponentEquation { component: "R" }`. The other origins you will meet in this chapter are
`Connection`, `FlowSum` and `UnconnectedFlow`.

## `connect` becomes equations

Drivetrain's equation section is twelve `connect` statements and nothing else. A connector, such
as an electrical pin, has two kinds of member:

- a **potential**, like voltage `v`: connected pins share one value;
- a **flow**, like current `i`: what flows into a connection point sums to zero.

Flatten first pairs the members of the two connectors **by name**
([`expand_connector_connection`](<code:crates/rumoca-phase-flatten/src/connections/mod.rs#fn expand_connector_connection>)),
then groups everything connected together into **connection sets**, one per node. For a set of
$n$ members:

- the potentials get $n - 1$ equalities, enough to make them all equal;
- the flows get **one** sum, naming every member.

These are Kirchhoff's two laws, produced by the language rather than written by the modeller:
equal voltage at a node, and currents into a node summing to zero. The same rule gives equal
angles and balanced torques at a mechanical flange.

Try it in the report's Flatten stage (the first example above). **Click line 30**, `connect(src.p, R.p)`: two equations light up,
one equality for the voltages and one sum for the currents. Then **click line 33** or **34**:
those two `connect`s share the pin `src.n`, so they form one connection set of three pins, and
both lines light the same three equations, two equalities and one sum. Flatten makes equations
per connection set, not per `connect` statement.

```example
drivetrain-connect
```

## Connections you did not write

The walk above ends at a connection inside the MSL's EMF component:
`emf.internalSupport.flange` to `emf.fixed.flange`. Drivetrain.mo does not contain it. Library
classes contain `connect` statements of their own, and Flatten expands them exactly as it expands
the model's. When you count a model's equations, count the library's connections too:
Drivetrain's 12 `connect`s give 11 connection sets, and the library adds 3.

## What Flatten checks, and what it does not

Before writing a connection's equations, Flatten checks each pair of members it made
([`validate_connections`](<code:crates/rumoca-phase-flatten/src/connections/mod.rs#fn validate_connections>)):
a flow is joined only to a flow, two declared physical quantities must agree, the types and the
array dimensions must be compatible.

**Every check looks at a pair it made. None asks whether every member found a partner.** Join a
connector with members `v` and `i` to one with only `v`, and `v` pairs, passes, and `i` is
silently left out. The Modelica specification makes that connection a type error; Rumoca accepts
it, and the mistake surfaces later, as a different kind of error.

```example
incompatible-connect
```

## What Flatten hands on

For Drivetrain: 94 equations in residual form (65 from components, 15 potential equalities and
14 flow sums from connections) over the model's flat, named variables. No tree remains and no
`connect` remains. The next phase, DAE construction, sorts those variables into states, algebraic
variables and parameters, and from there on refers to each one by its number.
