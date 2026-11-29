# Chapter 1 - Objects

## Things

Living beings talk and think about things. These things are our domain of discourse. Whenever we write things down, create data structures, or try to store them in databases, we _model_ the things so computers can work with them.

Instead of providing plain data primitives like records, maps, integers, floats, lists, boolean and so, Everything aims to provide a meta-model which closely follows the semantics of things themselves. _Properties_ are the main mechanism of adding semantic information to a thing. The Everything model's primitive is the _object_.

## Notation in this Documentation

Metavariables in text-expressions begin with `%` and end with `%`. Line comments are denoted with `# ...`. Object-specific syntax is introduced in the following sections.

## Objects

**An _object_ is either an atom, a composite, or a construction.**

### Atoms

**An _atom_ represents a thing whose semantic meaning extends beyond its properties. It is identified by what it is and not only by what properties it has.**

An atom is constructed from a non-negative integer called _id_ which identifies it. Ids of atoms must not carry any semantic meaning related to the atom in the integer. They are global identifiers and it is STRONGLY recommended to use some combination of time and randomness (like ULIDs) to generate them. This ensures globally unique ids.

An atom with id `%n%` is denoted `@%n%`. Throughout this documentation, aliases are used to denote atoms instead of repeating these long ids. Aliases encode the semantic meaning into text, making it easier to work with atoms. **However, these are only (unique) text aliases in this documentation.** The real integer values of these atoms can be looked up in [`crates/everything/src/model/atoms/mod.rs`](../../crates/everything/src/model/atoms/mod.rs).

### Composites

A _composite_ represents a thing which derives its entire semantic meaning from its properties.

A composite is constructed from a mathematical set of objects, its _properties_.

It is written as a comma-separated collection enclosed in mathematical angle brackets `⟨` (U+27E8) and `⟩` (U+27E9), for example `⟨%a%, %b%, %c%⟩`. The empty composite is written `⟨⟩`. Composites are unordered: `⟨%a%, %b%⟩` and `⟨%b%, %a%⟩` denote the same object. Composites may only contain an object at most once, duplicates are removed: `⟨%a%, %a%⟩ == ⟨%a%⟩`.

Composites are not (mathematical) sets but behave similarly to mathematical sets. The common model for sets is described in [Chapter 4](./4%20-%20Common%20Models.md#sets).

### Constructions

A _construction_ represents the creation of a property from two things.

A construction is a combination of two objects, written `%a% ·· %b%`, where `··` consists of two middle dots (U+00B7 U+00B7), with a space on each side. Constructions construct properties from a "property constructor" object (here `%a%`) and a "value" object (here `%b%`).

The purpose of constructions is to give objects "roles" when used in larger structures. The object model itself cannot impose constraints on what objects can be used as property constructors; knowledge validation lets a knowledge attach constraints to the constructors it uses, but it does not limit which constructors can be introduced. See [Limits of Validation](./2%20-%20Knowledge.md#limits-of-validation).

Constructions associate to the right: `%a% ·· %b% ·· %c% == %a% ·· (%b% ·· %c%)`.

### Equality

Objects can be compared using structural equality. If your model encodes semantic meaning uniquely into object structure, then two objects are structurally equal if and only if they are semantically equal. This is a VERY useful property to have and one of the main goals of Everything: providing a framework to allow users to quantify semantic meaning.

## Modeling

A _model_ is a set of pairs of things and objects. Each pair in the model may be read as "object represents thing". A thing might be represented by multiple objects but an object may only represent one thing. If multiple objects represent one thing, the model may name one object as the _canonical_ representation of that thing.

The act of determining the model is called _modeling_.

### Closed Models

A model is _closed_ iff every thing in the model is represented by at most one object. This implies that the model is a bijection (one-to-one mapping of things and objects).

Typically, closed models regard things which act as new primitives themselves. For example, the integer model used by Everything is closed since the focus of an integer is not its properties but its identity.

### Open Models

A model is _open_ iff it is not closed.

Typically, open models regard things whose properties are more important than their identity. For example, collections, like sets or lists, are modeled openly since the items are what derives most of the semantics. The set model used by Everything is open, since `⟨contains ·· 1, contains ·· 2, red⟩` represents the set which has items 1 and 2.

### Semantic Versus Structural Equality

Two objects are _semantically equal_ iff the things they represent are equal.

In closed models, structural equality implies semantic equality and vice versa. In open models, structural equality implies semantic equality but not necessarily the other direction: two things may be the same but be modeled by different objects.

## Examples

### Natural numbers

You can model the natural numbers recursively by following a similar approach to the Peano axioms:

- 0 is represented by the atom `zero` and
- n + 1 is represented by the `⟨successor_of ·· %n%⟩`.

Thus, 1 is `⟨successor_of ·· zero⟩` and 2 is `⟨successor_of ·· ⟨successor_of ·· zero⟩⟩`.

### Model of itself

You can model the Everything object model in itself.

- Atoms can be modeled as `⟨atom ·· %n%⟩` where `%n%` is a natural number.
- Constructions can be modeled as `⟨constructor ·· %c%, value ·· %v%⟩` where `%c%` and `%v%` are both modeled objects.
- Composites can be modeled as composites whose properties are `⟨has_property ·· %p%⟩` for each property `%p%` of the modeled composite. The empty composite is modeled as `⟨⟩`.

## Say Hi to our Mascot!

`⟨··⟩`

Isn't it cute?
