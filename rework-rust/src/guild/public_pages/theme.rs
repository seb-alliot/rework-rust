//! `/public-theme`: the look a server gives all its public pages. It is
//! served as it is to visitors without an account: only the keys known stay,
//! with values within bounds.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::{create_or_change, read_column},
        web::{request::JsonBody, response::Failure, sent_values::cut_text},
    },
};
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    journal::{self, Entry},
};
use guild_custom_forms::appearance;

/// The fonts the dashboard ships: fewer than those the forms may load.
const FONTS: [&str; 4] = ["Inter", "Outfit", "Manrope", "JetBrains Mono"];
const BACKGROUNDS: [&str; 3] = ["plain", "grid", "glow"];
const DENSITIES: [&str; 2] = ["comfortable", "compact"];
const LONGEST_TITLE: usize = 80;
/// The keys of a theme, in the order the bot writes them in the journal.
const KEYS: [&str; 14] = [
    "bannerUrl",
    "logoUrl",
    "accentColor",
    "backgroundColor",
    "cardColor",
    "textColor",
    "fontFamily",
    "borderRadius",
    "glass",
    "welcomeText",
    "background",
    "density",
    "siteTitle",
    "customCss",
];

/// `GET /public-theme`: the theme kept, `null` for the usual look.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let kept = read_column::<guild::Entity, Option<Value>>(
        &engine.db,
        guild::Column::PublicTheme,
        (guild::Column::Id, &member.guild_id),
    )
    .await?
    .flatten();
    Ok(Json(json!({ "theme": cleaned(kept.as_ref()) })).into_response())
}

/// `PUT /public-theme`, for administrators: `{ theme }`, or nothing to go
/// back to the usual look.
pub async fn save_theme(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let theme = cleaned(sent.get("theme"));

    let row = guild::ActiveModel {
        id: Set(member.guild_id.clone()),
        public_theme: Set(theme.clone().map(Value::Object)),
        ..Default::default()
    };
    create_or_change(db, row, &[guild::Column::Id]).await?;
    let details = match &theme {
        Some(theme) => {
            let keys: Vec<&str> = KEYS
                .iter()
                .copied()
                .filter(|key| theme.contains_key(*key))
                .collect();
            format!("Clés : {}", keys.join(", "))
        }
        None => "Retour à l’apparence par défaut.".to_string(),
    };
    let entry = Entry {
        module: "Pages publiques",
        action: if theme.is_some() {
            "Habillage des pages publiques modifié"
        } else {
            "Habillage des pages publiques réinitialisé"
        },
        details: &details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "theme": theme })).into_response())
}

/// The theme sent or kept, with only what a public page may show. `None`
/// when nothing of it stays.
fn cleaned(sent: Option<&Value>) -> Option<Map<String, Value>> {
    let raw = sent?.as_object()?;
    // Colours, `https` links, corners and texts follow the rules of the forms.
    let mut theme = match appearance::theme(sent) {
        Some(Value::Object(theme)) => theme,
        _ => Map::new(),
    };
    theme.remove("confirmationText");

    let chosen = |key: &str, among: &[&str]| {
        raw.get(key)
            .and_then(Value::as_str)
            .filter(|value| among.contains(value))
            .map(Value::from)
    };
    match chosen("fontFamily", &FONTS) {
        Some(font) => theme.insert("fontFamily".to_string(), font),
        None => theme.remove("fontFamily"),
    };
    if let Some(background) = chosen("background", &BACKGROUNDS) {
        theme.insert("background".to_string(), background);
    }
    if let Some(density) = chosen("density", &DENSITIES) {
        theme.insert("density".to_string(), density);
    }
    if let Some(title) = raw.get("siteTitle").and_then(Value::as_str) {
        let title = cut_text(title.trim(), LONGEST_TITLE);
        if !title.is_empty() {
            theme.insert("siteTitle".to_string(), title.into());
        }
    }
    if let Some(css) = appearance::css(raw.get("customCss")) {
        theme.insert("customCss".to_string(), css.into());
    }
    (!theme.is_empty()).then_some(theme)
}
