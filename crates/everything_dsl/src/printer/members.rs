//! Accessing composite members and construction properties.

use everything::model::{Atom, Composite, CompositeApi, Construction, Object};

#[derive(Clone, Copy)]
pub(super) enum Member<'a> {
    Object(&'a Object),
    Construction(&'a Construction),
}

impl<'a> Member<'a> {
    fn as_construction(self) -> Option<&'a Construction> {
        match self {
            Self::Object(Object::Construction(construction)) | Self::Construction(construction) => {
                Some(construction)
            }
            Self::Object(_) => None,
        }
    }
}

pub(super) fn members(object: &Object) -> Option<Vec<Member<'_>>> {
    match object {
        Object::Composite(Composite::Any(any)) => {
            Some(any.as_slice().iter().map(Member::Object).collect())
        }
        Object::Composite(Composite::OneConstruction(one)) => {
            Some(vec![Member::Construction(one.construction())])
        }
        _ => None,
    }
}

pub(super) fn collect_props<'a>(
    members: &[Member<'a>],
    expected: &[Atom],
) -> Option<Vec<&'a Object>> {
    let mut constructions = Vec::with_capacity(members.len());

    for member in members {
        let construction = member.as_construction()?;
        let Object::Atom(atom) = construction.constructor.as_ref() else {
            return None;
        };

        constructions.push((*atom, construction.value.as_ref()));
    }

    if constructions.len() != expected.len() {
        return None;
    }

    let mut values = Vec::with_capacity(expected.len());

    for atom in expected {
        let index = constructions
            .iter()
            .position(|(candidate, _)| candidate == atom)?;

        values.push(constructions.remove(index).1);
    }

    if constructions.is_empty() {
        Some(values)
    } else {
        None
    }
}

pub(super) fn collect_repeated<'a>(members: &[Member<'a>], atom: Atom) -> Option<Vec<&'a Object>> {
    if members.is_empty() {
        return None;
    }

    let mut values = Vec::with_capacity(members.len());

    for member in members {
        let construction = member.as_construction()?;
        let Object::Atom(candidate) = construction.constructor.as_ref() else {
            return None;
        };

        if *candidate != atom {
            return None;
        }

        values.push(construction.value.as_ref());
    }

    Some(values)
}

pub(super) fn depth_of(object: &Object) -> Option<u32> {
    let integer = object.integer()?;

    u32::try_from(integer).ok()
}

pub(super) fn text_of(object: &Object) -> Option<&str> {
    match object {
        Object::Composite(Composite::Text(text)) => Some(text.as_str()),
        Object::Composite(composite) if composite.size() == 0 => Some(""),
        _ => None,
    }
}

pub(super) fn is_contains(construction: &Construction) -> bool {
    matches!(
        construction.constructor.as_ref(),
        Object::Atom(Atom::CONTAINS)
    )
}
