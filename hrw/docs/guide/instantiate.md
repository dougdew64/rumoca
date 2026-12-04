# Instantiate

## The problem Instantiate solves

Resolve hands Instantiate a set of **class definitions**: Drivetrain.mo and every Modelica
Standard Library (MSL) class it names, with each name already resolved to the class it means. A
definition is a type. `Resistor` says that a resistor has two pins, a resistance `R` with a
default value, and a handful of equations. One definition serves every resistor in every model.

Nothing in the definitions says what exists in *this* model. Drivetrain.mo writes one line for
its resistor:

```modelica
Modelica.Electrical.Analog.Basic.Resistor R(R = 0.5);
```

That line does say one thing about `R`'s contents: its resistance is 0.5, overriding the
class's default. Everything else comes from the definition. The line does not say that `R` has
a voltage `v`, two pins, or a heat port that is switched off, nor which member `R = 0.5` sets
(a parameter, also named `R`, inside the resistor). Working that out is Instantiate's job. Starting from the model you asked for, it settles **which parts exist, what
each contains, and with what values**:

1. **Every declaration becomes an occurrence of its own**, all the way down to variables of
   built-in types such as `Real`.
2. **`extends` is merged**: a class's inherited members and equations become its own.
3. **Each modification lands on the thing it sets**, such as `R = 0.5` on the parameter `R.R`.
4. **Conditional parts exist or do not**, decided by their conditions.

It also sizes arrays from parameters and pairs `inner` with `outer` declarations, which
Drivetrain does not use.

The compile calls Instantiate through
[`instantiate_model_with_outcome_options`](<code:crates/rumoca-phase-instantiate/src/entry.rs#pub fn instantiate_model_with_outcome_options>)
([called here](<code:crates/rumoca-compile/src/session/compile_support.rs#instantiate_model_with_outcome_options(tree>)),
and what it builds is an
[`InstanceOverlay`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct InstanceOverlay>).

## Two kinds of instance

Instantiate makes two kinds of occurrence, and both take their ids
([`InstanceId`](<code:crates/rumoca-core/src/ir_primitives.rs#pub struct InstanceId>)) from one
counter:

- A **component instance**
  ([`InstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct InstanceData>)) is one
  occurrence of a declaration, such as `R`, `R.p` or `R.v`. It holds the declaration's name,
  type and values. Its link up the tree is `owner_class_id`: the class instance that declares
  it.
- A **class instance**
  ([`ClassInstanceData`](<code:crates/rumoca-ir-ast/src/instance.rs#pub struct ClassInstanceData>))
  is one copy of a class body (its equations, its `connect` statements and the declarations
  inside it), made because one component has that class as its type. Its link is
  `owner_component_id`: the component it belongs to.

The two alternate down the tree. In Drivetrain:

| id | kind | what it is | its owner |
|---|---|---|---|
| 1 | class instance | Drivetrain's own body | none: this is the root |
| 15 | component instance | `R`, declared in Drivetrain | class instance 1 |
| 16 | class instance | the Resistor body made for `R` | component instance 15 |
| 18 | component instance | `R.v`, declared in that body | class instance 16 |

**Definitions are shared; class instances are not.** Each class instance names the definition
it copies (`class_def_id`). Four of Drivetrain's components (`src.p`, `R.p`, `L.p`, `emf.p`)
have the same pin class as their type, and each still gets a class instance of its own, holding
its own `v` and `i`. Drivetrain ends up with 48 class instances and 175 component instances.

Instantiate stores these in two flat tables keyed by id, `classes` and `components`; the
owner links are the only thing that makes them a tree. Here is that tree, drawn from those
links:

```example
drivetrain-instance-tree
```

<details><summary>Question: why is a class instance "owned" by a component? That is not how Java works.</summary>

In Java, `new Resistor()` makes an object that exists on its own; a field only refers to it.
Two fields can share one object, a field can be pointed at another object, and the object can
outlive the field. Nothing owns it.

Modelica has no `new`, no references and no reassignment. A declaration *is* its part, and the
model's structure is fixed before simulation starts. So a class instance is not an object
somewhere in memory; it is the body that one declaration expanded into. It is never shared, and
it means nothing without that declaration. "Owner" here means parent in a tree, not who manages
a lifetime.

*(An analogy, not Rumoca's wording: a C++ member held by value, `struct Drivetrain { Resistor
R; };`, which lives inside its owner and cannot be shared or reseated. Rumoca keeps the
declaration and the body as two records because they hold different things: the declaration
holds `R`'s values, the body holds the Resistor's equations.)*

</details>

## `extends` adds to a class instance, not to the tree

The MSL `Resistor` declares few of its own members. Most come from classes it extends: a
two-pin interface with `v`, `i` and the pins `p` and `n`, and `ConditionalHeatPort`, which
supplies the optional heat port. Instantiate merges what they declare into the derived class
([`inheritance`](<code:crates/rumoca-phase-instantiate/src/inheritance.rs#merging inherited>)).

So `R` owns **one** class instance, not one per base class. That class instance, number 16,
holds eight equations from four source files: four written in `Resistor` itself, one in
`ConditionalHeatPort`, and three in the pin interfaces it extends. In the tree, the members of
all of them sit directly under `R`.

The equations are kept **as the class writes them**. Class instance 16 says `v = R_actual*i`,
not `R.v = R.R_actual*R.i`. Giving each name its path is Flatten's job.

## A modification lands on what it sets

`R(R = 0.5)` modifies `R`, but class instance 16 has no place to store a modification. The
value is pushed down to the component it names: the parameter `R.R` gets `0.5` as its
`binding`, with a source span pointing at Drivetrain.mo line 12, and is marked
[`binding_from_modification`](<code:crates/rumoca-ir-ast/src/instance.rs#pub binding_from_modification>).
Instantiate collects the modifications in force at each level
([`populate_modification_environment`](<code:crates/rumoca-phase-instantiate/src/mod_env.rs#fn populate_modification_environment>))
before it builds what lies below.

This has been checked for this simple modification; nested modifications and `redeclare` have
not been looked at yet.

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
A resistor with `useHeatPort = true` would get a heat port and different equations. This is why
every use of a class needs its own class instance: two uses can differ in **structure**, not
only in values.

## What Instantiate hands on

For Drivetrain: 48 class instances and 175 component instances, joined by owner links, with six
parts disabled. The equations are still written in each class's local names, and the `connect`
statements are still `connect` statements.

Typecheck runs next. It checks types and evaluates array dimensions in the same overlay
([called here](<code:crates/rumoca-compile/src/session/compile_support.rs#typecheck_instanced_with_unit_metadata_policy(>)).
Then Flatten gives every variable its path and turns the whole tree into one list of equations.
The compilation report's Instantiate stage shows the overlay as it is
[recorded just before Typecheck](<code:crates/rumoca-compile/src/session/compile_support.rs#crate::observe::record_instantiated(&overlay)>).
