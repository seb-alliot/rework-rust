//! A form: what it asks, and how long it takes to fill in.
use runique::{prelude::serde_json::Value, prelude::*, utils::aliases::ADb};

use super::{
    super::page::{ACCENT, Description, picture_of, said},
    is_id, name_of,
};
use entities_questionnaires::custom_form;
use guild_core::language::chosen;
use guild_custom_forms::appearance;

pub async fn form(db: &ADb, path: &str, id: &str) -> Result<Option<Description>, DbErr> {
    if !is_id(id) {
        return Ok(None);
    }
    let Some(form) = custom_form::Entity::find_by_id(id).one(db).await? else {
        return Ok(None);
    };
    let lang = chosen(db, &form.guild_id).await;
    let guild = name_of(&form.guild_id).await;
    let written = |text: Option<&str>| {
        let text = text.map(str::trim).filter(|text| !text.is_empty())?;
        Some(text.to_string())
    };
    let of_form = |key| written(form.structure.get(key).and_then(Value::as_str));

    let name = of_form("title").unwrap_or_else(|| form.name.clone());
    let text = written(form.description.as_deref()).or_else(|| of_form("description"));
    let text = text.unwrap_or_else(|| {
        let (questions, minutes) = length_of(&form.structure);
        let (questions, minutes) = (questions.to_string(), minutes.to_string());
        let values = [("count", questions.as_str()), ("minutes", minutes.as_str())];
        said(&lang, "og_form_desc", &values)
    });
    let theme = appearance::theme(form.theme.as_ref());
    let accent = theme
        .as_ref()
        .and_then(|theme| in_hexadecimal(theme.get("accentColor")?.as_str()?));
    let title = format!("{name} · {guild}");
    let version = form.updated_at.and_utc().timestamp_millis().to_string();
    Ok(Some(Description {
        text,
        picture: Some(picture_of(path, &version)),
        picture_text: title.clone(),
        title,
        accent: accent.unwrap_or_else(|| ACCENT.to_string()),
        author: Some(guild),
        is_listed: form.is_active,
        ..Description::usual(lang)
    }))
}

/// How many questions a form asks, and the minutes they take: two for a long
/// answer, one for another. Linking an account isn't a question.
fn length_of(structure: &Value) -> (usize, usize) {
    let kinds: Vec<&str> = structure
        .get("fields")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|field| {
            field
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
        })
        .filter(|kind| *kind != "discord_connect")
        .collect();
    let long = kinds.iter().filter(|kind| **kind == "paragraph").count();
    (kinds.len(), Ord::max(1, kinds.len() + long))
}

/// `#rgb`, `#rrggbb` or `rgb(…)` as `#rrggbb`, the only one networks read.
fn in_hexadecimal(colour: &str) -> Option<String> {
    let colour = colour.trim();
    if let Some(digits) = colour.strip_prefix('#') {
        if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        let digits = digits.to_ascii_lowercase();
        return match digits.len() {
            6 => Some(format!("#{digits}")),
            3 => {
                let doubled: String = digits.chars().flat_map(|digit| [digit, digit]).collect();
                Some(format!("#{doubled}"))
            }
            _ => None,
        };
    }
    let parts = colour
        .strip_prefix("rgba(")
        .or_else(|| colour.strip_prefix("rgb("))?;
    let mut parts = parts
        .split([',', ')'])
        .map(|part| part.trim().parse::<u32>());
    let mut next = || Some(Ord::min(255, parts.next()?.ok()?));
    let (red, green, blue) = (next()?, next()?, next()?);
    Some(format!("#{red:02x}{green:02x}{blue:02x}"))
}
