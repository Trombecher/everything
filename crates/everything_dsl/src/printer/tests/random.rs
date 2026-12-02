use everything::{
    knowledge::Knowledge,
    model::{Atom, Composite, Construction, Object},
};

use crate::{alias::Aliases, parse_node, parse_object, print_object};

use super::{composite, integer, property};

/// A tiny deterministic pseudo-random generator for the round-trip corpus.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, limit: usize) -> usize {
        if limit == 0 {
            0
        } else {
            usize::try_from(self.next() % u64::try_from(limit).unwrap()).unwrap()
        }
    }
}

fn random_object(rng: &mut Rng, depth: u32) -> Object {
    let choice = if depth == 0 {
        rng.below(5)
    } else {
        rng.below(9)
    };

    match choice {
        0 => Object::Atom(everything::model::Atom(u128::from(rng.next()))),
        1 => integer(i64::try_from(rng.below(2_000_000)).unwrap() - 1_000_000),
        2 => {
            let characters = [
                'a', 'Z', '0', ' ', '"', '\\', '\n', '\t', '\u{7f}', 'é', '😀',
            ];
            let length = rng.below(5);
            let text: String = (0..length)
                .map(|_| characters[rng.below(characters.len())])
                .collect();
            Object::Composite(Composite::from(text.as_str()))
        }
        3 => {
            let characters = ['a', '\'', '"', '\\', '\n', '\u{7f}', 'é'];
            let character = characters[rng.below(characters.len())];
            Object::Composite(Composite::Character(
                everything::model::CharacterComposite {
                    representing: character,
                },
            ))
        }
        4 => Object::Composite(Composite::Byte(everything::model::ByteComposite(
            u8::try_from(rng.below(256)).unwrap(),
        ))),
        5 => Object::Construction(Construction::new(
            random_object(rng, depth - 1),
            random_object(rng, depth - 1),
        )),
        6 => {
            let length = rng.below(4);
            let members: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();
            composite(members)
        }
        7 => {
            let length = rng.below(4);
            let items: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();
            Object::Composite(Composite::from_set_items(&items))
        }
        _ => {
            let length = rng.below(4);
            let items: Vec<Object> = (0..length).map(|_| random_object(rng, depth - 1)).collect();

            let mut list = Object::Composite(Composite::empty());
            for item in items.into_iter().rev() {
                list = composite(vec![
                    property(Atom::LIST_ITEM, item),
                    property(Atom::LIST_TAIL, list),
                ]);
            }
            list
        }
    }
}

#[test]
fn round_trips_random_objects() {
    let aliases = Aliases::new();
    let knowledge = Knowledge::empty();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);

    for _ in 0..1000 {
        let object = random_object(&mut rng, 4);
        let text = print_object(&object, &aliases);
        let reparsed = parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"))
            .value;

        assert_eq!(object, reparsed, "printed as {text:?}");
        assert_eq!(text, print_object(&reparsed, &aliases), "not canonical");
    }
}

fn random_node(rng: &mut Rng, depth: u32) -> everything::compute::Node {
    use everything::compute::Node;

    let choice = if depth == 0 {
        rng.below(4)
    } else {
        rng.below(14)
    };

    match choice {
        0 => Node::Literal(random_object(rng, 1)),
        1 => Node::Parameter {
            depth: u32::try_from(rng.below(3)).unwrap(),
        },
        2 => Node::FunctionSelf {
            depth: u32::try_from(rng.below(3)).unwrap(),
        },
        3 => Node::Literal(random_object(rng, 2)),
        4 => Node::Add {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        5 => Node::Multiply {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        6 => Node::Not(random_node(rng, depth - 1).into()),
        7 => Node::Equal {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        8 => Node::And {
            first: random_node(rng, depth - 1).into(),
            second: random_node(rng, depth - 1).into(),
        },
        9 => Node::If {
            condition: random_node(rng, depth - 1).into(),
            then: random_node(rng, depth - 1).into(),
            otherwise: random_node(rng, depth - 1).into(),
        },
        10 => Node::Call {
            callee: random_node(rng, depth - 1).into(),
            with: random_node(rng, depth - 1).into(),
        },
        11 => Node::function(random_node(rng, depth - 1)),
        12 => {
            let length = 1 + rng.below(3);
            Node::NewSet {
                items: (0..length)
                    .map(|_| random_node(rng, depth - 1).into())
                    .collect(),
            }
        }
        13 => Node::NewConstruction {
            constructor: random_node(rng, depth - 1).into(),
            value: random_node(rng, depth - 1).into(),
        },
        _ => unreachable!(),
    }
}

#[test]
fn round_trips_random_nodes() {
    let aliases = Aliases::with_known_atoms();
    let knowledge = Knowledge::empty();
    let mut rng = Rng(0xDEAD_BEEF_CAFE_F00D);

    for _ in 0..500 {
        let node = random_node(&mut rng, 5);
        let object = node.into_object();

        let text = print_object(&object, &aliases);
        let reparsed = parse_object(&text, &aliases, &knowledge, || Atom(0))
            .unwrap_or_else(|error| panic!("printed {text:?}, which does not compile: {error}"))
            .value;

        assert_eq!(object, reparsed, "printed as {text:?}");

        let node = parse_node(&text, &aliases, &knowledge, || Atom(0))
            .unwrap_or_else(|error| panic!("printed {text:?}, which is not a node: {error}"))
            .value;

        assert_eq!(object, node.into_object(), "printed as {text:?}");
    }
}
