//! A form sent.
use std::{ops::Deref, slice};

use twilight_model::{
    application::interaction::modal::{ModalInteractionComponent, ModalInteractionData},
    channel::Message,
};

use super::Call;

pub struct FormCall {
    pub call: Call,
    /// The name the form was opened under.
    pub custom_id: String,
    /// The message whose button opened it; `None` when a command did.
    pub message: Option<Message>,
    fields: Vec<ModalInteractionComponent>,
}

impl Deref for FormCall {
    type Target = Call;

    fn deref(&self) -> &Call {
        &self.call
    }
}

impl FormCall {
    pub fn new(call: Call, sent: ModalInteractionData, message: Option<Message>) -> Self {
        Self {
            call,
            custom_id: sent.custom_id,
            message,
            fields: sent.components,
        }
    }

    /// The text of a field; empty when it was left so.
    pub fn text(&self, name: &str) -> Option<&str> {
        match named(&self.fields, name)? {
            ModalInteractionComponent::TextInput(field) => Some(&field.value),
            _ => None,
        }
    }

    /// What was chosen in a menu: values, or identifiers.
    pub fn chosen(&self, name: &str) -> Option<Vec<String>> {
        use ModalInteractionComponent as Field;

        Some(match named(&self.fields, name)? {
            Field::StringSelect(menu) => menu.values.clone(),
            Field::CheckboxGroup(group) => group.values.clone(),
            Field::UserSelect(menu) => written(&menu.values),
            Field::RoleSelect(menu) => written(&menu.values),
            Field::ChannelSelect(menu) => written(&menu.values),
            Field::MentionableSelect(menu) => written(&menu.values),
            _ => return None,
        })
    }

    pub fn is_checked(&self, name: &str) -> bool {
        matches!(
            named(&self.fields, name),
            Some(ModalInteractionComponent::Checkbox(field)) if field.value
        )
    }
}

fn written<T: ToString>(ids: &[T]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

/// The field sent under `name`, inside its label or its row.
fn named<'a>(
    fields: &'a [ModalInteractionComponent],
    name: &str,
) -> Option<&'a ModalInteractionComponent> {
    use ModalInteractionComponent as Field;

    fields.iter().find_map(|field| {
        let custom_id = match field {
            Field::ActionRow(row) => return named(&row.components, name),
            Field::Label(label) => return named(slice::from_ref(&*label.component), name),
            Field::TextInput(field) => &field.custom_id,
            Field::StringSelect(menu) => &menu.custom_id,
            Field::UserSelect(menu) => &menu.custom_id,
            Field::RoleSelect(menu) => &menu.custom_id,
            Field::ChannelSelect(menu) => &menu.custom_id,
            Field::MentionableSelect(menu) => &menu.custom_id,
            Field::Checkbox(field) => &field.custom_id,
            Field::CheckboxGroup(group) => &group.custom_id,
            _ => return None,
        };
        (custom_id == name).then_some(field)
    })
}
