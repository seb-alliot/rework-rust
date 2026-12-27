//! The fields most cards are made of.
use super::{
    Chip, Field, Pick, Row,
    values::{Config, is_on, listed, setting_text, whole_number_in},
    visibility::When,
};
use tools::{forms::form_choices::Choice, writing::translated_texts::text};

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

/// The text `help`, nothing for a setting without any.
fn help_text(help: &str) -> String {
    if help.is_empty() {
        String::new()
    } else {
        text(help)
    }
}

pub fn switch(config: &Config, name: &'static str, label: &str, help: &str) -> Row {
    Row::Switch {
        name,
        label: label_of(label),
        help: help_text(help),
        on: is_on(config, name),
        badge: String::new(),
        when: None,
    }
}

/// Ids, among `options`, as the config saves them.
pub fn several_choices_field(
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
        help: help_text(help),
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
        help: help_text(help),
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
        value: whole_number_in(config, name),
        min,
        max,
        help: help_text(help),
        when: None,
    }
}

/// A number among `values`; the empty one is null.
pub fn number_choice(
    config: &Config,
    name: &'static str,
    label: &str,
    values: Labels,
    help: &str,
) -> Field {
    let saved = whole_number_in(config, name).map(|number| number.to_string());
    let saved = saved.unwrap_or_default();
    let mut field = choice(config, name, label, values, help);
    if let Field::Choice { options, sent, .. } = &mut field {
        for option in options {
            option.picked = option.value == saved;
        }
        *sent = "number";
    }
    field
}

/// A choice among `values`; an unknown saved value stays picked.
pub fn choice(
    config: &Config,
    name: &'static str,
    label: &str,
    values: Labels,
    help: &str,
) -> Field {
    let saved = setting_text(config, name);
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
                value: saved,
                picked: true,
                when: None,
            },
        );
    }
    Field::Choice {
        name,
        label: text(label),
        options,
        help: help_text(help),
        helps: Vec::new(),
        sent: "text",
        button: None,
        when: None,
    }
}

/// A channel or a role, or none.
pub fn single_choice_field(
    config: &Config,
    name: &'static str,
    label: &str,
    list: &[Choice],
    help: &str,
) -> Field {
    let saved = setting_text(config, name);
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
        help: help_text(help),
        helps: Vec::new(),
        sent: "or_null",
        button: None,
        when: None,
    }
}

pub fn message(config: &Config, name: &'static str, label: &str, help: &str) -> Field {
    Field::Text {
        name,
        label: text(label),
        value: setting_text(config, name),
        help: help_text(help),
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
        help: help_text(help),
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

/// The values of a list to tick, with their label.
pub fn ticks(config: &Config, name: &'static str, values: Labels) -> Vec<Chip> {
    let ticked = listed(config, name);
    let chips = values.iter().map(|(value, label)| Chip {
        id: String::from(*value),
        name: label_of(label),
        is_on: ticked.iter().any(|ticked| ticked == value),
    });
    chips.collect()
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
