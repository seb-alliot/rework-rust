//! Settings drawn as cards of rows, as the security pages show them
//! (`components/security/settings_cards.html`): each field reads its value in
//! the config the bot answers, by its name. `sent` reads what they send.
mod builders;
mod captcha_parts;
mod sent;
mod values;
mod visibility;

use runique::prelude::*;

use tools::{forms::form_choices::Choice, writing::translated_texts::text};
use visibility::When;

pub use builders::{
    Labels, chips, choice, fields, ids, label_of, lines, lowercase_lines, message, note, number,
    number_choice, several_choices_field, single_choice_field, switch, ticks,
};
pub use captcha_parts::{captcha_reminder_days, open_messages_warning};
pub use sent::read_sent;
pub use values::{Config, is_on, listed, setting_text, whole_number_in};
pub use visibility::{settle_visible_parts, shown_over, shown_when};

/// A card of settings. `switch`: the setting that turns it on, in its header,
/// `when_on` being shown only while it is; `test`: the address of the simulator
/// for its rule; `locked`: it can't be changed, by someone other than the owner
/// of the server for instance.
#[derive(Serialize)]
pub struct Card {
    pub title: String,
    pub description: String,
    pub icon: &'static str,
    pub rows: Vec<Row>,
    pub when_on: Vec<Row>,
    pub switch: Option<HeaderSwitch>,
    pub test: String,
    pub locked: bool,
}

#[derive(Serialize)]
pub struct HeaderSwitch {
    pub name: &'static str,
    pub on: bool,
}

impl Card {
    pub fn new(title: String, description: &str, icon: &'static str, rows: Vec<Row>) -> Self {
        Self {
            title,
            description: if description.is_empty() {
                String::new()
            } else {
                text(description)
            },
            icon,
            rows,
            when_on: Vec::new(),
            switch: None,
            test: String::new(),
            locked: false,
        }
    }

    /// Turned on by `name`, in its header; `rows` are shown while it is.
    pub fn switched(mut self, config: &Config, name: &'static str, rows: Vec<Row>) -> Self {
        self.switch = Some(HeaderSwitch {
            name,
            on: is_on(config, name),
        });
        self.when_on = rows;
        self
    }

    pub fn tested(mut self, test: String) -> Self {
        self.test = test;
        self
    }

    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Row {
    /// A setting turned on or off, with what it does.
    Switch {
        name: &'static str,
        label: String,
        help: String,
        on: bool,
        /// What it did lately, beside its label.
        badge: String,
        when: Option<When>,
    },
    /// Boxes to tick: each a setting of its own, or, with `unlisted`, the values
    /// of that list being those left unticked.
    Boxes {
        title: String,
        help: String,
        unlisted: &'static str,
        boxes: Vec<Tick>,
        when: Option<When>,
    },
    /// A link to another page.
    Link {
        text: String,
        description: String,
        href: String,
        icon: &'static str,
        when: Option<When>,
    },
    /// Fields side by side. `with_any`: shown while one of these switches is on.
    Fields {
        columns: u8,
        boxed: bool,
        with_any: &'static str,
        when: Option<When>,
        fields: Vec<Field>,
    },
    /// A sentence under the fields: `hint`, `warning` or `danger`.
    Note {
        text: String,
        level: &'static str,
        when: Option<When>,
    },
    Callout {
        text: String,
        level: &'static str,
        when: Option<When>,
    },
    /// Roles to tick, drawn as chips. `labels`: the title, by the value of
    /// another field; `warning`, shown while none is ticked.
    Chips {
        name: &'static str,
        labels: Vec<Label>,
        chips: Vec<Chip>,
        help: String,
        warning: Option<Label>,
        when: Option<When>,
    },
}

#[derive(Serialize)]
pub struct Tick {
    /// The setting, or the value of the list.
    pub name: String,
    pub label: String,
    pub help: String,
    pub is_on: bool,
}

#[derive(Serialize)]
pub struct Label {
    pub text: String,
    pub when: Option<When>,
}

#[derive(Serialize)]
pub struct Chip {
    pub id: String,
    pub name: String,
    pub is_on: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Field {
    Number {
        name: &'static str,
        label: String,
        value: Option<i64>,
        min: i64,
        max: i64,
        help: String,
        when: Option<When>,
    },
    /// `sent`: `text`, `or_null` (an empty one is null) or `number`. `helps`:
    /// the help, by the value picked.
    /// A number with decimals, `step` apart.
    Decimal {
        name: &'static str,
        label: String,
        value: Option<f64>,
        min: f64,
        max: f64,
        step: f64,
        help: String,
    },
    Choice {
        name: &'static str,
        label: String,
        options: Vec<Pick>,
        help: String,
        helps: Vec<Label>,
        sent: &'static str,
        /// What does something about it at once.
        button: Option<FieldButton>,
        when: Option<When>,
    },
    Text {
        name: &'static str,
        label: String,
        value: String,
        help: String,
    },
    /// A list, one item by line. `lowercase`: written so by the page.
    Lines {
        name: &'static str,
        label: String,
        value: String,
        placeholder: String,
        help: String,
        lowercase: bool,
    },
    /// A number on a scale, each step with its name and what it does.
    Range {
        name: &'static str,
        label: String,
        value: i64,
        min: i64,
        max: i64,
        steps: Vec<String>,
        helps: Vec<Label>,
    },
    /// Several among `options` (`forms/multi_select.html`).
    Many {
        name: &'static str,
        label: String,
        options: Vec<Choice>,
        values: Vec<String>,
        placeholder: String,
        help: String,
    },
    /// Ids written one by one (`forms/text_list.html`); the form lists `name`.
    Ids {
        name: &'static str,
        label: String,
        values: Vec<String>,
        placeholder: String,
        help: String,
        add: String,
        removes: String,
    },
}

/// A button under a field, which sends the form of the id `form` to `address`.
#[derive(Serialize)]
pub struct FieldButton {
    pub label: String,
    pub form: &'static str,
    pub address: String,
}

#[derive(Serialize)]
pub struct Pick {
    pub value: String,
    pub label: String,
    pub picked: bool,
    /// Offered only while another field holds one of these.
    pub when: Option<When>,
}
