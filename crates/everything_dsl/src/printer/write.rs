//! Writing node forms as text.

use everything::{knowledge::Statement, model::Object};

use crate::{construct::is_valid_binding_name, knowledge::ChangeKind};

use super::{
    Binding, PREC_BINDER, PREC_CALL, PREC_CONSTRUCTION, PREC_NOT, PREC_PRIMARY, Printer,
    form::Form, recognize::node_form,
};

impl Printer<'_> {
    pub(super) fn write_statement(&mut self, kind: ChangeKind, statement: &Statement) {
        self.out.push_str(kind.keyword());
        self.out.push(' ');
        self.write(&statement.atom.into(), 0);
        self.out.push_str(" is ");
        self.write(&statement.object, 0);
    }

    pub(super) fn write(&mut self, object: &Object, minimum: u8) {
        if let Some(name) = self.by_object.get(object) {
            self.out.push_str(name);
            return;
        }

        if let Some(form) = node_form(object) {
            let precedence = form.precedence();
            let parenthesize = precedence < minimum;

            if parenthesize {
                self.out.push('(');
            }

            self.write_form(&form);

            if parenthesize {
                self.out.push(')');
            }

            return;
        }

        self.write_data(object, minimum);
    }

    #[allow(clippy::too_many_lines)]
    fn write_form(&mut self, form: &Form<'_>) {
        match form {
            Form::Function { name, body } => {
                if let Some(name) = name {
                    self.bindings.push(Binding::Named((*name).to_owned()));
                    self.out.push('$');
                    self.out.push_str(name);
                } else {
                    self.bindings.push(Binding::Anonymous);
                    self.out.push('_');
                }

                self.out.push_str(" |-> ");
                self.write(body, PREC_BINDER);
                self.bindings.pop();
            }
            Form::Parameter(depth) => self.write_parameter(*depth),
            Form::FunctionSelf(depth) => {
                self.out.push_str("$~");
                self.out.push_str(&depth.to_string());
            }
            Form::Literal(object) => {
                self.out.push_str("literal ");
                self.write(object, PREC_PRIMARY);
            }
            Form::Let { name, value, body } => {
                self.out.push_str("let ");

                if let Some(name) = name {
                    self.out.push('$');
                    self.out.push_str(name);
                } else {
                    self.out.push('_');
                }

                self.out.push_str(" = ");
                self.write(value, PREC_BINDER);
                self.out.push_str(" in ");

                match name {
                    Some(name) => self.bindings.push(Binding::Named((*name).to_owned())),
                    None => self.bindings.push(Binding::Anonymous),
                }

                self.write(body, PREC_BINDER);
                self.bindings.pop();
            }
            Form::Call { callee, with } => {
                self.write(callee, PREC_CALL);
                self.out.push(' ');
                self.write(with, PREC_PRIMARY);
            }
            Form::Not(operand) => {
                self.out.push_str("not ");
                self.write(operand, PREC_NOT);
            }
            Form::Infix {
                infix,
                first,
                second,
            } => {
                let precedence = infix.precedence();
                let first_minimum = if infix.is_non_associative() {
                    precedence + 1
                } else {
                    precedence
                };

                self.write(first, first_minimum);
                self.out.push(' ');
                self.out.push_str(infix.token());
                self.out.push(' ');
                self.write(second, precedence + 1);
            }
            Form::If {
                condition,
                then,
                otherwise,
            } => {
                self.out.push_str("if ");
                self.write(condition, PREC_BINDER);
                self.out.push_str(" then ");
                self.write(then, PREC_BINDER);
                self.out.push_str(" else ");
                self.write(otherwise, PREC_BINDER);
            }
            Form::Multi { construct, values } => {
                self.out.push_str(construct.name);
                self.out.push('(');

                let mut first = true;

                for (child, value) in construct.children.iter().zip(values) {
                    if first {
                        first = false;
                    } else {
                        self.out.push_str(", ");
                    }

                    self.out.push_str(child.label);
                    self.out.push_str(" = ");
                    self.write(value, PREC_BINDER);
                }

                self.out.push(')');
            }
            Form::Unary { construct, value } => {
                self.out.push_str(construct.name);
                self.out.push('(');
                self.write(value, PREC_BINDER);
                self.out.push(')');
            }
            Form::BuildSet(items) => {
                self.out.push_str("build {");
                self.write_items(items);
                self.out.push('}');
            }
            Form::BuildComposite(items) => {
                self.out.push_str("build ⟨");
                self.write_items(items);
                self.out.push('⟩');
            }
            Form::BuildList(items) => {
                self.out.push_str("build [");
                self.write_items(items);
                self.out.push(']');
            }
            Form::BuildConstruction { constructor, value } => {
                self.out.push_str("build (");
                self.write(constructor, PREC_CONSTRUCTION + 1);
                self.out.push_str(" ·· ");
                self.write(value, PREC_BINDER);
                self.out.push(')');
            }
        }
    }

    fn write_items(&mut self, items: &[&Object]) {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.out.push_str(", ");
            }

            self.write(item, PREC_BINDER);
        }
    }

    fn write_parameter(&mut self, depth: u32) {
        let depth_index = usize::try_from(depth).unwrap_or(usize::MAX);

        if let Some(index) = self.bindings.len().checked_sub(1 + depth_index)
            && let Binding::Named(name) = &self.bindings[index]
        {
            let shadowed = self.bindings[index + 1..]
                .iter()
                .any(|binding| matches!(binding, Binding::Named(other) if other == name));

            if !shadowed && is_valid_binding_name(name) {
                self.out.push('$');
                self.out.push_str(name);
                return;
            }
        }

        self.out.push_str("$^");
        self.out.push_str(&depth.to_string());
    }
}
