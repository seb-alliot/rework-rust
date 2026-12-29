//! What a server lets its members open a ticket about: the types, their
//! questions, and the profiles the staff answers under. The page sends free
//! text: everything Discord would refuse is brought back within bounds here,
//! or a single wrong field would keep a ticket from opening.
use std::borrow::Cow;

use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::formulaires::{MOST_PROFILES, MOST_QUESTIONS, TicketSettings};
use base_security::crypto::{hex, random_bytes};
use base_writing::{
    format::merged,
    sent_values::{cut_text, number, text},
};

/// The choices of a menu, and the buttons of a radio question.
const MOST_CHOICES: usize = 25;
const MOST_BUTTONS: usize = 5;
pub(crate) const LONGEST_ADDRESS: usize = 500;
pub(crate) const LONGEST_FOOTER: usize = 2048;

pub(crate) static COLOUR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^#[0-9a-fA-F]{6}$").expect("the pattern is valid"));

/// The roles named in a list, each once.
pub fn roles(sent: Option<&Value>) -> Vec<String> {
    let sent = sent.and_then(Value::as_array).into_iter().flatten();
    TicketSettings::roles_among(sent.filter_map(Value::as_str))
}

/// A text of at most `longest`, `None` when nothing is written.
fn short(item: &Value, name: &str, longest: usize) -> Option<String> {
    let text = cut_text(text(item.get(name)), longest);
    (!text.is_empty()).then(|| text.to_string())
}

pub(crate) fn is_address(text: &str) -> bool {
    text.strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

fn objects(sent: &Value) -> impl Iterator<Item = &Value> {
    // A list counts as an object in JavaScript: it then holds no field.
    let items = sent.as_array().into_iter().flatten();
    items.filter(|item| item.is_object() || item.is_array())
}

/// The names and the pictures the staff answers under, instead of their own.
pub fn profiles(sent: &Value) -> Value {
    let profiles = objects(sent).filter_map(|item| {
        let name = short(item, "name", 80)?;
        let id = item.get("id").and_then(Value::as_str).filter(|id| {
            (1..=40).contains(&id.len())
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        });
        let id = id.map(str::to_string);
        let picture = text(item.get("avatarUrl"));
        Some(json!({
            "id": id.or_else(|| random_bytes::<6>().map(|bytes| hex(&bytes))),
            "name": name,
            "avatarUrl": is_address(picture).then(|| cut_text(picture, LONGEST_ADDRESS)),
        }))
    });
    profiles.take(MOST_PROFILES).collect()
}

/// The types of tickets, `None` when what is sent isn't a list.
pub fn types(sent: &Value) -> Option<Value> {
    sent.is_array().then(|| {
        objects(sent)
            .enumerate()
            .map(|(index, item)| ticket_type(item, index + 1))
            .collect()
    })
}

fn ticket_type(item: &Value, rank: usize) -> Value {
    let one_of = |name: &str, known: &[&'static str]| {
        let sent = item.get(name).and_then(Value::as_str)?;
        known.iter().copied().find(|known| *known == sent)
    };
    let said = |name: &str| {
        let said = text(item.get(name));
        (!said.is_empty()).then_some(said)
    };
    // Empty when it was sent empty, unlike the others.
    let as_sent = |name: &str, longest: usize| {
        let sent = item.get(name).and_then(Value::as_str)?;
        Some(cut_text(sent.trim(), longest))
    };
    let is = |name: &str, on: bool| item.get(name) == Some(&Value::Bool(on));
    let chosen = |name: &str| item.get(name).and_then(Value::as_bool);
    let picture = |name: &str| {
        said(name).filter(|address| address.len() <= LONGEST_ADDRESS && is_address(address))
    };
    let most = |name: &str, limit: f64| {
        let sent = item.get(name).filter(|sent| !is_empty(sent));
        number(sent).map(|number| number.floor().clamp(1.0, limit) as i32)
    };

    merged([
        json!({
            "id": said("id").map_or_else(|| format!("ticket-type-{rank}"), str::to_string),
            "label": short(item, "label", 80).unwrap_or_else(|| format!("Ticket {rank}")),
            "description": as_sent("description", 200),
            "emoji": as_sent("emoji", 64),
            "categoryId": said("categoryId"),
            "staffRoleId": said("staffRoleId"),
            "staffRoleIds": roles(item.get("staffRoleIds")),
            "supervisorRoleIds": roles(item.get("supervisorRoleIds")),
            "pingRoleIds": roles(item.get("pingRoleIds")),
            "openerRoleIds": roles(item.get("openerRoleIds")),
            "welcomeTitle": short(item, "welcomeTitle", 256),
            "welcomeDesc": short(item, "welcomeDesc", 4000),
            "embedColor": said("embedColor").filter(|colour| COLOUR.is_match(colour)),
            "embedThumbnail": picture("embedThumbnail"),
            "embedImage": picture("embedImage"),
            "embedFooter": short(item, "embedFooter", LONGEST_FOOTER),
        }),
        json!({
            "panelChannelId": short(item, "panelChannelId", 20),
            "panelTitle": short(item, "panelTitle", 256),
            "panelDesc": short(item, "panelDesc", 4000),
            "buttonStyle": one_of("buttonStyle", &["SECONDARY", "SUCCESS", "DANGER"])
                .unwrap_or("PRIMARY"),
            "mode": one_of("mode", &["CHANNEL", "DM", "THREAD"]),
            "anonymous": is("anonymous", true),
            "staffServerRelay": is("staffServerRelay", true),
            "staffServerChannel": is("staffServerChannel", true),
            "staffServerCategoryId": said("staffServerCategoryId"),
            "formEnabled": !is("formEnabled", false),
            "webEnabled": !is("webEnabled", false),
            // `null` follows the server, here and for the quotas.
            "lockUntilClaim": chosen("lockUntilClaim"),
            "requireApproval": chosen("requireApproval"),
            "fields": item.get("fields").filter(|fields| fields.is_array()),
            "formCustomFields": item.get("formCustomFields").and_then(questions),
            "quotaOpenMax": most("quotaOpenMax", 50.0),
            "quotaCooldownMinutes": most("quotaCooldownMinutes", 10080.0),
            "quotaPeriodMax": most("quotaPeriodMax", 500.0),
            "quotaReopenMax": most("quotaReopenMax", 50.0),
        }),
    ])
}

/// Nothing was written in the field.
fn is_empty(sent: &Value) -> bool {
    sent.is_null() || sent.as_str() == Some("")
}

/// The questions a type of ticket asks, `None` when it isn't a list. Each has
/// an identifier of its own and something to ask.
fn questions(sent: &Value) -> Option<Vec<Value>> {
    sent.as_array()?;
    let mut used: Vec<String> = Vec::new();
    // Only an answer picked in a list asked before can decide of a question.
    let mut answerable: Vec<String> = Vec::new();
    let mut questions = Vec::new();
    for (index, item) in objects(sent).enumerate() {
        let rank = index + 1;
        let mut id = short(item, "id", usize::MAX).unwrap_or_else(|| format!("field_{rank}"));
        while used.contains(&id) {
            id = format!("{id}_{rank}");
        }
        used.push(id.clone());

        let style = item.get("style").and_then(Value::as_str);
        let style = ["PARAGRAPH", "SELECT", "RADIO", "FILE"]
            .into_iter()
            .find(|known| Some(*known) == style)
            .unwrap_or("SHORT");
        let show_if = condition(item.get("showIf"), &answerable);
        if style == "SELECT" || style == "RADIO" {
            answerable.push(id.clone());
        }
        let most = if style == "RADIO" {
            MOST_BUTTONS
        } else {
            MOST_CHOICES
        };
        let Some(label) = short(item, "label", 45) else {
            continue;
        };
        questions.push(json!({
            "id": id,
            "showIf": show_if,
            "label": label,
            "placeholder": cut_text(text(item.get("placeholder")), 100),
            "style": style,
            "required": item.get("required") != Some(&Value::Bool(false)),
            "choices": choices(item, most),
        }));
    }
    questions.truncate(MOST_QUESTIONS);
    Some(questions)
}

/// The question whose answer decides of this one, with the answers it waits for; `None`
/// when it is asked to everyone.
fn condition(sent: Option<&Value>, answerable: &[String]) -> Option<Value> {
    let sent = sent?;
    let asked = sent.get("fieldId").and_then(Value::as_str)?;
    let is_known = answerable.iter().any(|id| id == asked);
    let answers = sent.get("equals").filter(|_| is_known)?.as_array()?;
    let answers = kept_choices(answers.iter().map(written), MOST_CHOICES);
    (!answers.is_empty()).then(|| json!({ "fieldId": asked, "equals": answers }))
}

/// What a list holds, as JavaScript writes it.
fn written(item: &Value) -> Cow<'_, str> {
    match item {
        Value::String(item) => Cow::Borrowed(item),
        Value::Null => Cow::Borrowed(""),
        other => Cow::Owned(other.to_string()),
    }
}

/// The first `most` choices something is written in, each cut to what Discord holds.
fn kept_choices<'a>(choices: impl Iterator<Item = Cow<'a, str>>, most: usize) -> Vec<String> {
    choices
        .map(|choice| cut_text(choice.trim(), 100).to_string())
        .filter(|choice| !choice.is_empty())
        .take(most)
        .collect()
}

/// The choices of a question: a list, or a text the page hadn't cut at its
/// commas yet.
fn choices(item: &Value, most: usize) -> Vec<String> {
    match (item.get("choices"), item.get("choicesString")) {
        (Some(Value::Array(choices)), _) => kept_choices(choices.iter().map(written), most),
        (_, Some(Value::String(choices))) => {
            kept_choices(choices.split(',').map(Cow::Borrowed), most)
        }
        _ => Vec::new(),
    }
}
