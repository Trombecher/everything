are the things things have properties, attributes, or anything?

a building has three exits
a house has a window
the sky has the color blue -> better: the sky is blue
we have three days left until we go home

## Question

> Plane1 has three exits.

Does this lower to `plane1 is having exist_count 3` or `plane1 is having {exit_count 3}`. What is `exit_count`, what is `exit_count 3` and what is `{exist_count 3}`?

If we constrain things an object can have to be "items", is `exit_count 3` or `{exit_count 3}` an item? What does "having" mean? Do things just have other things?

## Example

> Boing is a manufacturer. Boing 747 is a plane type which has manufacturer Boing.

Then this lowers down to `Boing747 is having Boing` because Boing is a manufacturer. _But how do you assert that no plane (type) has two manufacturers?_ This constraint must be validated by the `plane_type` property. OR SOLUTION (!): we just add another property that `having` checks for and executes the constraint in its constraint. something like

```
having is property_constructor thing |-> thing is having_constraint x => x thing

Boing is manufacturer
Boing is having_constraint applied |-> count (applied is having ? filter x |-> x is manufacturer) == 1

Boing747 is having Boing
```

## Potential alternate model

basic statement `a has b`, being with a property contructor `a has being something`...

## knowledge accumulated

y has a property x -> y is x
