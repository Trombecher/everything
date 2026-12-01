//! Recognition of node objects as forms.

use everything::{
    compute::Node,
    knowledge::Knowledge,
    model::{Atom, Object},
};

use crate::construct::{MULTI, UNARY, is_valid_binding_name};

use super::{
    form::{Form, INFIX_PROPERTIES},
    list::as_built_list,
    members::{collect_props, collect_repeated, depth_of, members, text_of},
};

/// Recognizes `object` as exactly the object a construct form compiles to.
///
/// Every node-slot child must itself be recognized as a node. An atom is never
/// recognized as a node, because that would need the knowledge and the back
/// transformation has no context.
#[allow(clippy::too_many_lines)]
pub(super) fn node_form(object: &Object) -> Option<Form<'_>> {
    let members = members(object)?;

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION])
        && node(values[0])
    {
        return Some(Form::Function {
            name: None,
            body: values[0],
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION, Atom::PARAMETER_NAME]) {
        let name = text_of(values[1]).filter(|name| is_valid_binding_name(name))?;

        if !node(values[0]) {
            return None;
        }

        return Some(Form::Function {
            name: Some(name),
            body: values[0],
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_PARAMETER]) {
        return Some(Form::Parameter(depth_of(values[0])?));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_FUNCTION_SELF]) {
        return Some(Form::FunctionSelf(depth_of(values[0])?));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_LITERAL]) {
        return Some(Form::Literal(values[0]));
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_CALL_CALLEE, Atom::NODE_CALL_WITH]) {
        if !node(values[0]) || !node(values[1]) {
            return None;
        }

        return Some(match node_form(values[0]) {
            Some(Form::Function { name, body }) => Form::Let {
                name,
                value: values[1],
                body,
            },
            _ => Form::Call {
                callee: values[0],
                with: values[1],
            },
        });
    }

    if let Some(values) = collect_props(&members, &[Atom::NODE_NOT])
        && node(values[0])
    {
        return Some(Form::Not(values[0]));
    }

    for &(infix, first, second) in INFIX_PROPERTIES {
        if let Some(values) = collect_props(&members, &[first, second])
            && node(values[0])
            && node(values[1])
        {
            return Some(Form::Infix {
                infix,
                first: values[0],
                second: values[1],
            });
        }
    }

    if let Some(values) = collect_props(
        &members,
        &[
            Atom::NODE_IF_CONDITION,
            Atom::NODE_IF_THEN,
            Atom::NODE_IF_ELSE,
        ],
    ) && node(values[0])
        && node(values[1])
        && node(values[2])
    {
        return Some(Form::If {
            condition: values[0],
            then: values[1],
            otherwise: values[2],
        });
    }

    for construct in MULTI {
        let properties = construct
            .children
            .iter()
            .map(|child| child.property)
            .collect::<Vec<_>>();

        if let Some(values) = collect_props(&members, &properties) {
            if values.iter().all(|value| node(value)) {
                return Some(Form::Multi { construct, values });
            }

            return None;
        }
    }

    for construct in UNARY {
        if let Some(values) = collect_props(&members, &[construct.property]) {
            if node(values[0]) {
                return Some(Form::Unary {
                    construct,
                    value: values[0],
                });
            }

            return None;
        }
    }

    if let Some(values) = collect_repeated(&members, Atom::NODE_NEW_SET_ITEM) {
        if !values.iter().all(|value| node(value)) {
            return None;
        }

        return Some(Form::BuildSet(values));
    }

    if let Some(values) = collect_repeated(&members, Atom::NODE_NEW_COMPOSITE_PROPERTY) {
        if !values.iter().all(|value| node(value)) {
            return None;
        }

        if let Some(items) = as_built_list(&values) {
            return Some(Form::BuildList(items));
        }

        return Some(Form::BuildComposite(values));
    }

    if let Some(values) = collect_props(
        &members,
        &[
            Atom::NODE_NEW_CONSTRUCTION_CONSTRUCTOR,
            Atom::NODE_NEW_CONSTRUCTION_VALUE,
        ],
    ) && node(values[0])
        && node(values[1])
    {
        return Some(Form::BuildConstruction {
            constructor: values[0],
            value: values[1],
        });
    }

    None
}

/// Returns `true` iff `object` is a node without consulting any knowledge.
///
/// The back transformation has no context, so it uses the empty knowledge: an
/// atom is therefore never a node, while a composite is a node exactly when it
/// matches a node kind and its required children are nodes. Annotations are
/// allowed, because node definitions are open.
fn node(object: &Object) -> bool {
    Node::new(object, &Knowledge::empty()).is_ok()
}
