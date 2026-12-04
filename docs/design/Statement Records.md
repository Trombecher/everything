# Statement Records

**Status: resolved.** A statement is a composite object — a _statement record_ — with two core members, `statement_subject ·· %a%` and `statement_property ·· %p%`, and any number of additional members that are properties of the statement itself: who asserted it, when it was added, how a value was measured, or what derived it. For every pair of a subject and a property there is at most one record in a knowledge (the _uniqueness condition_, called _constraint X_ while it was debated). Merging knowledges unions their records, fusing records with the same core.

The public chapters and the implementation still describe the pair model. They are to be rewritten when the records model is implemented. So that the current model remains understandable after that rewrite, this document also records the pair model's semantics in full. The three candidate designs were called _option A_ (a context slot), _option B_ (records), and _option C_ (do nothing) during the discussion. The option labels in [How should `has` be modeled](./Q%20and%20A/How%20should%20_has_%20be%20modeled.md) are unrelated to the labels here.

Throughout the discussion, implementation cost was explicitly deprioritised: the project seeks the best theoretical model, on the premise that only a good model permits good implementations. Arguments about indexing, file formats, and migration therefore carried little weight; arguments about semantics carried all of it.

## The Question

A statement in the current model says that an atom has a property, and nothing else:

```
tree is property_constructor ·· %f%

treeA is tree
```

`treeA is tree` does not reveal who said it, when it was recorded, why it may be assumed, or how sure anyone is of it. The absence becomes acute for statistical knowledge. If a knowledge states the average height of a tree in the world, that statement tells us nothing about whose measurement it is, how it was obtained, or how confident it is. The measurement is the fact-bearing part, and the current model has no place to put it.

There is a further, far-goal motivation: theorems should become first-class, usable by knowledge inference, and verifiable if a proof assistant is ever added. A derived statement should record what derived it.

### The Caching Framing

The problem can be lowered to caching. Within a single knowledge base, every statement has the same owner — the owner of the knowledge base — so provenance is degenerate and needs no representation. Provenance becomes _information_ exactly when knowledge crosses a boundary: when I merge knowledge with my friend, I store their statements to back them up and to reason about both knowledges, and after the plain union no one knows which statements came from where.

This framing yields the requirement that eliminated doing nothing:

> **Provenance must be total and automatic.** A mechanism that records origin only when someone bothers to opt in cannot fix merging, because a foreign knowledge base — produced by a different tool, or by hand — will not have opted in.

The merge story and the theorem story are the same mechanism seen from two sides: a statement's context records _why it is in the knowledge_ — asserted by the owner, imported from a friend, measured by David, or derived from a theorem.

## The Current Model

This section documents the pair model completely, so that it remains understandable once the chapters are rewritten for records. A reader of the future should not have to reconstruct the pair model from old chapter revisions.

### Statements Are Pairs

[Chapter 2](../public/2%20-%20Knowledge.md) defines: a _statement_ is a combination of an atom `%a%` with an object `%p%`, written `%a% is %p%`. Mathematically, it is a pair. Semantically, a statement states that an atom `%a%` has the property `%p%` and therefore is an element of the set of all objects that have this property.

The subject is an atom by definition; there is no separate rule rejecting composites (see [Disallowing Composite Subjects](./Disallowing%20Composite%20Subjects.md)). The properties of an atom in a knowledge are the objects `%p%` for which `%a% is %p%` is in the knowledge; the properties of a composite are exactly its members; a construction has no properties, and it is forbidden to ask for them. Every object that has properties has exactly one property set: the knowledge supplies it for an atom, the object itself is it for a composite. This invariant is untouched by the records model.

Knowledge is a **set** of statements. There are no duplicates: a fact is present or absent, never present twice. Knowledge is therefore a set of canonical facts, not a log of assertion events. Statements are global: a statement about an atom is expected to hold everywhere the atom is known.

### How Knowledge Is Represented

Abstractly, a knowledge is the set of its statements. Concretely, the implementation groups statements by subject: a persistent map from atoms to ordered sets of property objects, where each entry of the map contributes the statements `%a% is %o%` for every object `%o%` in its values (`crates/everything/src/knowledge/mod.rs`). A statement is a pair of an atom and an object in memory.

On disk, [File Format v1](../spec/File%20Format%20v1.md) encodes a statement as an atom id followed by an object, `statement := atom:u128 object`, and applies additions and removals as change records. Inserting a statement that is already present and removing one that is not present are no-ops — set semantics again. The text surface for agents is a knowledge document: a sequence of `%a% is %p%` lines, compiled to statements before anything is stored.

### Validation Of Pairs

Knowledge `%K%` is _valid_ iff ([Chapter 4](../public/4%20-%20Validation.md#validation-of-knowledge)):

1. for all atoms and composites `%o%` that occur in `%K%` there exists at most one object `%f%` such that `property_constructor ·· %f%` is a property of `%o%` in `%K%`;
2. for all atoms and composites `%o%` that occur in `%K%` there exists at most one object `%f%` such that `non_constructed_property ·· %f%` is a property of `%o%` in `%K%`; and
3. for every statement `%a% is %p% ∈ %K%`, `%p%` is a valid property of `%a%` in `%K%`.

The base knowledge pins the constraints of `property_constructor` and `non_constructed_property`; implementations may realise conditions 1 and 2 through those pinned, implementation-defined constraints (`%h%` and `%g%` in the chapter). Validity is not monotone — a constraint may query the entire knowledge, so adding a statement can invalidate a statement elsewhere. Validity is undecidable in general. A knowledge imposes no restrictions on _which_ facts may be stated; contradictory facts are valid unless a user constraint rejects them.

### Merging Sets Of Pairs

[Chapter 6](../public/6%20-%20Across%20Knowledges.md): merging two knowledges requires renaming atom ids so they match, and then unions the sets of statements. Even if both parts are valid, the union may be invalid; the verdicts for the parts cannot be reused, because constraints may query the entire knowledge. The union must be validated in full, and it is the maintainers' job to reconcile what fails. Merging is a substrate operation of the model, and it is the operation that destroys provenance: after the union, nothing records which statements came from which side.

### The Reification Workaround

The pair model's documented answer for a value that needs to be talked about is to reify it as an atom (see [Disallowing Composite Subjects](./Disallowing%20Composite%20Subjects.md)):

```
alice_address is address ·· ⟨street ·· "Main St", city ·· "Bonn"⟩
post_office is verified_address ·· alice_address
```

Applied to statements, the pattern mints one atom per statement that needs metadata, carrying the subject and the property as properties of that atom. It works, and it remains the escape hatch of the records model (see [Statements About Statements](#statements-about-statements)). But it is opt-in and per-statement: a friend's knowledge will not have reified its statements, so a merge cannot recover ownership retroactively. The [`has` discussion](./Q%20and%20A/How%20should%20_has_%20be%20modeled.md) had already flagged the gap as unsolved: "temporal and provenance qualification … A doesn't solve it either", for its own two options.

## Option C: Keep Pairs

_Do nothing._ A user who wants metadata on a statement puts it into property slots of their own modelling and adjusts the constraints.

The position has real arguments. The model stays deliberately small: knowledge is a set of atom-property pairs, and everything else — versioning, history, now provenance — is pushed up one level to the user, following [Database-Level Versioning](./Database-Level%20Versioning.md). Nothing is inexpressible: the reification pattern above is a complete workaround. The model refuses to impose an intrinsic model of history-keeping on every user.

The position was rejected on two grounds.

First, the totality requirement. Reification is a convention, and conventions cannot be total. A merge of two knowledges that did not reify their statements destroys origin permanently; no user model can recover it after the fact.

Second, the versioning analogy does not transfer. Database-level versioning was rejected because versioning is not a substrate operation: no model-internal step destroys version information if the user does not model it. Merging _is_ a substrate operation ([Chapter 6](../public/6%20-%20Across%20Knowledges.md)), and the plain union it performs destroys origin by construction. Where the substrate itself loses the information, "push it to the user" has nothing to push. The pattern of refusing intrinsic models survives; this case simply does not match it.

## Option A: A Context Slot

_Extend the statement by a third slot_, an object that provides context to the statement: a source, a time, a validity period, a confidence. During the discussion the design was refined in two steps: the context may be **any object** (an atom for an origin entity that can accumulate statements of its own; a composite for closed inline qualifiers), and the context is **optional** (statements may lack one; the model stays inert, and no built-in owner atom is introduced; a system-filled default context was considered and rejected in favour of this).

### The Case For The Slot

- The abstract model barely moves. The properties of an atom become the objects `%p%` for which some statement `(%a%, %p%, %c%)` exists — with or without a context — so the context is existentially quantified, property lookup is context-blind, and everything built on it keeps working. Validation condition 3 is unchanged.
- Merging becomes a union of tagged statements; origin survives by construction, and the totality requirement is met by tooling writing contexts at the import boundary.
- The pair remains the unit of logical content; the propositional reading of the chapters survives.
- External evidence corroborates a structural answer. In RDF, the provenance problem met exactly this fork. Reification — describing statements as first-class resources — was standardised early and saw essentially no adoption for provenance, while quads and named graphs — an additional context slot per statement — became the working provenance mechanism.

### The Semantic Mismatch

The decisive objection: the context object is **not the statement**. Consider

```
tree_1 is having_height_in_meters ·· 3
```

and the wish to record that this statement was added on a particular date, and that David measured it with his tape measure. These really _are_ properties — of the statement. Under option A they must be placed on a context object, which is a separate object that holds properties _about_ the statement. The provenance ends up beside the statement instead of on it. A single context slot also forces all kinds of provenance into one nested object, and to say more about a composite context later is impossible without reifying it anyway.

### The Convergence With Records

With the two refinements above in place, options A and B turned out to carry the same data. A's

```
(%a%, %p%, ⟨m1, ..., mk⟩)
```

is B's

```
⟨statement_subject ·· %a%, statement_property ·· %p%, m1, ..., mk⟩
```

— the context composite and the metadata members are the same information, differently packaged. What remained of the choice between A and B was packaging, and packaging is a semantic question here: _where do the properties of a statement belong._ Option A answers "on a separate context object"; option B answers "on the statement itself". The validation scope differs accordingly: under A, context members fire their constraints with the context as subject; under B, metadata members fire with the statement record as subject — a constraint about a statement finally sees the statement. The discussion chose B's answer.

## Option B: Statements As Records

A statement is a composite with two core members and any number of context members. The example from the mismatch section becomes:

```
⟨
    statement_subject ·· tree_1,

    # The constraint of `having_height_in_meters` does not fire here:
    # the construction is a value of `statement_property`, not a member
    # with the record as subject. Knowledge validation supplies the
    # subject; see Validation Of Records.
    statement_property ·· (having_height_in_meters ·· 3),

    added_on ·· ⟨date_time ·· ...⟩,

    source ·· David,

    determined_with ·· tape_of_david
⟩
```

A composite is a statement record iff it has exactly one `statement_subject ·· %a%` member whose value is an atom and exactly one `statement_property ·· %p%` member whose value is an object. The pair `(%a%, %p%)` is the record's **core**. Every other member is **context**: an ordinary property of the record, validated with the record as its subject.

### Records Are Not Subjects

A record is never the subject of a statement. Nothing is asserted _about_ records; records are what assertions are made _of_. The subject restriction survives unchanged: the core's subject member carries an atom, exactly as the pair model's subject is an atom, and what the restriction protects — an object's property set from knowledge — is untouched. Records are the knowledge, not things the knowledge describes. (The label "composite subjects" never applied here; composites remain unassertable.)

Records are first-class _objects_ in the open sense: they are values, members of other composites, and results of computation. Subjecthood remains reserved for atoms, as before.

### Four Objections And Their Resolution

**1. Constraint scope.** The first objection, by analogy with the strongest argument against containers in [the `has` discussion](./Q%20and%20A/How%20should%20_has_%20be%20modeled.md) ("the inner role loses its subject"), was that deep validation would fire the property constructor's constraint with the record as the subject, not with `%a%`. The mechanics turned out to run the other way. In the sketch above, `%p%` sits in a _value_ position (`statement_property ·· %p%`), and [Chapter 4](../public/4%20-%20Validation.md#validation-of-objects) already specifies that a construction used only as a value is checked structurally — its constructor must be a property constructor and its value must be valid — while its constraint runs only where a subject exists. So no constraint misfires on records. The actual work is the opposite of the objection: a new rule must _supply_ the subject (see [Validation Of Records](#validation-of-records)). The redesign was accepted explicitly: the new model may introduce new asymmetries in validation, and it also removes some — statements stop being a non-object primitive, and the most common constraint dodge (see below) is closed for the default storage form.

**2. First-classness and citation.** Composites cannot be subjects, so one cannot state things about a record; and a composite is its members, so annotating a record produces a _different_ object — wouldn't citing a record require reproducing its entire annotated value? The resolution: **cite the core**. The pair `(%a%, %p%)` is the statement's name, and the uniqueness condition guarantees it resolves to at most one record. A citation is the value `⟨statement_subject ·· %a%, statement_property ·· %p%⟩`. This also makes the records model a repaired version of RDF reification: reification there failed because a reified statement was not thereby _asserted_ and because its identity was loose; a record **is** the assertion, and the uniqueness condition pins its core.

**3. Indexing.** A map from atoms to their records keeps property lookup logarithmic; even a per-atom scan is bounded by that atom's facts. In any case, implementation cost was deprioritised for this discussion.

**4. The self-model.** [Chapter 1](../public/1%20-%20Objects.md#model-of-itself) shows that the object model can encode itself. The objection read the records model as confusing a demonstration of expressive completeness with a storage architecture. The response: the similarity is not a coincidence. Everything is inherently self-reflective, and a model whose statements are objects is the one the self-model already describes. The stronger precedent is [Open Node Definitions](./Open%20Node%20Definitions.md): node objects are recognised composites that already carry `summary`, `source ·· ⟨file, line⟩`, author, and review status as open properties, "next to the code it describes". That design is resolved; the records model extends the same resolution from programs to statements. Option B was not proposed arbitrarily but because the model may be _better_.

## The Accepted Price: Sentences Versus Utterances

One semantic price is accepted consciously, and it is the only deep one. Under the pair model (and under option A), knowledge is a set of **sentences**: propositions, with annotations living beside them; `a is p` holds directly. Under the records model, knowledge is a set of **utterances**: records, each an assertion event with its content and its context. The proposition is recovered by projection:

> `%a%` has the property `%p%` in `%K%` iff some record in `%K%` has the core `(%a%, %p%)`.

[Chapter 2](../public/2%20-%20Knowledge.md)'s definition moves one indirection deeper. In exchange, the properties of a statement live on the statement, are ordinary members of an ordinary object, and are validated with the statement as their subject.

## The Uniqueness Condition

> For any two records in a knowledge, equality of their subjects and their properties implies that the records are equal: **at most one record per core pair**.

The contrary position — one record per attestation — was argued first: merging would stay a plain set union, discarding an import would be a bulk delete, and correlated per-source context would stay flat. Three arguments defeated it.

**1. Unambiguous location of context.** With one record per fact, the context of a statement has exactly one place: the record's own property set. `properties_of(record)` _is_ the whole context of the fact; no query or aggregation gathers it; and a citation of the core resolves to exactly one record.

**2. No silent contradictions.** Two knowers exchange a statement in real life, by speech. One later claims the statement was made by a woman; the other claims it was made by the same person, who is a man. Both claims cannot be true at once. If the merge simply kept both versions, the knowledge would carry the contradiction silently, each record locally valid. The uniqueness condition instead forces the maintainers to union the record and fix what appears — and what appears, appears on the property constraints of the fused record.

**3. Unambiguous enumeration.** Iterating the statements of a knowledge should yield each fact once with its context. Under non-uniqueness, iteration would yield duplicate metadata for the same fact, and "the" context of a statement would be a merge of whatever was found.

Read in the model's own terms, the first and third arguments are the one-property-set invariant applied to statements: the core pair — the thing a user means by "the statement" — would otherwise have as many property sets as attestations, scattered across sibling records. The pair model has always been canonical facts, each once; non-uniqueness would introduce statement multiplicity, an evidence-log reading the model has never had. The uniqueness condition keeps a bijection: records correspond to facts one-to-one.

The second argument has an exact precedent: knowledge validation conditions 1 and 2 are already at-most-one rules (at most one `property_constructor ·· %f%` per object, at most one `non_constructed_property ·· %f%` per object), enforced through pinned base constraints. The uniqueness condition is the same rule for statements, a **fourth condition** of knowledge validation, enforced the same way.

### Contradictions About The World Versus About The Statement

The second argument must be stated precisely, because its strong form would condemn the current model too. If both knowers agree that `%X%` stated the fact and disagree about `%X%`'s gender, the contradiction is _about the world_: `X is gender ·· woman` and `X is gender ·· man` are ordinary statements, the model deliberately tolerates contradictory facts unless a user constraint rejects them ([Limits of Validation](../public/4%20-%20Validation.md#limits-of-validation)), and the records model does not change that. The uniqueness condition's contribution is narrower and is the novel capability: when the **same aspect of the statement's own context** collides — two sources, two added dates — the collision must be resolved inside one record, where the metadata members' constraints fire with the record as their subject and can reject it. The condition does not fix disagreement about the world; it makes disagreement about context locally checkable.

### Enumeration And Counting

Since every record has exactly one core and every core has at most one record, statements enumerate and count exactly as in the pair model: each fact once, now with its context attached. Validation loops and progress reporting keep their meaning.

## Merging Knowledges

Unioning two knowledges unions their records, and **records with the same core are unioned themselves**: the fused record is the member-set union of the records with that core. Records are composites, the cores of the fused group are equal and contribute once, and the operation is mechanical and total. Renaming atom ids so they match, as [Chapter 6](../public/6%20-%20Across%20Knowledges.md) requires, precedes the union as before.

Fusion absorbs repetition: importing the same knowledge twice changes nothing, because the member-set union of a record with itself is the record. Set semantics does the deduplication.

The fused knowledge is **not thereby valid**:

- Colliding context members survive structurally. If both sides recorded an `added_on` date, the fused record has two `added_on` members; whether that is valid is decided by the `added_on` constraint, firing with the record as its subject.
- The union may violate ordinary conditions, exactly as in the pair model. The verdicts for the parts cannot be reused; the union must be validated in full; it is the maintainers' job to reconcile what fails. [Chapter 6](../public/6%20-%20Across%20Knowledges.md) is unchanged in substance.

Two consequences for how context members should be declared:

- A metadata constructor on records should declare itself **unique-valued** (so fusion surfaces a conflict as a validation failure — the second argument for uniqueness, realised mechanically) or **set-valued** (so fusion is legal and meaningful, as with multiple sources).
- **Correlated** per-source context — a source together with its date and instrument — should not be flattened into independent members, because fusion would scramble the pairing. It takes the paired form:

```
measured ·· ⟨
    contains ·· ⟨
        source ·· David,
        at ·· ⟨date_time ·· ...⟩,
        determined_with ·· tape_of_david
    ⟩,
    contains ·· ⟨
        source ·· Alice,
        at ·· ⟨date_time ·· ...⟩
    ⟩
⟩
```

The paired form is also the documented trade of the uniqueness condition for import flows: discarding an import is record-level where the imported knowledge was the sole attester of a fact, and member-level where facts were shared; where that granularity matters, the pairing preserves it. This is a trade to model deliberately, not a flaw — the same information that a context slot would have held is available, but it lives on the statement, under the statement's own constraints.

## Validation Of Records

Records are ordinary composites and must be valid objects in `%K%`: every member is a valid property of the record. The core constructors are pinned in the base knowledge: `statement_subject` requires its value to be an atom; `statement_property` requires its value to be a valid object. Context members fire their constraints with the record as their subject — the honest validation scope that decided the packaging: a constraint about statements sees the statement.

The property object itself sits in a value position, so it is checked structurally, and its own constraint does not fire with the record as subject ([Chapter 4](../public/4%20-%20Validation.md#validation-of-objects)). The subject is supplied by knowledge validation instead.

### The Extraction Rule

> For every record in `%K%` with core `(%a%, %p%)`, `%p%` is a valid property of `%a%` in the complete knowledge.

This is condition 3 restated over records, and it is the load-bearing rule of the redesign. [Chapter 4](../public/4%20-%20Validation.md#validation-of-objects) already documents that nesting a construction one level deeper is enough to skip its constraint; if knowledge validation did not extract the core and fire `%p%`'s constraint with `%a%` as the subject, that dodge would become the default storage form of every statement, and no property constructor's constraint would apply to knowledge at all. With the rule, statements are validated exactly as in the pair model: the rule fires `%p%`'s constraint with `%a%`, and conditions 1 and 2 keep their wording unchanged, since "a property of an atom in `%K%`" now reads through the projection.

### The Fourth Condition

The uniqueness condition becomes the fourth condition of knowledge validation, alongside the restated condition 3: for any two records with equal cores in `%K%`, the records are equal. It is enforced like conditions 1 and 2, through pinned, implementation-defined base constraints.

### Metaproperties

The metaproperties are unchanged in kind. The conditions are not monotone: adding a record can invalidate a distant record with the same core, and a fused record can be invalid although both of its inputs were valid. Validity remains undecidable, and merging still requires a full revalidation of the union. The empty knowledge is valid. The base knowledge's own declarations become records like any others; for example, `property_constructor is property_constructor ·· %h%` is stored as the record `⟨statement_subject ·· property_constructor, statement_property ·· property_constructor ·· %h%⟩`.

## Statements About Statements

Allowing records (or atoms) to be the subjects of statements was considered and rejected. It would break the bottom-up order of evaluation: queries for statements about statements would have to be resolved while the knowledge's own statements are still being enumerated. It invites regress (statements about statements about statements) and reopens every identity question this document just settled. The costs were severe enough during the discussion that reopening this door should start from its own design record listing the negatives.

Note that this limitation is not an artifact of the records model. None of the options considered here gives statements identity as subjects.

What remains available:

- The sanctioned reference to a statement is **its core as a value**: `⟨statement_subject ·· %a%, statement_property ·· %p%⟩`. The uniqueness condition guarantees it names at most one record.
- To treat a statement as an entity with its own accumulating knowledge, mint an atom for it — the established reification pattern of [Disallowing Composite Subjects](./Disallowing%20Composite%20Subjects.md).

## Caching, Derived Statements, And Theorems

The word "caching" appeared in two distinct senses and must be disentangled.

**Caching as speed** — an engine remembering computed results — is implementation, not model behaviour, and stays out of the model. Annotations may someday instruct the engine to cache, as [Open Node Definitions](./Open%20Node%20Definitions.md) lets annotations describe programs; the model itself remains silent. This is consistent with the philosophy of [Database-Level Versioning](./Database-Level%20Versioning.md): speed concerns do not get intrinsic models.

**Caching as storing foreign statements** — backing up a friend's knowledge to reason about both — is the subject of this document and is covered by records and the merge rules: imported records carry their origin as context.

Derived facts need no new mechanism:

- A derived fact about an **atom** is already storable today: assert it as an ordinary statement. The records model adds the option of recording the derivation, as a context member `derived_from ·· %T%` pointing at the theorem.
- A derived fact about a **composite** ("41 is a prime number") cannot be stored, because composites cannot be subjects. That is the accepted cost of the subject restriction; if such a fact must be stored, reify the value as an atom, as that document prescribes.

**Theorems** become ordinary entities whose derivations are recorded on the records they produce. One mechanism covers asserted, imported, measured, and derived statements. When inference eventually materialises `treeA is plant` from `treeA is tree` and a theorem, the derived record is distinguishable from an asserted one by construction, and the theorem it cites resolves uniquely. A proof assistant, if ever added, verifies theorem objects; the records it justifies cite cores that name exactly one record each.

## Consequences For The Other Surfaces

- **[Chapter 2](../public/2%20-%20Knowledge.md)** is rewritten around records and the projection: knowledge is a set of statement records; `a is p` is the surface reading of a core.
- **[Chapter 4](../public/4%20-%20Validation.md)** restates condition 3 as the extraction rule, adds the fourth condition, and extends "occurs" through record members. The base profile declares and pins the two core constructors.
- **[Chapter 6](../public/6%20-%20Across%20Knowledges.md)** defines the union as core-fusing, keeping the full-revalidation rule.
- **The text surface**: `%a% is %p%` becomes a construct form that compiles to the bare record `⟨statement_subject ·· %a%, statement_property ·· %p%⟩`; a record with context members prints in composite form. The rules of [Agent Text Is Ephemeral](./Agent%20Text%20Is%20Ephemeral.md) apply: a construct form is used only when it reproduces the object exactly, and both transformations stay total.
- **The file format**: a v1 statement, `atom:u128 object`, is exactly a bare record, so the old encoding is the degenerate case; records with context members need new encodings in a future version. Old readers should fail loudly on provenance-bearing files rather than drop the provenance silently.
- **The implementation**: an atom-to-records index preserves the current fast paths; statement counts and enumeration keep their meaning. These costs were explicitly deprioritised, and good implementations follow from the model, not the reverse.

## Verdict

Knowledge is a set of statement records: recognised, open composites whose core members name a subject atom and a property object, and whose remaining members are properties of the statement itself. The uniqueness condition — at most one record per core — is the fourth condition of knowledge validation; it keeps statements canonical, gives context one unambiguous location, and forces contradictory context into one object where the record's own constraints can reject it. Merging unions records and fuses equal cores; fusion is total, idempotent, and not a validity guarantee, so [Chapter 6](../public/6%20-%20Across%20Knowledges.md)'s full-revalidation rule stands.

The pair model is the degenerate case: a record with only its core members is exactly a pair, and the projection over records reproduces the pair model's property semantics verbatim. Nothing of the old reading is lost; what is added is the answer to the question this document started with — a statement now carries _why it is in the knowledge_, on the statement itself, validated with the statement as the subject.
