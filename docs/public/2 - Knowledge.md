# Chapter 2 - Knowledge

We define _knowledge_ as a set of statements. A _statement_ is a combination of an atom `%a%` with an object `%p%`, written `%a% is %p%`. Mathematically, it is a pair. Semantically, a statement states that an atom `%a%` has the property `%p%` and therefore is an element of the set of all objects that have this property.

## Properties Of Atoms And Composites

An object `%p%` is a property of an atom or a composite `%o%` in (knowledge) `%K%` iff

- `%o%` is an atom and `%o% is %p% ∈ %K%`; or
- `%o%` is a composite and `%p% ∈ %o%`.

The properties set of an atom or composite `%o%` in (knowledge) `%K%` is defined to be the set of all objects that are properties of `%o%`.

An object `%c%` is a _property constructor_ in knowledge `%K%` iff there exists an object `%f%` such that `property_constructor ·· %f%` is a property of `%c%` in `%K%`. This `%f%` is the property constructor's _constraint_. It follows that both atoms and composites may be property constructors. [Knowledge validation condition 1](./4%20-%20Validation.md#validation-of-knowledge) assures that there is at most one such `%f%`.

It is forbidden to ask for properties of a construction.
