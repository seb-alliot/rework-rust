//! What a type of ticket asks: in its form, then in the ticket for what a form can't hold.
//! These settings are free JSON.
// Bot: ticketService.ts, `resolveCustomFormFields` and `resolveModalFormFields`;
// ticketTypeInput.ts, `fieldVisible`.
use runique::prelude::{serde_json::Value, *};

use base_writing::{format::strings_in, sent_values::text};
use guild_tickets::{cycle::limits::panel_types::PanelType, setup::settings::TicketSettings};

const MOST_IN_FORM: usize = 5;
/// The longest text Discord takes in a form.
const LONGEST_ANSWER: f64 = 4000.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Line,
    Paragraph,
    /// One answer in a menu.
    Menu,
    /// One answer among a few buttons.
    Buttons,
    File,
}

impl Style {
    /// Asked in the ticket itself, once it is open.
    fn is_in_ticket(self) -> bool {
        matches!(self, Self::Menu | Self::Buttons | Self::File)
    }
}

pub struct Question {
    pub id: String,
    pub label: String,
    pub style: Style,
    pub is_required: bool,
    /// Shown while nothing is answered.
    pub hint: Option<String>,
    pub shortest: Option<u16>,
    pub longest: Option<u16>,
    pub choices: Vec<String>,
    /// Asked only when the question of this identifier got one of these answers.
    only_after: Option<(String, Vec<String>)>,
}

impl Question {
    /// `None` without a label: Discord refuses it, and the whole form with it.
    fn read(field: &Value) -> Option<Self> {
        let label = text(field.get("label"));
        if label.is_empty() {
            return None;
        }
        // The oldest types write them the second way.
        let limit = |name: &str, old_name: &str, least: f64| {
            let limit = field.get(name).or_else(|| field.get(old_name))?;
            Some(limit.as_f64()?.clamp(least, LONGEST_ANSWER) as u16)
        };
        let hint = field.get("placeholder").and_then(Value::as_str);
        let choices = field.get("choices").into_iter().flat_map(strings_in);
        Some(Self {
            id: text(field.get("id")).to_string(),
            label: label.to_string(),
            style: match field.get("style").and_then(Value::as_str) {
                Some("PARAGRAPH") => Style::Paragraph,
                Some("SELECT") => Style::Menu,
                Some("RADIO") => Style::Buttons,
                Some("FILE") => Style::File,
                _ => Style::Line,
            },
            is_required: field.get("required") != Some(&Value::Bool(false)),
            hint: hint.filter(|hint| !hint.is_empty()).map(str::to_string),
            shortest: limit("minLength", "min_length", 0.0),
            longest: limit("maxLength", "max_length", 1.0),
            choices: choices
                .filter(|choice| !choice.trim().is_empty())
                .map(str::to_string)
                .collect(),
            only_after: field.get("showIf").and_then(|condition| {
                let id = condition.get("fieldId")?.as_str()?;
                let expected = strings_in(condition.get("equals")?).map(str::to_string);
                let expected: Vec<String> = expected.collect();
                (!expected.is_empty()).then(|| (id.to_string(), expected))
            }),
        })
    }

    /// Whether it is asked, after these `answers` by identifier of question. One that was left
    /// out has none: those that depend on it are left out too.
    pub fn is_asked_after(&self, answers: &HashMap<String, String>) -> bool {
        self.only_after.as_ref().is_none_or(|(id, expected)| {
            let answer = answers.get(id);
            answer.is_some_and(|answer| expected.contains(answer))
        })
    }
}

/// The questions of a type of ticket.
pub struct TypeForm {
    /// Off, the ticket opens at once and nothing is asked.
    pub is_on: bool,
    /// Every question has to wait for the ticket: there is no form to show.
    pub is_all_in_ticket: bool,
    /// Those of the form; without any, it asks for a subject and a description.
    pub in_form: Vec<Question>,
    pub in_ticket: Vec<Question>,
}

impl TypeForm {
    /// The questions of the type, else those of the server.
    pub fn of(settings: &TicketSettings, kind: &PanelType) -> Self {
        let written = written_type(settings, &kind.id);
        let of_type = |name: &str| written.and_then(|written| written.get(name));
        let is_on = of_type("formEnabled").and_then(Value::as_bool);
        let own = of_type("formCustomFields").filter(|own| !list(own).is_empty());
        let own = own.or(settings.ticket_form_custom_fields.as_ref());
        let own: Vec<&Value> = own
            .into_iter()
            .flat_map(list)
            .filter(|field| field.is_object())
            .collect();

        let (in_ticket, mut in_form): (Vec<Question>, Vec<Question>) = own
            .iter()
            .filter_map(|field| Question::read(field))
            .partition(|question| question.style.is_in_ticket());
        if own.is_empty() {
            let fields = of_type("fields").into_iter().flat_map(list);
            in_form.extend(fields.take(MOST_IN_FORM).filter_map(Question::read));
        }
        // One without a name, or with the name of another, makes Discord refuse them all.
        let mut names = HashSet::new();
        in_form.retain(|question| !question.id.is_empty() && names.insert(question.id.clone()));
        in_form.truncate(MOST_IN_FORM);
        Self {
            is_on: is_on.unwrap_or(settings.ticket_form_enabled),
            is_all_in_ticket: !own.is_empty() && in_form.is_empty(),
            in_form,
            in_ticket,
        }
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The type as the settings write it: one without an identifier goes by its rank, as in
/// [`PanelType::all`].
fn written_type<'a>(settings: &'a TicketSettings, type_id: &str) -> Option<&'a Value> {
    let types = list(settings.ticket_types.as_ref()?).iter();
    let mut ranked = types.filter(|item| item.is_object()).zip(1..);
    let found = ranked.find(|(item, rank): &(&Value, i32)| match text(item.get("id")) {
        "" => type_id == format!("ticket-type-{rank}"),
        id => type_id == id,
    });
    found.map(|(item, _)| item)
}
