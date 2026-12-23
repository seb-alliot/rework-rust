//! What links the cell to the members: the resources it gives, the messages
//! that worry it, and the texts of its message in a channel.
use reqwest::Url;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::Lang};

use super::{
    Cell,
    customization::{objects, trimmed},
};
use crate::{
    cache::server_language,
    common::{format::iso_date, response::Failure},
    discord::identities,
    entities::wellbeing_distress_signal as signal,
    guild::{access::InGuild, language},
};

const MOST_RESOURCES: usize = 10;
const MOST_SIGNALS: u64 = 50;

/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

/// The models of the message, and the text of each one.
const PANELS: [(&str, &str); 4] = [
    ("listening", "bot.wbc_panel_text"),
    ("short", "bot.wbc_panel_text_short"),
    ("staff", "bot.wbc_panel_text_staff"),
    ("anonymous", "bot.wbc_panel_text_anonymous"),
];

/// `GET /wellbeing/resources`.
pub async fn read_resources(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team_or_director(&engine.db, member).await?;
    let resources: Vec<Value> = cell
        .config
        .iter()
        .flat_map(|config| objects(&config.resources))
        .filter_map(resource)
        .take(MOST_RESOURCES)
        .collect();
    Ok(Json(json!({ "resources": resources })).into_response())
}

/// `None` for one without a name.
fn resource(raw: &Map<String, Value>) -> Option<Value> {
    let locale = raw.get("locale").and_then(Value::as_str);
    let locale = locale
        .filter(|locale| locale.len() == 2 && locale.bytes().all(|byte| byte.is_ascii_lowercase()));
    // A link is sent to members: only to a web page.
    let url = trimmed(raw.get("url"), 300)
        .filter(|url| Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https")));
    Some(json!({
        "label": trimmed(raw.get("label"), 80)?,
        "phone": trimmed(raw.get("phone"), 30),
        "url": url,
        "description": trimmed(raw.get("description"), 200),
        "locale": locale,
    }))
}

/// `GET /wellbeing/signals`: the messages to look at, by their link, never
/// their text. One of the member's own stays hidden from them.
pub async fn read_signals(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let guild_id = cell.guild_id();
    let signals = signal::Entity::find()
        .filter(signal::Column::GuildId.eq(guild_id))
        .filter(signal::Column::HandledAt.is_null())
        .filter(signal::Column::UserId.ne(cell.user_id()))
        .order_by_desc(signal::Column::CreatedAt)
        .limit(MOST_SIGNALS)
        .all(db)
        .await?;
    let authors: HashSet<&str> = signals
        .iter()
        .map(|signal| signal.user_id.as_str())
        .collect();
    let authors: Vec<&str> = authors.into_iter().collect();
    let names = identities::of_members(db, guild_id, &authors, PICTURE).await?;
    let signals: Vec<Value> = signals
        .iter()
        .map(|signal| {
            let name = names.get(&signal.user_id).map(|who| who.name.as_str());
            let (channel, message) = (&signal.channel_id, &signal.message_id);
            json!({
                "id": signal.id,
                "userId": signal.user_id,
                "userName": name.unwrap_or(&signal.user_id),
                "url": format!("https://discord.com/channels/{guild_id}/{channel}/{message}"),
                "createdAt": iso_date(&signal.created_at),
            })
        })
        .collect();
    Ok(Json(json!({ "signals": signals })).into_response())
}

/// `GET /wellbeing/report-panel/templates`: in the server's language.
pub async fn read_panels(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let chosen = server_language::chosen(&engine, cell.guild_id()).await;
    let lang: Lang = language::spoken(cell.guild_id(), chosen.as_deref()).await;
    let templates: Vec<Value> = PANELS
        .iter()
        .map(|(id, text)| json!({ "id": id, "text": lang.get(text) }))
        .collect();
    Ok(Json(json!({ "templates": templates })).into_response())
}
