# Calculus in HRW — where each idea of the review appears in a simulation

**Purpose:** pairs Doug's calculus and differential-equations review with HRW, so that each topic
is used where a simulation does it, which is what makes it stick this time.
**Status:** plan. Doug's intent, stated 2026-12-17: the review runs until the fall 2027 semester,
and it is also the foundation for the mechanical and electrical engineering he learns next.
**Read when:** starting a topic in the review (find where HRW uses it), or explaining a step of
the pipeline (find the calculus behind it).

## Why the pairing

Calculus learned on its own fades, because nothing uses it afterwards. Here each topic is used
again in the next HRW session, on a model whose numbers can be checked.

## The map

| Calculus idea | Where it appears in HRW |
|---|---|
| **The derivative** | `der(x)` in every Modelica model. The state equations say how fast each quantity changes. |
| **The integral** | Each solver step advances the state by approximating the integral of the derivative over the step ([`lectures/lecture-01-euler.md`](lectures/lecture-01-euler.md)). |
| **Taylor series** | A solver's error per step comes from the Taylor terms its formula drops. That is why, for a method of order *p*, halving the step divides the error at the end of a run by about 2^*p* (each step's own error, by about 2^(*p*+1)). |
| **Partial derivatives** | The Jacobian, the table of partial derivatives an implicit solver's Newton iteration needs at every step (once explained in `dae-pendulum.md`, deleted 2026-12-23). |
| **The chain rule** | Automatic differentiation, applied mechanically one operation at a time. Rumoca's `rumoca-eval-solve` crate computes Jacobian products this way (`ad.rs` for forward mode, `reverse.rs` for reverse). |
| **Differentiating an equation** | Index reduction (Pantelides) differentiates a model's constraint equations with respect to time. The pendulum's fixed length becomes a condition on velocity, then on acceleration (`test-model-notebook/CartesianPendulum`; once explained in `dae-pendulum.md`, deleted 2026-12-23). |
| **Differential equations** | Every model is one. Where an exact solution exists, a solver's numbers can be checked against it, which is a verification exercise in its own right. |

## How to use it

For each topic in the review: learn it from the book, then find its row here and see it in HRW
on a test model (`test-models/README.md` says what each is for). A row with no HRW view yet is a
question for Claude and possibly a feature request.
