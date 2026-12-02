use everything::{
    knowledge::Knowledge,
    model::{Atom, Composite, Construction, Object},
    num_bigint::BigInt,
};

use crate::alias::Aliases;

mod data;
mod definitions;
mod errors;
mod expressions;
mod knowledge;

fn empty() -> (Aliases, Knowledge) {
    (Aliases::with_known_atoms(), Knowledge::empty())
}

fn object(source: &str) -> Object {
    let (aliases, knowledge) = empty();
    crate::parse_object(source, &aliases, &knowledge, || Atom(0))
        .expect(source)
        .value
}

fn parse_error(source: &str) -> crate::Error {
    let (aliases, knowledge) = empty();
    crate::parse_object(source, &aliases, &knowledge, || Atom(0)).expect_err(source)
}

fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

fn composite(mut values: Vec<Object>) -> Object {
    Object::Composite(Composite::from(values.as_mut_slice()))
}

fn integer(value: i64) -> Object {
    Object::new_integer(BigInt::from(value))
}

fn text(value: &str) -> Object {
    Object::Composite(Composite::from(value))
}

fn unary(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

fn literal(value: Object) -> Object {
    unary(Atom::NODE_LITERAL, value)
}

fn parameter(depth: u32) -> Object {
    unary(Atom::NODE_PARAMETER, integer(i64::from(depth)))
}

fn function(body: Object, name: Option<&str>) -> Object {
    let mut members = vec![property(Atom::NODE_FUNCTION, body)];

    if let Some(name) = name {
        members.push(property(Atom::PARAMETER_NAME, text(name)));
    }

    composite(members)
}
