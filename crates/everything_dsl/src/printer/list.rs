//! Recognition of built and stored list shapes.

use everything::model::{Atom, Composite, CompositeApi, Construction, Object};

use super::{
    form::Form,
    members::{collect_props, members},
    recognize::node_form,
};

fn is_literal_of(object: &Object, atom: Atom) -> bool {
    let Some(members) = members(object) else {
        return false;
    };

    let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) else {
        return false;
    };

    values[0] == &Object::Atom(atom)
}

fn is_literal_empty(object: &Object) -> bool {
    let Some(members) = members(object) else {
        return false;
    };

    let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) else {
        return false;
    };

    matches!(values[0], Object::Composite(composite) if composite.size() == 0)
}

/// Recognizes a built list (`§7.3.1`) among the members of a new composite.
///
/// The members are the values of `node_new_composite_property`. Returns the
/// flat list of elements if the members form a built list.
pub(super) fn as_built_list<'a>(items: &[&'a Object]) -> Option<Vec<&'a Object>> {
    let [first, second] = items else {
        return None;
    };

    let (first_is_tail, first_value) = new_construction_role(first)?;
    let (second_is_tail, second_value) = new_construction_role(second)?;

    let (item, tail) = match (first_is_tail, second_is_tail) {
        (false, true) => (first_value, second_value),
        (true, false) => (second_value, first_value),
        _ => return None,
    };

    let mut result = vec![item];

    if is_literal_empty(tail) {
        return Some(result);
    }

    match node_form(tail)? {
        Form::BuildList(tail_items) => {
            result.extend(tail_items);
            Some(result)
        }
        _ => None,
    }
}

/// Returns the list role and value of a new-construction object whose
/// constructor is a literal `list_item` or `list_tail`.
fn new_construction_role(object: &Object) -> Option<(bool, &Object)> {
    let members = members(object)?;

    let values = collect_props(
        &members,
        &[
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            Atom::NODE_NEW_CONSTRUCTION_VALUE,
        ],
    )?;

    if is_literal_of(values[0], Atom::LIST_ITEM) {
        Some((false, values[1]))
    } else if is_literal_of(values[0], Atom::LIST_TAIL) {
        Some((true, values[1]))
    } else {
        None
    }
}

pub(super) fn is_list(members: &[Object]) -> bool {
    list_item_tail(members).is_some_and(|(_, tail)| is_list_tail(tail))
}

fn is_list_tail(object: &Object) -> bool {
    match object {
        Object::Composite(Composite::Any(any)) => is_list(any.as_slice()),
        Object::Composite(Composite::Bytes(_) | Composite::Text(_)) => true,
        Object::Composite(composite) => composite.size() == 0,
        _ => false,
    }
}

pub(super) fn list_item_tail(members: &[Object]) -> Option<(&Object, &Object)> {
    if members.len() != 2 {
        return None;
    }

    let mut item = None;
    let mut tail = None;

    for member in members {
        let Object::Construction(Construction { constructor, value }) = member else {
            return None;
        };

        match constructor.as_ref() {
            Object::Atom(Atom::LIST_ITEM) if item.is_none() => item = Some(value.as_ref()),
            Object::Atom(Atom::LIST_TAIL) if tail.is_none() => tail = Some(value.as_ref()),
            _ => return None,
        }
    }

    Some((item?, tail?))
}
