use std::sync::LazyLock;

use imbl::OrdMap;
use num_bigint::BigInt;

use crate::{
    compute::RawNode,
    knowledge::{Knowledge, Properties},
    model::{Atom, Construction, Object},
};

mod named;
#[cfg(test)]
mod tests;

pub use named::BASE_WITH_NAMES;

/// Returns a constraint that accepts every subject and value.
fn accepts_everything() -> Object {
    // node_function ·· ⟨node_function ·· ⟨node_literal ·· true⟩⟩
    RawNode::function(RawNode::function(RawNode::literal(true))).into_object()
}

/// Returns a constraint that accepts every subject and requires the value to
/// be a valid node.
fn accepts_only_nodes() -> Object {
    // node_function ·· ⟨node_function ·· ⟨node_is_node ·· ⟨node_parameter ·· 0⟩⟩⟩
    RawNode::function(RawNode::function(RawNode::is_node(RawNode::parameter(0)))).into_object()
}

/// Returns the constraint for a canonical blob reference.
///
/// A blob reference is a composite with exactly one property: a
/// `blob_reference` construction whose value is a canonical list of the 32
/// bytes of the BLAKE3-256 blob id. Because the reference may only have one
/// property, the `blob_reference` property is unique. Host objects stay open
/// and associate with a blob through ordinary properties whose values are
/// these reference objects.
fn blob_reference_constraint() -> Object {
    // node_function ·· ⟨node_function ·· ⟨
    //     and(
    //         and(
    //             is_composite(node_parameter 1),
    //             equal(
    //                 set_count(properties_of(node_parameter 1)),
    //                 node_literal 1
    //             )
    //         ),
    //         and(
    //             is_canonical_list(node_parameter 0),
    //             and(
    //                 is_bytes(node_parameter 0),
    //                 equal(list_length(node_parameter 0), node_literal 32)
    //             )
    //         )
    //     )
    // ⟩⟩
    let subject_is_canonical_reference_object = RawNode::and(
        RawNode::is_composite(RawNode::parameter(1)),
        RawNode::equal(
            RawNode::set_count(RawNode::properties_of(RawNode::parameter(1))),
            RawNode::literal(BigInt::ONE),
        ),
    );
    let value_is_canonical_blob_id = RawNode::and(
        RawNode::is_canonical_list(RawNode::parameter(0)),
        RawNode::and(
            RawNode::is_bytes(RawNode::parameter(0)),
            RawNode::equal(
                RawNode::list_length(RawNode::parameter(0)),
                RawNode::literal(BigInt::from(32)),
            ),
        ),
    );

    RawNode::function(RawNode::function(RawNode::and(
        subject_is_canonical_reference_object,
        value_is_canonical_blob_id,
    )))
    .into_object()
}

/// Returns a constraint that accepts every subject and requires the value to
/// be text.
fn accepts_only_text() -> Object {
    // node_function ·· ⟨node_function ·· ⟨node_is_text ·· ⟨node_parameter ·· 0⟩⟩⟩
    RawNode::function(RawNode::function(RawNode::is_text(RawNode::parameter(0)))).into_object()
}

/// Returns a constraint that accepts every subject and requires the value to
/// be an atom.
fn accepts_only_atoms() -> Object {
    // node_function ·· ⟨node_function ·· ⟨node_is_atom ·· ⟨node_parameter ·· 0⟩⟩⟩
    RawNode::function(RawNode::function(RawNode::is_atom(RawNode::parameter(0)))).into_object()
}

/// Returns the value expression `is_integer(%v%)`.
fn is_integer_value() -> RawNode {
    RawNode::is_integer(RawNode::parameter(0))
}

/// Returns the value expression `%v%` is an integer and `%v% >= 0`.
fn non_negative_integer_value() -> RawNode {
    RawNode::and(
        is_integer_value(),
        RawNode::not(RawNode::less(
            RawNode::parameter(0),
            RawNode::literal(BigInt::ZERO),
        )),
    )
}

/// Returns the value expression `%v%` is an integer and `%v% <= 0`.
fn non_positive_integer_value() -> RawNode {
    RawNode::and(
        is_integer_value(),
        RawNode::not(RawNode::less(
            RawNode::literal(BigInt::ZERO),
            RawNode::parameter(0),
        )),
    )
}

/// Returns the value expression `%v%` is a non-zero integer.
fn non_zero_integer_value() -> RawNode {
    RawNode::and(
        is_integer_value(),
        RawNode::not(RawNode::equal(
            RawNode::parameter(0),
            RawNode::literal(BigInt::ZERO),
        )),
    )
}

/// Returns the value expression `%v%` is an integer greater than one.
fn denominator_value() -> RawNode {
    RawNode::and(
        is_integer_value(),
        RawNode::less(RawNode::literal(BigInt::ONE), RawNode::parameter(0)),
    )
}

/// Returns the value expression `%v%` is a non-negative integer that fits into
/// an unsigned 32-bit integer.
fn depth_value() -> RawNode {
    RawNode::and(
        is_integer_value(),
        RawNode::and(
            RawNode::not(RawNode::less(
                RawNode::parameter(0),
                RawNode::literal(BigInt::ZERO),
            )),
            RawNode::less(
                RawNode::parameter(0),
                RawNode::literal(BigInt::from(u64::from(u32::MAX) + 1)),
            ),
        ),
    )
}

/// Returns the constraint for `code_point` properties.
///
/// Characters are closed: the subject must be a canonical character composite.
/// `is_character` already guarantees a valid Unicode scalar code point, and
/// validation checks that the property belongs to the subject before applying
/// the constraint.
fn code_point_constraint() -> Object {
    RawNode::function(RawNode::function(RawNode::is_character(
        RawNode::parameter(1),
    )))
    .into_object()
}

/// Declares `atom` to be a property constructor with the given `constraint`.
fn declare_property_constructor(
    base: &mut OrdMap<Atom, Properties>,
    atom: Atom,
    constraint: Object,
) {
    base.insert(
        atom,
        Properties::from([Construction::new(Atom::PROPERTY_CONSTRUCTOR.into(), constraint).into()]),
    );
}

/// Returns a constraint for `for_property_constructor` that requires exactly one
/// such property on the subject and restricts its value with `value_constraint`.
///
/// The uniqueness check is open: it places no other demands on the subject.
fn property_constraint_with_value(
    for_property_constructor: Atom,
    value_constraint: impl Into<RawNode>,
) -> Object {
    // construction_values (subject, for_property_constructor)
    let construction_values = RawNode::query_construction_values(
        RawNode::parameter(1),
        RawNode::literal(for_property_constructor),
    );

    // |construction_values| == 1
    let unique = RawNode::equal(
        RawNode::set_count(construction_values),
        RawNode::literal(BigInt::ONE),
    );

    RawNode::function(RawNode::function(RawNode::and(unique, value_constraint))).into_object()
}

/// Returns the constraint for declarations of a property constructor.
///
/// The constraint checks that the subject has exactly one property that is a
/// construction with `for_property_constructor` as its constructor. Applied to
/// the subject of a declaration, this rejects a second, different constraint.
/// It also requires the declared value, which is the constraint function
/// itself, to be a node.
fn property_constraint(for_property_constructor: Atom) -> Object {
    // The value is the constraint function of the declaration. It has to be a
    // node so that it can be evaluated when the declaration is applied.
    let value_is_node = RawNode::is_node(RawNode::parameter(0));

    property_constraint_with_value(for_property_constructor, value_is_node)
}

/// Returns the constraint for a bit slot property constructor.
///
/// The constraint accepts every subject but requires the subject to have
/// exactly one property with `for_property_constructor` as its constructor. The
/// value of that property must be either `bit_on` or `bit_off`.
fn bit_slot_constraint(for_property_constructor: Atom) -> Object {
    let value_is_bit = RawNode::or(
        RawNode::equal(RawNode::parameter(0), RawNode::literal(Atom::BIT_ON)),
        RawNode::equal(RawNode::parameter(0), RawNode::literal(Atom::BIT_OFF)),
    );

    property_constraint_with_value(for_property_constructor, value_is_bit)
}

pub static BASE: LazyLock<Knowledge> = LazyLock::new(|| {
    let mut base = OrdMap::new();

    // --- Absolute base of Everything ---

    declare_property_constructor(
        &mut base,
        Atom::NON_CONSTRUCTED_PROPERTY,
        property_constraint(Atom::NON_CONSTRUCTED_PROPERTY),
    );
    declare_property_constructor(
        &mut base,
        Atom::PROPERTY_CONSTRUCTOR,
        property_constraint(Atom::PROPERTY_CONSTRUCTOR),
    );

    // --- Statements for the computation system to work ---

    // These constructors still accept every value. Generic lists and the open
    // set model place no restriction on their values, and `node_literal`
    // accepts arbitrary data.
    let any_value = accepts_everything();

    for atom in [
        // Pairs
        Atom::ATOM,
        Atom::VALUE,
        // Lists
        Atom::LIST_ITEM,
        Atom::LIST_TAIL,
        // Sets
        Atom::CONTAINS,
        // `node_literal` accepts arbitrary data.
        Atom::NODE_LITERAL,
    ] {
        declare_property_constructor(&mut base, atom, any_value.clone());
    }

    // Function closures remember the atom that defined them. The property may
    // occur on any subject, but its value must be an atom.
    declare_property_constructor(&mut base, Atom::FUNCTION_ORIGIN, accepts_only_atoms());

    // A blob reference object is a composite with exactly one property. Its
    // `blob_reference` property holds the canonical list of the 32 BLAKE3-256
    // id bytes. The id bytes are interpreted when they are used.
    declare_property_constructor(&mut base, Atom::BLOB_REFERENCE, blob_reference_constraint());

    // Integers have a non-negative successor value and a non-positive
    // predecessor value.
    for (atom, constraint) in [
        (Atom::SUCCESSOR_OF, non_negative_integer_value()),
        (Atom::PREDECESSOR_OF, non_positive_integer_value()),
    ] {
        declare_property_constructor(
            &mut base,
            atom,
            property_constraint_with_value(atom, constraint),
        );
    }

    // A character is a canonical character composite with a Unicode scalar
    // value as its code point. Characters are closed: no other subject may
    // carry a `code_point` property.
    declare_property_constructor(&mut base, Atom::CODE_POINT, code_point_constraint());

    // Fractions are normalized: the numerator is non-zero and the denominator
    // is greater than one.
    for (atom, constraint) in [
        (Atom::NUMERATOR, non_zero_integer_value()),
        (Atom::DENOMINATOR, denominator_value()),
    ] {
        declare_property_constructor(
            &mut base,
            atom,
            property_constraint_with_value(atom, constraint),
        );
    }

    // Function and parameter references use non-negative 32-bit depths.
    for atom in [Atom::NODE_PARAMETER, Atom::NODE_FUNCTION_SELF] {
        declare_property_constructor(
            &mut base,
            atom,
            property_constraint_with_value(atom, depth_value()),
        );
    }

    // Bit slots accept any subject, but a bit slot may occur at most once and
    // its value must be either `bit_on` or `bit_off`.
    for atom in [
        Atom::BIT_SLOT_0,
        Atom::BIT_SLOT_1,
        Atom::BIT_SLOT_2,
        Atom::BIT_SLOT_3,
        Atom::BIT_SLOT_4,
        Atom::BIT_SLOT_5,
        Atom::BIT_SLOT_6,
        Atom::BIT_SLOT_7,
    ] {
        declare_property_constructor(&mut base, atom, bit_slot_constraint(atom));
    }

    // Every other node property takes a child node. Their values must be
    // well-formed nodes in the current knowledge.
    let node_value = accepts_only_nodes();

    for atom in [
        Atom::NODE_FUNCTION,
        Atom::NODE_AND_FIRST,
        Atom::NODE_AND_SECOND,
        Atom::NODE_SET_COUNT,
        Atom::NODE_LIST_LENGTH,
        Atom::NODE_PROPERTIES_OF,
        Atom::NODE_COMPOSITE_FROM_SET,
        Atom::NODE_HAS_A_SET_ITEM,
        Atom::NODE_HAS_PROPERTY_SUBJECT,
        Atom::NODE_HAS_PROPERTY_PROPERTY,
        Atom::NODE_EQUAL_FIRST,
        Atom::NODE_EQUAL_SECOND,
        Atom::NODE_OR_FIRST,
        Atom::NODE_OR_SECOND,
        Atom::NODE_XOR_FIRST,
        Atom::NODE_XOR_SECOND,
        Atom::NODE_NOT,
        Atom::NODE_ADD_FIRST,
        Atom::NODE_ADD_SECOND,
        Atom::NODE_SET_UNION_FIRST,
        Atom::NODE_SET_UNION_SECOND,
        Atom::NODE_SET_INTERSECTION_FIRST,
        Atom::NODE_SET_INTERSECTION_SECOND,
        Atom::NODE_SET_DIFFERENCE_FIRST,
        Atom::NODE_SET_DIFFERENCE_SECOND,
        Atom::NODE_SET_MAP_SET,
        Atom::NODE_SET_MAP_MAPPER,
        Atom::NODE_SET_EVERY_SET,
        Atom::NODE_SET_EVERY_PREDICATE,
        Atom::NODE_SET_ANY_SET,
        Atom::NODE_SET_ANY_PREDICATE,
        Atom::NODE_SET_FILTER_SET,
        Atom::NODE_SET_FILTER_FILTER,
        Atom::NODE_LESS_FIRST,
        Atom::NODE_LESS_SECOND,
        Atom::NODE_IF_CONDITION,
        Atom::NODE_IF_THEN,
        Atom::NODE_IF_ELSE,
        Atom::NODE_SET_UNWRAP_SET,
        Atom::NODE_MULTIPLY_FIRST,
        Atom::NODE_MULTIPLY_SECOND,
        Atom::NODE_CALL_CALLEE,
        Atom::NODE_CALL_WITH,
        Atom::NODE_CONSTRUCTION_VALUES_OBJECT,
        Atom::NODE_CONSTRUCTION_VALUES_PROPERTY_CONSTRUCTOR,
        Atom::NODE_ATOMS_WITH_PROPERTY,
        Atom::NODE_SET_CONTAINS_ELEMENT,
        Atom::NODE_SET_CONTAINS_SET,
        Atom::NODE_IS_ATOM,
        Atom::NODE_IS_CONSTRUCTION,
        Atom::NODE_IS_COMPOSITE,
        Atom::NODE_IS_INTEGER,
        Atom::NODE_IS_CHARACTER,
        Atom::NODE_IS_TEXT,
        Atom::NODE_IS_BYTE,
        Atom::NODE_IS_BYTES,
        Atom::NODE_IS_CANONICAL_LIST,
        Atom::NODE_IS_NODE,
        Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
        Atom::NODE_NEW_CONSTRUCTION_VALUE,
        Atom::NODE_NEW_SET_ITEM,
        Atom::NODE_NEW_COMPOSITE_PROPERTY,
        Atom::NODE_CONSTRUCTOR_OF_CONSTRUCTION,
        Atom::NODE_VALUE_OF_CONSTRUCTION,
        Atom::NODE_SET_FOLD_SET,
        Atom::NODE_SET_FOLD_FOLDER,
        Atom::NODE_SET_FOLD_INITIAL,
        Atom::NODE_QUERY_CONSTRUCTIONS,
        Atom::NODE_ATOMS_WITH_CONSTRUCTOR,
    ] {
        declare_property_constructor(&mut base, atom, node_value.clone());
    }

    Knowledge { map: base }
});
