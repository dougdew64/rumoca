# Instantiate

## The problem Instantiate solves

**Modelica has no runtime instances of classes.** In C++ or Java a class is a template for
objects that a running program creates: `new Resistor()` allocates one, fields refer to it, and
it can be shared, replaced or freed while the program runs. Nothing like that happens in
Modelica. A model is compiled into a system of equations, and then into a simulation model that
integrates numbered unknowns. No object is ever created, and nothing refers to anything.

**Instead, each declaration uses a modified class.** Drivetrain.mo writes one line for its
resistor:

```modelica
Modelica.Electrical.Analog.Basic.Resistor R(R = 0.5);
```

The part in parentheses is what Modelica's grammar calls a **class modification**. It modifies
the class `Resistor` for this one use: `R` is "a Resistor whose member `R` is 0.5". A second
resistor declared with `(R = 2)` would use a different modified class. A modification can also
change structure, not only values: `Resistor R(useHeatPort = true)` would give `R` a heat port
that the plain `Resistor` lacks.

**The modified class reaches all the way down.** Inside `Resistor` are declarations of its own:
`v`, the pins `p` and `n`, the parameter `R`. Each is again a use of a class (`Real`, `PositivePin`, …),
modified by its own declaration and by whatever modifications arrive from above, like the
`R = 0.5` that targets the member `R`. Where two levels both set the same thing, the outer one
wins ([`MLS §7.2`](<code:crates/rumoca-phase-instantiate/src/lib.rs#outer overrides inner>)).

That is the problem Instantiate solves. Resolve hands it **class definitions**: Drivetrain.mo and
every Modelica Standard Library (MSL) class it names, with each name resolved. A definition says
what a resistor has by default, and one definition serves every resistor in every model. Starting
from the model you asked for, Instantiate works out **the modified class of every declaration**,
recursively:

1. **Every declaration gets its own modified class**, all the way down to variables of built-in
   types such as `Real`.
2. **`extends` is merged**: a class's inherited members and equations become its own.
3. **Each modification is applied where it lands**, such as `R = 0.5` on the member `R.R`.
4. **Conditional parts exist or do not**, decided by their conditions, which modifications can
   change.

It also sizes arrays from parameters and pairs `inner` with `outer` declarations, which
Drivetrain does not use.

Because uses nest inside uses, the result is a **tree**. That tree is scaffolding. Neither the
system of equations Flatten builds from it nor the simulation model has a tree's shape: Flatten
takes each modified class's equations, renames them by path, and puts them all in one flat list.

The compile calls Instantiate through
[`instantiate_model_with_outcome_options`](<code:crates/rumoca-phase-instantiate/src/entry.rs#pub fn instantiate_model_with_outcome_options>)
([called here](<code:crates/rumoca-compile/src/session/compile_support.rs#instantiate_model_with_outcome_options(tree>)),
and what it builds is an
[`InstanceOverlay`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct InstanceOverlay>).

## Class instances, and why a component owns one

Rumoca keeps two kinds of record in that tree, and calls both "instances". **Neither is a
runtime object**: an instance here is a compile-time record of one use.

- A **component instance**
  ([`InstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct InstanceData>)) records
  a declaration: its name, its type, its value and attributes. `R`, `R.p` and `R.v` each have
  one.
- A **class instance**
  ([`ClassInstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct ClassInstanceData>))
  records one modified class: the class body (its equations, its `connect` statements and the
  declarations inside it), copied for one use, with that use's conditions decided.

A modified class exists for exactly one declaration: it is *that* declaration's class, made by
*its* modifications. So its class instance belongs to that declaration's component instance,
which is what `owner_component_id` records. The declarations inside the body are component
instances in turn, each owned by the class instance that declares it (`owner_class_id`). The two
kinds alternate down the tree, and both take their ids
([`InstanceId`](<code:crates/rumoca-core/src/ir_primitives.rs#pub struct InstanceId>)) from one
counter. In Drivetrain:

| id | kind | what it is | its owner |
|---|---|---|---|
| 1 | class instance | Drivetrain's own body | none: this is the root |
| 15 | component instance | `R`, declared in Drivetrain | class instance 1 |
| 16 | class instance | `R`'s modified Resistor | component instance 15 |
| 18 | component instance | `R.v`, declared in that body | class instance 16 |

"Owner" means parent in this tree, not anything about memory or lifetime. *(If an analogy helps:
a C++ member held by value, `struct Drivetrain { Resistor R; };`, lives inside its owner and is
never shared or reseated. Unlike C++, the body here can differ from one member to the next.)*

**Definitions are shared; class instances are not.** Each class instance names the definition it
copies (`class_def_id`). Four of Drivetrain's components (`src.p`, `R.p`, `L.p`, `emf.p`) have the
same pin class as their type, unmodified, and each still gets a class instance of its own. They
are four uses, and each contributes its own `v` and `i`: four different pairs of unknowns in the
system of equations. Drivetrain ends up with 48 class instances and 175 component instances.

Instantiate stores these in two flat tables keyed by id, `classes` and `components`; the owner
links are the only thing that makes them a tree. Here is that tree, drawn from those links:

```example
drivetrain-instance-tree
```

## `extends` adds to a class instance, not to the tree

The MSL `Resistor` declares few of its own members. Most come from classes it extends: a
two-pin interface with `v`, `i` and the pins `p` and `n`, and `ConditionalHeatPort`, which
supplies the optional heat port. Instantiate merges what they declare into the derived class
([`inheritance`](<code:crates/rumoca-phase-instantiate/src/inheritance.rs#merging inherited>)).

So `R` owns **one** class instance, not one per base class. That class instance, number 16,
holds eight equations from four classes: four written in `Resistor` itself, one in
`ConditionalHeatPort`, two in `OnePort` and one in `TwoPin`, the pin interfaces it extends. In
the tree, the members of all of them sit directly under `R`.

You can see this in the compilation report's Instantiate stage, which opens with the instance
tree beside a card for the chosen part. Click `R`: the card shows its component instance, the
class instance it owns, each of the eight equations quoted from its source file with the class
that wrote it, and `R`'s members with their bindings and where each is written.

The equations are kept **as the class writes them**. Class instance 16 says `v = R_actual*i`,
not `R.v = R.R_actual*R.i`. Giving each name its path is Flatten's job.

## Where Rumoca stores a modification

Rumoca does not keep the modification `(R = 0.5)` on the class instance; class instance 16 has no
field for one. It applies the modification instead, at the member it names: the parameter `R.R`
gets `0.5` as its `binding`, with a source span pointing at Drivetrain.mo line 12, and is marked
[`binding_from_modification`](<code:crates/rumoca-ir-ast/src/instance.rs#pub binding_from_modification>).
So the modified class is spread across the tree: its body in the class instance, and its modified
values on the component instances inside it. Instantiate collects the modifications in force at
each level
([`populate_modification_environment`](<code:crates/rumoca-phase-instantiate/src/mod_env.rs#fn populate_modification_environment>))
before it builds what lies below.

**Not every modification sets that flag.** The MSL `Resistor` itself writes
`extends ConditionalHeatPort(T=T_ref)`, a modification on its base class. In Drivetrain that
gives `R.T` the binding `T_ref`, written at Resistor.mo line 10, and `binding_from_modification`
is false for it. The flag is set only for a binding that comes from the **modification
environment**, the modifiers applied to a component from outside it
([`extract_binding`](<code:crates/rumoca-eval-ast/src/eval_instantiate/component_params.rs#pub fn extract_binding>)).
An extends clause's modifier is merged into the inherited declaration first, so Rumoca counts it
as the declaration's own binding. Flatten uses the flag to decide where to look up the binding's
names: where the modifier was written, or beside the component. So the flag does not answer
"was this value modified?"; where the binding is written does. The report's Instantiate card
shows both.

Nested modifications and `redeclare` have not been looked at yet.

## Parts that do not exist

A component can carry a condition, and the Resistor's heat port does:
`HeatPort_a heatPort(…) if useHeatPort`. `useHeatPort` defaults to false, so in Drivetrain
`R.heatPort` **does not exist**. Instantiate makes no instance for it and lists its path in the
overlay's
[`disabled_components`](<code:crates/rumoca-ir-ast/src/instance.rs#pub disabled_components>)
([decided here](<code:crates/rumoca-phase-instantiate/src/conditional_components.rs#pub(crate) fn mark_disabled_component_if_needed>)).
Drivetrain has six: `R.heatPort`, `emf.support`, `gear.support`, `r2t.supportR`,
`r2t.supportT` and `mount.heatPort`. The tree above shows them greyed.

A condition can also choose equations. `ConditionalHeatPort` says that when there is no heat
port, the temperature is the fixed parameter `T`: `if not useHeatPort then T_heatPort = T`.
Class instance 16 records the branch it took on `not useHeatPort` in its
[`parameter_branch_selections`](<code:crates/rumoca-ir-ast/src/instance.rs#pub parameter_branch_selections>).
A resistor declared `Resistor R(useHeatPort = true)` would get a heat port and different
equations. Two modified classes of one definition can differ in **structure**, not only in
values, which is why each use needs a class instance of its own rather than a shared one.

## What Instantiate hands on

For Drivetrain: 48 class instances and 175 component instances, joined by owner links, with six
parts disabled. The equations are still written in each class's local names, and the `connect`
statements are still `connect` statements.

Typecheck runs next. It checks types and evaluates array dimensions in the same overlay
([called here](<code:crates/rumoca-compile/src/session/compile_support.rs#typecheck_instanced_with_unit_metadata_policy(>)).
Then Flatten gives every variable its path and turns the whole tree into one list of equations.
The compilation report's Instantiate stage shows the overlay as it is
[recorded just before Typecheck](<code:crates/rumoca-compile/src/session/compile_support.rs#crate::observe::record_instantiated(&overlay)>).
