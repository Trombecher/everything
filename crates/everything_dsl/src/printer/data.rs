//! Writing data objects as text.

use std::fmt::Write as _;

use everything::model::{Atom, Composite, CompositeApi, Object};

use super::{
    PREC_BINDER, PREC_CONSTRUCTION, Printer,
    list::{is_list, list_item_tail},
    members::is_contains,
};

impl Printer<'_> {
    pub(super) fn write_data(&mut self, object: &Object, minimum: u8) {
        match object {
            Object::Atom(atom) => self.write_atom(*atom),
            Object::Construction(construction) => {
                let parenthesize = PREC_CONSTRUCTION < minimum;

                if parenthesize {
                    self.out.push('(');
                }

                self.write(&construction.constructor, PREC_CONSTRUCTION + 1);
                self.out.push_str(" ·· ");
                self.write(&construction.value, PREC_CONSTRUCTION);

                if parenthesize {
                    self.out.push(')');
                }
            }
            Object::Composite(composite) => self.write_composite(composite),
        }
    }

    fn write_atom(&mut self, atom: Atom) {
        self.out.push('@');
        self.out.push_str(&atom.0.to_string());
    }

    fn write_composite(&mut self, composite: &Composite) {
        match composite {
            Composite::Integer(integer) => {
                self.out
                    .push_str(&integer.representing.get_as_ref().to_string());
            }
            Composite::Character(character) => self.write_character(character.representing),
            Composite::Byte(byte) => self.write_byte(byte.0),
            Composite::Bytes(bytes) => self.write_bytes(bytes.as_slice()),
            Composite::Text(text) => self.write_text(text.as_str()),
            Composite::OneConstruction(one) => {
                let construction = one.construction();

                if is_contains(construction) {
                    self.out.push('{');
                    self.write(&construction.value, PREC_BINDER);
                    self.out.push('}');
                } else {
                    self.out.push('⟨');
                    self.write(&construction.constructor, PREC_CONSTRUCTION + 1);
                    self.out.push_str(" ·· ");
                    self.write(&construction.value, PREC_CONSTRUCTION);
                    self.out.push('⟩');
                }
            }
            Composite::Any(any) => {
                if is_list(any.as_slice()) {
                    self.write_list(any.as_slice());
                } else {
                    self.out.push('⟨');
                    self.write_composite_members(any.as_slice().iter());
                    self.out.push('⟩');
                }
            }
            Composite::Set(set) => {
                if set.rest().is_empty() {
                    if set.items().is_empty() {
                        self.out.push_str("⟨⟩");
                    } else {
                        self.out.push('{');
                        self.write_composite_members(set.items().iter());
                        self.out.push('}');
                    }
                } else {
                    let members: Vec<Object> = set.clone().into_iter().collect();

                    self.out.push('⟨');
                    self.write_composite_members(members.iter());
                    self.out.push('⟩');
                }
            }
        }
    }

    fn write_composite_members<'b>(&mut self, members: impl IntoIterator<Item = &'b Object>) {
        let mut first = true;

        for member in members {
            if first {
                first = false;
            } else {
                self.out.push_str(", ");
            }

            self.write(member, PREC_BINDER);
        }
    }

    fn write_list(&mut self, members: &[Object]) {
        self.out.push('[');
        self.write_list_elements(members, true);
        self.out.push(']');
    }

    fn write_list_elements(&mut self, members: &[Object], first: bool) {
        let (item, tail) = list_item_tail(members).expect("the list shape was checked");

        if !first {
            self.out.push_str(", ");
        }

        self.write(item, PREC_BINDER);
        self.write_list_tail(tail);
    }

    fn write_list_tail(&mut self, tail: &Object) {
        match tail {
            Object::Composite(Composite::Any(any)) => {
                self.write_list_elements(any.as_slice(), false);
            }
            Object::Composite(Composite::Bytes(bytes)) => {
                for byte in bytes.as_slice() {
                    self.out.push_str(", ");
                    self.write_byte(*byte);
                }
            }
            Object::Composite(Composite::Text(text)) => {
                for character in text.as_str().chars() {
                    self.out.push_str(", ");
                    self.write_character(character);
                }
            }
            Object::Composite(composite) if composite.size() == 0 => {}
            _ => unreachable!("the list shape was checked"),
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        self.out.push('[');

        for (index, byte) in bytes.iter().enumerate() {
            if index > 0 {
                self.out.push_str(", ");
            }

            self.write_byte(*byte);
        }

        self.out.push(']');
    }

    fn write_byte(&mut self, byte: u8) {
        let _ = write!(self.out, "0x{byte:02X}");
    }

    fn write_text(&mut self, text: &str) {
        self.out.push('"');

        for character in text.chars() {
            match character {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                '\n' => self.out.push_str("\\n"),
                '\r' => self.out.push_str("\\r"),
                '\t' => self.out.push_str("\\t"),
                character if character.is_control() => {
                    self.out.push_str("\\u{");
                    let _ = write!(self.out, "{:x}", u32::from(character));
                    self.out.push('}');
                }
                character => self.out.push(character),
            }
        }

        self.out.push('"');
    }

    fn write_character(&mut self, character: char) {
        self.out.push('\'');

        match character {
            '\'' => self.out.push_str("\\u{27}"),
            '\\' => self.out.push_str("\\\\"),
            '\n' => self.out.push_str("\\n"),
            '\r' => self.out.push_str("\\r"),
            '\t' => self.out.push_str("\\t"),
            '"' => self.out.push_str("\\\""),
            character if character.is_control() => {
                self.out.push_str("\\u{");
                let _ = write!(self.out, "{:x}", u32::from(character));
                self.out.push('}');
            }
            character => self.out.push(character),
        }

        self.out.push('\'');
    }
}
