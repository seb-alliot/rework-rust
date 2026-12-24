//! The settings a page draws as cards (`pages::dashboard::security::
//! settings_cards`), sent all at once. Which ones depends on the page, on its tab
//! and on what is picked: the page says what it holds, each with its rule, and the
//! form takes nothing else.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

/// A setting by its name, that of the bot.
pub struct Setting {
    pub name: String,
    pub kind: Kind,
}

/// What a setting accepts, and how it is written.
pub enum Kind {
    Switch,
    /// Empty, it is written as null.
    Whole {
        min: i64,
        max: i64,
    },
    Decimal {
        min: f64,
        max: f64,
    },
    /// One of these values.
    Choice(Vec<String>, Written),
    Text,
    /// One item a line, in small letters when `is_lowercase`.
    Lines {
        is_lowercase: bool,
    },
    /// Some of these values, or any without them.
    List(Option<Vec<String>>),
    /// Those of these values that are left unticked. Its boxes are sent under the
    /// name of the setting, followed by `-shown`.
    Unticked(Vec<String>),
}

/// How the value of a choice is written.
#[derive(Clone, Copy)]
pub enum Written {
    Text,
    /// Empty, it is null.
    OrNull,
    Number,
}

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct CardSettings {
    pub form: Forms,
}

impl CardSettings {
    pub const NAME: &'static str = "card_settings";

    /// Takes the fields of `settings`, filled with what was `sent`. After
    /// `request.form`, before `try_form`.
    pub fn hold(&mut self, settings: &[Setting], sent: &StrMap) {
        let form = self.forms_mut();
        for Setting { name, kind } in settings {
            match kind {
                // The boxes of the cards have no value: a browser sends `on`.
                Kind::Switch => form.field(&BooleanField::new(name).checked_value("on")),
                Kind::Whole { min, max } => {
                    form.field(
                        &NumericField::integer(name)
                            .min_i64(*min, "")
                            .max_i64(*max, ""),
                    );
                }
                Kind::Decimal { min, max } => {
                    form.field(&NumericField::float(name).min(*min, "").max(*max, ""));
                }
                Kind::Choice(offered, _) => form.field(&offering(ChoiceField::new(name), offered)),
                Kind::Text | Kind::Lines { .. } => form.field(&TextField::plaintext(name)),
                Kind::List(None) => form.field(&TextField::text(name)),
                Kind::List(Some(offered)) => {
                    form.field(&offering(ChoiceField::new(name).multiple(), offered));
                }
                Kind::Unticked(offered) => {
                    let boxes = ChoiceField::new(&boxes_of(name)).multiple();
                    form.field(&offering(boxes, offered));
                }
            }
        }
        form.fill(sent, Method::POST);
    }

    /// What `settings` are changed to, once the form is accepted.
    pub fn body(&self, settings: &[Setting]) -> Map<String, Value> {
        let written = |Setting { name, kind }: &Setting| {
            let value = match kind {
                Kind::Switch => json!(self.form.fields()[name.as_str()].value() == "on"),
                Kind::Whole { .. } => json!(self.cleaned::<i64>(name)),
                Kind::Decimal { .. } => json!(self.cleaned::<f64>(name)),
                Kind::Choice(_, Written::Text) | Kind::Text => json!(self.text(name)),
                Kind::Choice(_, Written::OrNull) => json!(self.cleaned::<String>(name)),
                Kind::Choice(_, Written::Number) => json!(self.cleaned::<i64>(name)),
                Kind::Lines { is_lowercase } => {
                    let text = self.text(name);
                    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
                    let written = lines.map(|line| match is_lowercase {
                        true => line.to_lowercase(),
                        false => line.to_string(),
                    });
                    json!(written.collect::<Vec<_>>())
                }
                Kind::List(_) => json!(self.cleaned_enums::<String>(name)),
                Kind::Unticked(offered) => {
                    let ticked = self.cleaned_enums::<String>(&boxes_of(name));
                    let left = offered.iter().filter(|value| !ticked.contains(value));
                    json!(left.collect::<Vec<_>>())
                }
            };
            (name.clone(), value)
        };
        settings.iter().map(written).collect()
    }

    fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }
}

/// The name the boxes of the setting `name` are sent under, those left unticked
/// being its value.
fn boxes_of(name: &str) -> String {
    format!("{name}-shown")
}

fn offering(field: ChoiceField, values: &[String]) -> ChoiceField {
    values
        .iter()
        .filter(|value| !value.is_empty())
        .fold(field, |field, value| field.add_choice(value, ""))
}

impl FormAccess for CardSettings {
    impl_form_access!();

    fn register_fields(_form: &mut Forms) {}
}

#[async_trait]
impl RuniqueForm for CardSettings {}
