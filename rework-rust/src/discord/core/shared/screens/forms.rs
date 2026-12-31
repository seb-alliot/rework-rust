//! The forms the bot opens over Discord.
use runique::prelude::Serialize;

use base_discord::requests::{Kind, messages::menus::Choice};

const ONE_LINE: u8 = 1;
const LINES: u8 = 2;

#[derive(Serialize)]
pub struct Form {
    custom_id: String,
    title: String,
    components: Vec<Label>,
}

impl Form {
    /// The title has forty-five characters at the most.
    pub fn new(custom_id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            custom_id: custom_id.into(),
            title: title.into(),
            components: Vec::new(),
        }
    }

    /// One more field under its label; five at the most.
    pub fn with(mut self, label: impl Into<String>, field: impl Into<Field>) -> Self {
        self.components.push(Label {
            kind: Kind,
            label: label.into(),
            description: None,
            component: field.into(),
        });
        self
    }

    /// The same, with a line under the label.
    pub fn with_note(
        mut self,
        label: impl Into<String>,
        note: impl Into<String>,
        field: impl Into<Field>,
    ) -> Self {
        self.components.push(Label {
            kind: Kind,
            label: label.into(),
            description: Some(note.into()),
            component: field.into(),
        });
        self
    }
}

#[derive(Serialize)]
struct Label {
    #[serde(rename = "type")]
    kind: Kind<18>,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    component: Field,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Field {
    Text(TextField),
    Choices(MenuField<3>),
    Members(MenuField<5>),
    Radio(RadioField),
    Checkbox(CheckboxField),
}

impl From<TextField> for Field {
    fn from(field: TextField) -> Self {
        Self::Text(field)
    }
}

impl From<MenuField<3>> for Field {
    fn from(field: MenuField<3>) -> Self {
        Self::Choices(field)
    }
}

impl From<MenuField<5>> for Field {
    fn from(field: MenuField<5>) -> Self {
        Self::Members(field)
    }
}

impl From<RadioField> for Field {
    fn from(field: RadioField) -> Self {
        Self::Radio(field)
    }
}

impl From<CheckboxField> for Field {
    fn from(field: CheckboxField) -> Self {
        Self::Checkbox(field)
    }
}

/// Required, unless it is said [`optional`](TextField::optional).
#[derive(Serialize)]
pub struct TextField {
    #[serde(rename = "type")]
    kind: Kind<4>,
    custom_id: String,
    style: u8,
    required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    placeholder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    min_length: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_length: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
}

impl TextField {
    pub fn line(custom_id: impl Into<String>) -> Self {
        Self::styled(custom_id.into(), ONE_LINE)
    }

    pub fn paragraph(custom_id: impl Into<String>) -> Self {
        Self::styled(custom_id.into(), LINES)
    }

    fn styled(custom_id: String, style: u8) -> Self {
        Self {
            kind: Kind,
            custom_id,
            style,
            required: true,
            placeholder: None,
            min_length: None,
            max_length: None,
            value: None,
        }
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }

    /// Shown while the field is empty.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = Some(hint.into());
        self
    }

    pub fn at_least(mut self, characters: u16) -> Self {
        self.min_length = Some(characters);
        self
    }

    pub fn at_most(mut self, characters: u16) -> Self {
        self.max_length = Some(characters);
        self
    }

    /// Filled in already.
    pub fn holding(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
}

/// A menu of one answer, unless it takes more. Not the one of the messages, whose `disabled` a form refuses.
#[derive(Serialize)]
pub struct MenuField<const KIND: u8> {
    #[serde(rename = "type")]
    kind: Kind<KIND>,
    custom_id: String,
    required: bool,
    /// Discord asks for one choice when nothing is said.
    #[serde(skip_serializing_if = "Option::is_none")]
    min_values: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_values: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    placeholder: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    options: Vec<Choice>,
}

impl MenuField<3> {
    /// Twenty-five choices at the most.
    pub fn of_choices(custom_id: impl Into<String>, choices: Vec<Choice>) -> Self {
        Self::asking(custom_id.into(), choices)
    }
}

impl MenuField<5> {
    pub fn of_members(custom_id: impl Into<String>) -> Self {
        Self::asking(custom_id.into(), Vec::new())
    }
}

impl<const KIND: u8> MenuField<KIND> {
    fn asking(custom_id: String, options: Vec<Choice>) -> Self {
        Self {
            kind: Kind,
            custom_id,
            required: true,
            min_values: None,
            max_values: None,
            placeholder: None,
            options,
        }
    }

    pub fn optional(mut self) -> Self {
        self.required = false;
        self.min_values = Some(0);
        self
    }

    /// As many choices, no more and no less.
    pub fn exactly(mut self, choices: u8) -> Self {
        self.min_values = Some(choices);
        self.max_values = Some(choices);
        self
    }

    pub fn at_most(mut self, choices: u8) -> Self {
        self.max_values = Some(choices);
        self
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.placeholder = Some(hint.into());
        self
    }
}

/// Choices all shown, of which one is taken. Read with `FormCall::chosen`.
#[derive(Serialize)]
pub struct RadioField {
    #[serde(rename = "type")]
    kind: Kind<21>,
    custom_id: String,
    required: bool,
    options: Vec<Choice>,
}

impl RadioField {
    /// From two to ten choices.
    pub fn of_choices(custom_id: impl Into<String>, choices: Vec<Choice>) -> Self {
        Self {
            kind: Kind,
            custom_id: custom_id.into(),
            required: true,
            options: choices,
        }
    }
}

/// A box to tick, empty at first. Read with `FormCall::is_checked`.
#[derive(Serialize)]
pub struct CheckboxField {
    #[serde(rename = "type")]
    kind: Kind<23>,
    custom_id: String,
    default: bool,
}

impl CheckboxField {
    pub fn new(custom_id: impl Into<String>) -> Self {
        Self {
            kind: Kind,
            custom_id: custom_id.into(),
            default: false,
        }
    }
}
