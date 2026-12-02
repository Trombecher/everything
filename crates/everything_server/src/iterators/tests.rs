use everything::{
    compute::{LazyObject, LazySetItems},
    knowledge::Knowledge,
    model::{Composite, Object},
    num_bigint::BigInt,
};
use everything_dsl::Aliases;

use super::LazyIterators;

fn integer(value: i32) -> Object {
    Object::new_integer(BigInt::from(value))
}

fn iterator(values: Vec<Object>) -> LazySetItems {
    let set = Composite::from_set_items(&values);

    LazyObject::Eager(set.into())
        .into_set()
        .expect("a composite is a set")
        .into_items(&Knowledge::empty())
}

fn no_aliases() -> Aliases {
    Aliases::new()
}

fn aliases_with(name: &str, object: Object) -> Aliases {
    let mut aliases = Aliases::with_known_atoms();
    aliases
        .insert(name, object)
        .expect("the name is a valid alias");

    aliases
}

#[test]
fn pages_until_exhausted_and_then_deletes_the_iterator() {
    let mut iterators = LazyIterators::default();
    let token = iterators.insert(
        iterator(vec![integer(1), integer(2), integer(3)]),
        no_aliases(),
    );

    let first = iterators
        .next_page(token, 0, 2)
        .expect("the token is known");

    assert_eq!(first.objects, vec![integer(1), integer(2)]);
    assert!(!first.exhausted);

    let second = iterators
        .next_page(token, 0, 2)
        .expect("the token is known");

    assert_eq!(second.objects, vec![integer(3)]);
    assert!(second.exhausted);

    // The iterator was deleted when it got exhausted.
    assert!(iterators.next_page(token, 0, 2).is_none());
    assert!(!iterators.delete(token));
}

#[test]
fn skips_values_before_returning_a_page() {
    let mut iterators = LazyIterators::default();
    let token = iterators.insert(
        iterator(vec![integer(1), integer(2), integer(3)]),
        no_aliases(),
    );

    let page = iterators
        .next_page(token, 1, 1)
        .expect("the token is known");

    assert_eq!(page.objects, vec![integer(2)]);
    assert!(!page.exhausted);

    // Skipping past the end exhausts and deletes the iterator.
    let page = iterators
        .next_page(token, 10, 10)
        .expect("the token is known");

    assert!(page.objects.is_empty());
    assert!(page.exhausted);
    assert!(iterators.next_page(token, 0, 1).is_none());
}

#[test]
fn zero_limit_pages_do_not_consume_values() {
    let mut iterators = LazyIterators::default();
    let token = iterators.insert(iterator(vec![integer(1)]), no_aliases());

    let empty = iterators
        .next_page(token, 0, 0)
        .expect("the token is known");

    assert!(empty.objects.is_empty());
    assert!(!empty.exhausted);

    let page = iterators
        .next_page(token, 0, 1)
        .expect("the token is known");

    assert_eq!(page.objects, vec![integer(1)]);
    assert!(page.exhausted);
}

#[test]
fn deleting_an_iterator_makes_its_token_unknown() {
    let mut iterators = LazyIterators::default();
    let token = iterators.insert(iterator(vec![integer(1)]), no_aliases());

    assert!(iterators.delete(token));
    assert!(!iterators.delete(token));
    assert!(iterators.next_page(token, 0, 1).is_none());
}

#[test]
fn tokens_are_distinct() {
    let mut iterators = LazyIterators::default();
    let first = iterators.insert(iterator(vec![integer(1)]), no_aliases());
    let second = iterators.insert(iterator(vec![integer(2)]), no_aliases());

    assert_ne!(first, second);
    assert_eq!(
        iterators
            .next_page(second, 0, 1)
            .expect("the token is known")
            .objects,
        vec![integer(2)]
    );
}

#[test]
fn pages_carry_the_aliases_of_their_iterator() {
    let mut iterators = LazyIterators::default();
    let first_object = integer(1);
    let second_object = integer(2);
    let first = iterators.insert(
        iterator(vec![first_object.clone(), second_object.clone()]),
        aliases_with("first", first_object.clone()),
    );
    let second = iterators.insert(
        iterator(vec![second_object.clone()]),
        aliases_with("second", second_object.clone()),
    );

    // Every page of the first iterator carries its own aliases.
    let page = iterators
        .next_page(first, 0, 1)
        .expect("the token is known");

    assert_eq!(page.objects, vec![first_object.clone()]);
    assert_eq!(page.aliases.get("first"), Some(&first_object));
    assert_eq!(page.aliases.get("second"), None);

    // A page of the second iterator keeps its own aliases.
    let page = iterators
        .next_page(second, 0, 1)
        .expect("the token is known");

    assert_eq!(page.objects, vec![second_object.clone()]);
    assert_eq!(page.aliases.get("second"), Some(&second_object));
    assert_eq!(page.aliases.get("first"), None);

    // The aliases are still there on the exhausted page that deletes the
    // iterator.
    let page = iterators
        .next_page(first, 0, 1)
        .expect("the token is known");

    assert_eq!(page.objects, vec![second_object]);
    assert!(page.exhausted);
    assert_eq!(page.aliases.get("first"), Some(&first_object));
    assert_eq!(page.aliases.get("second"), None);
}
