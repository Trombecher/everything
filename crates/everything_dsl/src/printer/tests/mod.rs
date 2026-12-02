use everything::{
    knowledge::Knowledge,
    model::{Atom, Composite, Construction, Object},
};

use crate::{alias::Aliases, parse_object, print_object};

mod knowledge;
mod nodes;
mod objects;
mod random;

fn round_trip(source: &str) -> String {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();

    let object = parse_object(source, &aliases, &knowledge, || Atom(0))
        .unwrap_or_else(|error| panic!("could not parse {source:?}: {error}"))
        .value;

    let text = print_object(&object, &aliases);

    let again = parse_object(&text, &aliases, &knowledge, || Atom(0))
        .unwrap_or_else(|error| panic!("could not parse the printed {text:?}: {error}"))
        .value;

    assert_eq!(object, again, "{source:?} printed as {text:?}");
    assert_eq!(
        text,
        print_object(&again, &aliases),
        "printing is not idempotent for {source:?}"
    );

    text
}

fn property(atom: Atom, value: Object) -> Object {
    Construction::new(atom.into(), value).into()
}

fn composite(mut values: Vec<Object>) -> Object {
    Object::Composite(Composite::from(values.as_mut_slice()))
}

fn unary(atom: Atom, value: Object) -> Object {
    composite(vec![property(atom, value)])
}

fn integer(value: i64) -> Object {
    Object::new_integer(value.into())
}
