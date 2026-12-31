//! The captcha pressed on a keypad. The keys are mixed again at each attempt, and a button
//! only names its place: reading the message gives neither the code nor the symbols.
// Bot: captchaKeypad.ts.
mod pressed;

pub use pressed::press;

use super::{
    Captcha,
    challenge::PICTURE,
    chance::{SYMBOLS, place_in},
};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use discord_shared::{checks::failures::Failed, screens::panels::PRIMARY};
use entities_protection::captcha_session::Model as Session;
use guild_moderation::bot_texts::said;

/// The session and the key follow.
pub const PRESSED: &str = "kpcaptcha:";
const ERASE: &str = "x";

pub const CODE_LENGTH: usize = 5;
/// Three rows of four: the fourth erases.
const KEYS: usize = 12;
const KEYS_BY_ROW: usize = 4;

#[derive(Clone, Copy)]
enum Key {
    At(usize),
    Erase,
}

/// The session a button is of, and its key.
fn read(custom_id: &str) -> Option<(&str, Key)> {
    let mut parts = custom_id.strip_prefix(PRESSED)?.split(':');
    let session_id = parts.next().filter(|id| !id.is_empty())?;
    let key = match parts.next()? {
        ERASE => Key::Erase,
        place => Key::At(place.parse().ok().filter(|place| *place < KEYS)?),
    };
    Some((session_id, key))
}

/// The symbols of the code among others, each once, in any order.
pub fn mixed_for(code: &str) -> Result<String, Failed> {
    let mut keys: Vec<char> = Vec::with_capacity(KEYS);
    for symbol in code.chars() {
        if !keys.contains(&symbol) {
            keys.push(symbol);
        }
    }
    let others = SYMBOLS.iter().map(|symbol| char::from(*symbol));
    let mut others: Vec<char> = others.filter(|symbol| !keys.contains(symbol)).collect();
    while keys.len() < KEYS && !others.is_empty() {
        keys.push(others.swap_remove(place_in(others.len())?));
    }
    for last in (1..keys.len()).rev() {
        keys.swap(last, place_in(last + 1)?);
    }
    Ok(keys.into_iter().collect())
}

/// What is typed once the key is pressed; `None` for a key the keypad doesn't have.
fn typed_with(session: &Session, key: Key) -> Option<String> {
    let mut typed = session.input.clone();
    match key {
        Key::Erase => {
            typed.pop();
        }
        Key::At(place) => {
            let symbol = session.keypad.as_deref()?.chars().nth(place)?;
            if typed.len() < session.code.len() {
                typed.push(symbol);
            }
        }
    }
    Some(typed)
}

/// The challenge with what is typed so far, and why the last code was refused.
pub fn shown(captcha: &Captcha<'_>, session: &Session, refusal: Option<&str>) -> Message {
    let (lang, settings) = (captcha.lang, captcha.settings);
    let (typed, length) = (session.input.len(), session.code.len());
    let values = [
        ("member", format!("<@{}>", session.user_id)),
        ("length", length.to_string()),
        ("minutes", settings.captcha_timeout_minutes.to_string()),
        ("attempts", settings.captcha_max_attempts.to_string()),
    ];
    let values = values
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let progress = "●".repeat(typed) + &"○".repeat(length.saturating_sub(typed));
    let progress = said(lang, "captcha_kp_progress", &[("progress", &progress)]);
    let asked = said(lang, "captcha_kp_desc", &values);
    let mut description = format!("{asked}\n\n**{progress}**");
    if let Some(refusal) = refusal {
        description.push_str("\n\n");
        description.push_str(refusal);
    }
    Message::embed(Embed {
        title: said(lang, "captcha_kp_title", &[]),
        description: Some(description),
        color: PRIMARY,
        image: Some(PICTURE.to_string()),
        footer: Some(said(lang, "captcha_kp_footer", &[])),
        ..Embed::default()
    })
    .with_components(rows(session, said(lang, "captcha_kp_erase", &[])))
}

fn rows(session: &Session, erase: String) -> Vec<Component> {
    let name = |key: &str| format!("{PRESSED}{}:{key}", session.id);
    let symbols = session.keypad.as_deref().unwrap_or_default().chars();
    let keys: Vec<Button> = symbols
        .enumerate()
        .map(|(place, symbol)| Button::new(Style::Secondary, name(&place.to_string()), symbol))
        .collect();
    let mut rows: Vec<Component> = keys
        .chunks(KEYS_BY_ROW)
        .map(|row| Component::buttons(row.to_vec()))
        .collect();
    let erase = Button::new(Style::Danger, name(ERASE), erase)
        .with_emoji("⌫")
        .disabled(session.input.is_empty());
    rows.push(Component::buttons(vec![erase]));
    rows
}
