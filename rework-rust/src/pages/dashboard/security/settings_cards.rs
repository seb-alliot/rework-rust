//! Settings drawn as cards of rows, as the security pages show them
//! (`components/security/settings_cards.html`): each field reads its value in
//! the config the bot answers, by its name. `sent` reads what they send.
mod sent;

use runique::prelude::serde_json::{Map, Value};
use runique::prelude::*;

pub use sent::read_sent;

use crate::pages::dashboard::shared::{form_choices::Choice, translated_texts::text};

/// A config of the bot kept whole: the pages read its fields by their name, as
/// the Svelte pages do.
pub type Config = Map<String, Value>;

pub fn is_on(config: &Config, name: &str) -> bool {
    config.get(name).and_then(Value::as_bool).unwrap_or(false)
}

pub fn whole(config: &Config, name: &str) -> Option<i64> {
    config.get(name).and_then(Value::as_i64)
}

pub fn written(config: &Config, name: &str) -> String {
    config
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn listed(config: &Config, name: &str) -> Vec<String> {
    config
        .get(name)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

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

/// `data-when` and `data-is`: shown only while the field `field` holds one of
/// `is`. `shown`: whether it is, as the page opens (`settle`); the script only
/// follows the changes.
#[derive(Serialize)]
pub struct When {
    pub field: &'static str,
    pub is: &'static str,
    pub shown: bool,
}

pub const fn when(field: &'static str, is: &'static str) -> Option<When> {
    Some(When {
        field,
        is,
        shown: true,
    })
}

impl When {
    /// Whether `value`, that of its field, shows it.
    pub fn follow(&mut self, value: &str) {
        self.shown = self.is.split(' ').any(|is| is == value);
    }
}

/// What the parts of `cards` show as the page opens, by the saved values.
pub fn settle(cards: &mut [Card], config: &Config) {
    let value = |name: &str| match config.get(name) {
        Some(Value::String(value)) => value.clone(),
        Some(Value::Number(value)) => value.to_string(),
        Some(Value::Bool(true)) => "on".to_string(),
        _ => String::new(),
    };
    let settle = |when: &mut Option<When>| {
        if let Some(when) = when {
            when.follow(&value(when.field));
        }
    };
    for row in cards
        .iter_mut()
        .flat_map(|card| card.rows.iter_mut().chain(card.when_on.iter_mut()))
    {
        match row {
            Row::Fields { when, fields, .. } => {
                settle(when);
                for field in fields {
                    match field {
                        Field::Choice {
                            options,
                            helps,
                            when,
                            ..
                        } => {
                            settle(when);
                            options
                                .iter_mut()
                                .for_each(|option| settle(&mut option.when));
                            helps.iter_mut().for_each(|help| settle(&mut help.when));
                        }
                        Field::Range { helps, .. } => {
                            helps.iter_mut().for_each(|help| settle(&mut help.when))
                        }
                        _ => {}
                    }
                }
            }
            Row::Note { when, .. }
            | Row::Callout { when, .. }
            | Row::Switch { when, .. }
            | Row::Boxes { when, .. }
            | Row::Link { when, .. } => settle(when),
            Row::Chips {
                labels,
                warning,
                when,
                ..
            } => {
                settle(when);
                labels.iter_mut().for_each(|label| settle(&mut label.when));
                if let Some(warning) = warning {
                    settle(&mut warning.when);
                }
            }
        }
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

#[derive(Serialize)]
pub struct Pick {
    pub value: String,
    pub label: String,
    pub picked: bool,
    /// Offered only while another field holds one of these.
    pub when: Option<When>,
}

/// The values the bot takes, with their label: a text, or what is written the
/// same in every language.
pub type Labels = &'static [(&'static str, &'static str)];

pub fn label_of(label: &str) -> String {
    if label.contains('_') {
        text(label)
    } else {
        label.to_string()
    }
}

pub fn switch(config: &Config, name: &'static str, label: &str, help: &str) -> Row {
    Row::Switch {
        name,
        label: label_of(label),
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
        on: is_on(config, name),
        badge: String::new(),
        when: None,
    }
}

/// Ids, among `options`, as the config saves them.
pub fn many(
    config: &Config,
    name: &'static str,
    label: &str,
    options: &[Choice],
    placeholder: &str,
    help: &str,
) -> Field {
    Field::Many {
        name,
        label: text(label),
        options: options.to_vec(),
        values: listed(config, name),
        placeholder: text(placeholder),
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
    }
}

pub fn ids(
    config: &Config,
    name: &'static str,
    label: &str,
    placeholder: &str,
    help: &str,
) -> Field {
    Field::Ids {
        name,
        label: text(label),
        values: listed(config, name),
        placeholder: label_of(placeholder),
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
        add: text("common_add"),
        removes: text("common_delete"),
    }
}

pub fn fields(columns: u8, fields: Vec<Field>) -> Row {
    Row::Fields {
        columns,
        boxed: false,
        with_any: "",
        when: None,
        fields,
    }
}

pub fn note(label: &str, level: &'static str, when: Option<When>) -> Row {
    Row::Note {
        text: text(label),
        level,
        when,
    }
}

pub fn number(
    config: &Config,
    name: &'static str,
    label: &str,
    min: i64,
    max: i64,
    help: &str,
) -> Field {
    Field::Number {
        name,
        label: text(label),
        value: whole(config, name),
        min,
        max,
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
    }
}

/// A choice among `values`; an unknown saved value stays picked.
pub fn choice(
    config: &Config,
    name: &'static str,
    label: &str,
    values: Labels,
    help: &str,
) -> Field {
    let saved = written(config, name);
    let mut options: Vec<Pick> = values
        .iter()
        .map(|(value, label)| Pick {
            value: String::from(*value),
            label: label_of(label),
            picked: *value == saved,
            when: None,
        })
        .collect();
    if !saved.is_empty() && !options.iter().any(|option| option.picked) {
        options.insert(
            0,
            Pick {
                label: saved.clone(),
                value: saved.clone(),
                picked: true,
                when: None,
            },
        );
    }
    Field::Choice {
        name,
        label: text(label),
        options,
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
        helps: Vec::new(),
        sent: "text",
        when: None,
    }
}

/// A channel or a role, or none.
pub fn place(
    config: &Config,
    name: &'static str,
    label: &str,
    list: &[Choice],
    help: &str,
) -> Field {
    let saved = written(config, name);
    let mut options = vec![Pick {
        value: String::new(),
        label: text("common_none"),
        picked: saved.is_empty(),
        when: None,
    }];
    options.extend(list.iter().map(|item| Pick {
        value: item.id.clone(),
        label: item.name.clone(),
        picked: item.id == saved,
        when: None,
    }));
    if !saved.is_empty() && !list.iter().any(|item| item.id == saved) {
        options.push(Pick {
            label: saved.clone(),
            value: saved.clone(),
            picked: true,
            when: None,
        });
    }
    Field::Choice {
        name,
        label: text(label),
        options,
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
        helps: Vec::new(),
        sent: "or_null",
        when: None,
    }
}

pub fn message(config: &Config, name: &'static str, label: &str, help: &str) -> Field {
    Field::Text {
        name,
        label: text(label),
        value: written(config, name),
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
    }
}

/// `placeholder`: a text, or what is written the same in every language.
pub fn lines(
    config: &Config,
    name: &'static str,
    label: &str,
    placeholder: &str,
    help: &str,
) -> Field {
    Field::Lines {
        name,
        label: text(label),
        value: listed(config, name).join("\n"),
        placeholder: label_of(placeholder),
        help: if help.is_empty() {
            String::new()
        } else {
            text(help)
        },
        lowercase: false,
    }
}

/// The same, written in small letters as the bot compares them.
pub fn lowercase_lines(
    config: &Config,
    name: &'static str,
    label: &str,
    placeholder: &str,
    help: &str,
) -> Field {
    let mut field = lines(config, name, label, placeholder, help);
    if let Field::Lines { lowercase, .. } = &mut field {
        *lowercase = true;
    }
    field
}

pub fn chips(config: &Config, name: &'static str, roles: &[Choice]) -> Vec<Chip> {
    let ticked = listed(config, name);
    roles
        .iter()
        .map(|role| Chip {
            is_on: ticked.contains(&role.id),
            id: role.id.clone(),
            name: role.name.trim_start_matches('@').to_string(),
        })
        .collect()
}
