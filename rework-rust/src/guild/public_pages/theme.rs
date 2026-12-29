//! `/public-theme`: the look a server gives all its public pages. It is
//! served as it is to visitors without an account: only the keys known stay,
//! with values within bounds.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{axum::http::HeaderMap, prelude::*, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::{create_or_change, read_column};
use base_discord_people::identities;
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, JsonBody, VisitorIp},
    response::Failure,
};
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    journal::{self, Entry},
    public_page::{admit, admit_a_page, known_id},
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

/// Each public page of a server reads it once.
static READS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(60, 60));

const ICON_SIZE: u16 = 128;

/// The theme kept for the server `guild_id`.
async fn kept(db: &ADb, guild_id: &str) -> Result<Option<Map<String, Value>>, DbErr> {
    let kept = read_column::<guild::Entity, Option<Value>>(
        db,
        guild::Column::PublicTheme,
        (guild::Column::Id, guild_id),
    )
    .await?
    .flatten();
    Ok(cleaned(kept.as_ref()))
}

/// What a public page needs to look like its server.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicLook {
    theme: Option<Map<String, Value>>,
    guild_name: Option<String>,
    guild_icon: Option<String>,
}

/// `GET /api/public/guilds/{guild_id}/theme`: the look of the server's public
/// pages, for any of them.
pub async fn read_public(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    Path(GuildInPath { guild_id }): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let guild_id = known_id(guild_id)?;
    admit_a_page(&headers)?;
    admit(&READS, &visitor, "api.too_many_requests_retry_minute")?;
    let (theme, server) = tokio::join!(
        kept(&engine.db, &guild_id),
        identities::of_server(&guild_id, ICON_SIZE)
    );
    let (guild_name, guild_icon) = server.unzip();
    let look = PublicLook {
        theme: theme?,
        guild_name,
        guild_icon: guild_icon.flatten(),
    };
    Ok(Json(look).into_response())
}

/// `GET /public-theme`: the theme kept, `null` for the usual look.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let theme = kept(&engine.db, &member.guild_id).await?;
    Ok(Json(json!({ "theme": theme })).into_response())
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
