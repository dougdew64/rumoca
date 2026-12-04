# Flatten

## The problem Flatten solves

A Modelica model is a tree. Drivetrain is a voltage source, a resistor, an inductor, a motor
(`emf`), a gear and a few mechanical parts, each an instance of a class from the Modelica
Standard Library (MSL), and each class has members and equations of its own. Instantiate has
already worked out every instance and every modification (the Instantiate chapter walks the
tree it builds), so by now the tree is complete. But it is still a tree.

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
never writes `R.v`. The member `v` is declared in the MSL resistor's base class; Instantiate
made a copy of it for `R`, and Flatten gives that copy its path. If Drivetrain had two
resistors, there would be two variables, `R1.v` and `R2.v`.

```example
drivetrain-r-v
```

<details><summary>Question: does a class instance exist so that Flatten can prefix every name?</summary>

**Partly: it supplies the prefix, and Flatten does the renaming.** A class instance still holds
its class's equations as the library writes them. `R`'s says `v = R_actual*i`, unprefixed. What
it supplies is the context: its place in the tree, which becomes the prefix `R.`, and the scope
its names are looked up in. Flatten applies that in
[`qualify_cr_inner`](<code:crates/rumoca-phase-flatten/src/qualify.rs#fn qualify_cr_inner(>).
The model needs one namespace because it is one system of equations, and every unknown needs a
unique name.

**But renaming alone would need no stored copies**, only a walk that adds prefixes. The copies
exist because two uses of one class can differ in structure: a conditional part present in one
and absent in the other, an `if` equation taking a different branch, an array sized by a
different parameter. The Instantiate chapter's *Parts that do not exist* shows one in `R`.

**A dotted name is spelling, not identity.** Rumoca does not decide what is the same variable
by comparing names like `R.v`. The
[`InstanceId`](<code:crates/rumoca-core/src/ir_primitives.rs#pub struct InstanceId>) comment
says ids are carried through Flat "so phase boundaries never reconstruct occurrence identity
from rendered names." `R.v` is how the variable is written; instance 18 is what it is.

</details>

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
