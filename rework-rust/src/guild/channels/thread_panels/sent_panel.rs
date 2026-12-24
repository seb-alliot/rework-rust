//! A panel as the page sent it, checked with the rules the bot applies when
//! it opens the threads. What is missing or wrong takes its usual value; what
//! can't be guessed refuses the panel.
use runique::serde_json::{Value, json};

use crate::common::sent_values::{cut, length, number};

const LONGEST_NAME: usize = 80;
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 2000;
const LONGEST_IMAGE_ADDRESS: usize = 500;
const USUAL_DESCRIPTION: &str = "Clique sur le bouton ci-dessous pour ouvrir un fil.";
const USUAL_COLOUR: &str = "#5865f2";

pub(super) const MOST_BUTTONS: usize = 10;
const LONGEST_BUTTON_LABEL: usize = 80;
const LONGEST_EMOJI: usize = 64;
const LONGEST_QUESTION: usize = 45;
const LONGEST_HINT: usize = 100;
const LONGEST_ANSWER: f64 = 4000.0;
const USUAL_LONGEST_ANSWER: i64 = 1000;
const LONGEST_NAME_TEMPLATE: usize = 100;
const LONGEST_FIRST_MESSAGE: usize = 2000;
const MOST_ROLES: usize = 25;
const MOST_TAGS_SET: usize = 5;
/// Discord takes no more in the tag menu of a form.
const MOST_TAGS_OFFERED: usize = 25;
const MOST_OPEN_BY_MEMBER: f64 = 50.0;
const LONGEST_COOLDOWN: f64 = 7.0 * 24.0 * 3600.0;
const MOST_DAYS_BEFORE_CLAIM: f64 = 365.0;
/// A Discord form holds five parts, and the title takes one.
const MOST_QUESTIONS: usize = 4;

const TARGETS: [&str; 3] = ["public", "private", "forum"];
const BUTTON_STYLES: [&str; 4] = ["primary", "secondary", "success", "danger"];
const ANSWER_STYLES: [&str; 2] = ["short", "paragraph"];
/// The minutes Discord takes before it archives a thread.
const ARCHIVE_MINUTES: [i64; 4] = [60, 1440, 4320, 10080];
/// The seconds Discord takes for the slow mode of a thread.
const SLOWMODE_SECONDS: [i64; 14] = [
    0, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21600,
];

/// Why a panel is refused.
#[derive(Clone, Copy)]
pub(super) enum Wrong {
    NameMissing,
    TitleMissing,
    NoButton,
    TooManyButtons,
    ButtonLabelMissing,
    TooManyQuestions,
    QuestionLabelMissing,
    ForumChannelMissing,
    ImageAddress,
}

/// A checked panel: the columns of its line, and what its buttons aim at for
/// the channels to be checked.
pub(super) struct Panel {
    pub name: String,
    pub enabled: bool,
    pub title: String,
    pub description: String,
    pub colour: String,
    pub image_url: Option<String>,
    pub log_channel_id: Option<String>,
    /// As the bot reads them back.
    pub buttons: Value,
    pub aims: Vec<Aim>,
}

/// Where a button opens its threads.
pub(super) struct Aim {
    pub label: String,
    pub target: &'static str,
    /// `None` for the panel's own channel.
    pub channel_id: Option<String>,
}

/// A text sent, trimmed and cut; empty for anything else.
fn text(sent: Option<&Value>, longest: usize) -> &str {
    cut(
        sent.and_then(Value::as_str).unwrap_or_default().trim(),
        longest,
    )
}

fn one_of(known: &[&'static str], sent: Option<&Value>, usual: &'static str) -> &'static str {
    let sent = sent.and_then(Value::as_str);
    known
        .iter()
        .copied()
        .find(|one| Some(*one) == sent)
        .unwrap_or(usual)
}

/// A whole number brought back between 0 or 1 and `highest`, `usual` for
/// what isn't a number.
fn whole(sent: Option<&Value>, lowest: f64, highest: f64, usual: i64) -> i64 {
    number(sent).map_or(usual, |number| number.floor().clamp(lowest, highest) as i64)
}

/// The one of `taken` that was sent, as a number or as its text.
fn one_of_numbers(taken: &[i64], sent: Option<&Value>, usual: i64) -> i64 {
    let sent = number(sent);
    taken
        .iter()
        .copied()
        .find(|one| sent == Some(*one as f64))
        .unwrap_or(usual)
}

/// A Discord identifier, 17 to 20 digits; `None` for anything else.
fn discord_id(sent: Option<&Value>) -> Option<&str> {
    let id = sent?.as_str()?;
    let has_the_form =
        (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    has_the_form.then_some(id)
}

/// The first `most` Discord identifiers of a list, each once.
fn discord_ids(sent: Option<&Value>, most: usize) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    for one in sent.and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = discord_id(Some(one))
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids.truncate(most);
    ids
}

/// Eight letters and digits, drawn by the system.
fn new_short_id() -> String {
    const LETTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut drawn = [0u8; 8];
    // Without a draw the identifier is all `a`: `kept_id` tells it from the
    // others.
    let _ = getrandom::fill(&mut drawn);
    drawn
        .iter()
        .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
        .collect()
}

/// The identifier sent when it has the form and isn't taken, a new one
/// otherwise: the threads already open are tied to it.
fn kept_id(sent: Option<&Value>, taken: &mut Vec<String>) -> String {
    let has_the_form = |id: &&str| {
        (4..=16).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    };
    let sent = sent.and_then(Value::as_str).filter(has_the_form);
    let mut id = match sent {
        Some(sent) if !taken.iter().any(|one| one == sent) => sent.to_string(),
        _ => new_short_id(),
    };
    // A system that can't draw gives the same one each time: the count of
    // the attempts then tells them apart.
    let mut attempts = 0;
    while taken.contains(&id) {
        attempts += 1;
        id = new_short_id();
        if attempts > 16 {
            id = format!("{}{attempts}", &id[..4]);
        }
    }
    taken.push(id.clone());
    id
}

fn question(sent: &Value, taken: &mut Vec<String>) -> Result<Value, Wrong> {
    let label = text(sent.get("label"), LONGEST_QUESTION);
    if label.is_empty() {
        return Err(Wrong::QuestionLabelMissing);
    }
    Ok(json!({
        "id": kept_id(sent.get("id"), taken),
        "label": label,
        "placeholder": text(sent.get("placeholder"), LONGEST_HINT),
        "style": one_of(&ANSWER_STYLES, sent.get("style"), "paragraph"),
        "required": sent.get("required") == Some(&Value::Bool(true)),
        "maxLength": whole(sent.get("maxLength"), 1.0, LONGEST_ANSWER, USUAL_LONGEST_ANSWER),
    }))
}

/// The tags a member picks from, for a button that opens forum posts.
fn tags_offered(button: &Value) -> Vec<&str> {
    if button["target"].as_str() == Some("forum") {
        discord_ids(button.get("forumChoiceTagIds"), MOST_TAGS_OFFERED)
    } else {
        Vec::new()
    }
}

/// The checked questions of `button`.
pub(super) fn questions_in(button: &Value) -> Result<Vec<Value>, Wrong> {
    // The tag menu takes the place of a question in the form.
    let most = MOST_QUESTIONS - usize::from(!tags_offered(button).is_empty());
    let sent = button.get("fields").and_then(Value::as_array);
    let sent = sent.map(Vec::as_slice).unwrap_or_default();
    if sent.len() > most {
        return Err(Wrong::TooManyQuestions);
    }
    let mut ids = Vec::new();
    sent.iter().map(|sent| question(sent, &mut ids)).collect()
}

fn button(sent: &Value, taken: &mut Vec<String>) -> Result<(Value, Aim), Wrong> {
    let label = text(sent.get("label"), LONGEST_BUTTON_LABEL);
    if label.is_empty() {
        return Err(Wrong::ButtonLabelMissing);
    }
    let target = one_of(&TARGETS, sent.get("target"), "public");
    let is_forum = target == "forum";
    let channel_id = discord_id(sent.get("targetChannelId"));
    if is_forum && channel_id.is_none() {
        return Err(Wrong::ForumChannelMissing);
    }

    let questions = questions_in(sent)?;

    let or_usual = |text: &str, usual: &str| {
        if text.is_empty() {
            usual.to_string()
        } else {
            text.to_string()
        }
    };
    let emoji = text(sent.get("emoji"), LONGEST_EMOJI);
    let tags_set = if is_forum {
        discord_ids(sent.get("forumTagIds"), MOST_TAGS_SET)
    } else {
        Vec::new()
    };
    let checked = json!({
        "id": kept_id(sent.get("id"), taken),
        "label": label,
        "emoji": (!emoji.is_empty()).then_some(emoji),
        "style": one_of(&BUTTON_STYLES, sent.get("style"), "primary"),
        "target": target,
        "targetChannelId": channel_id,
        "titleLabel": or_usual(text(sent.get("titleLabel"), LONGEST_QUESTION), "Titre"),
        "titlePlaceholder": text(sent.get("titlePlaceholder"), LONGEST_HINT),
        "fields": questions,
        "nameTemplate": or_usual(text(sent.get("nameTemplate"), LONGEST_NAME_TEMPLATE), "{title}"),
        "starterMessage": text(sent.get("starterMessage"), LONGEST_FIRST_MESSAGE),
        "archiveMinutes": one_of_numbers(&ARCHIVE_MINUTES, sent.get("archiveMinutes"), 1440),
        "slowmodeSeconds": one_of_numbers(&SLOWMODE_SECONDS, sent.get("slowmodeSeconds"), 0),
        "maxOpenPerMember": whole(sent.get("maxOpenPerMember"), 0.0, MOST_OPEN_BY_MEMBER, 0),
        "cooldownSeconds": whole(sent.get("cooldownSeconds"), 0.0, LONGEST_COOLDOWN, 0),
        "allowedRoleIds": discord_ids(sent.get("allowedRoleIds"), MOST_ROLES),
        "mentionRoleIds": discord_ids(sent.get("mentionRoleIds"), MOST_ROLES),
        "forumTagIds": tags_set,
        "forumChoiceTagIds": tags_offered(sent),
        "resolvedTagId": discord_id(sent.get("resolvedTagId")).filter(|_| is_forum),
        "joinRequests": target == "private" && sent.get("joinRequests") == Some(&Value::Bool(true)),
        "claimAfterDays": whole(sent.get("claimAfterDays"), 0.0, MOST_DAYS_BEFORE_CLAIM, 0),
    });
    let aim = Aim {
        label: label.to_string(),
        target,
        channel_id: channel_id.map(str::to_string),
    };
    Ok((checked, aim))
}

/// An `https` address without a space in it, `Err` for another text.
fn image_address(sent: Option<&Value>) -> Result<Option<String>, Wrong> {
    let address = sent.and_then(Value::as_str).unwrap_or_default().trim();
    if address.is_empty() {
        return Ok(None);
    }
    let after_scheme = address
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .map(|_| &address[8..]);
    let is_right = after_scheme
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
        && length(address) <= LONGEST_IMAGE_ADDRESS;
    if is_right {
        Ok(Some(address.to_string()))
    } else {
        Err(Wrong::ImageAddress)
    }
}

fn colour(sent: Option<&Value>) -> String {
    let is_hex = |colour: &&str| {
        colour.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    };
    let sent = sent.and_then(Value::as_str).filter(is_hex);
    sent.map_or_else(|| USUAL_COLOUR.to_string(), str::to_ascii_lowercase)
}

/// The checked buttons of a panel, with what each aims at.
pub(super) fn buttons_in(sent: &[Value]) -> Result<(Vec<Value>, Vec<Aim>), Wrong> {
    if sent.is_empty() {
        return Err(Wrong::NoButton);
    }
    if sent.len() > MOST_BUTTONS {
        return Err(Wrong::TooManyButtons);
    }
    let mut ids = Vec::new();
    let checked = sent.iter().map(|sent| button(sent, &mut ids));
    let checked = checked.collect::<Result<Vec<_>, Wrong>>()?;
    Ok(checked.into_iter().unzip())
}

pub(super) fn panel_in(body: &Value) -> Result<Panel, Wrong> {
    let name = text(body.get("name"), LONGEST_NAME);
    if name.is_empty() {
        return Err(Wrong::NameMissing);
    }
    let title = text(body.get("title"), LONGEST_TITLE);
    if title.is_empty() {
        return Err(Wrong::TitleMissing);
    }
    let image_url = image_address(body.get("imageUrl"))?;

    let sent_buttons = body.get("buttons").and_then(Value::as_array);
    let sent_buttons = sent_buttons.map(Vec::as_slice).unwrap_or_default();
    let (buttons, aims) = buttons_in(sent_buttons)?;

    // An empty description is one: only a missing one takes the usual text.
    let description = match body.get("description").and_then(Value::as_str) {
        Some(description) => cut(description.trim(), LONGEST_DESCRIPTION),
        None => USUAL_DESCRIPTION,
    };
    Ok(Panel {
        name: name.to_string(),
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
        title: title.to_string(),
        description: description.to_string(),
        colour: colour(body.get("color")),
        image_url,
        log_channel_id: discord_id(body.get("logChannelId")).map(str::to_string),
        buttons: Value::Array(buttons),
        aims,
    })
}
