//! `PATCH /archipelago/config`: the size of the next seas and the channel of the
//! announcements. Each server of a network has its own.
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use super::{enter_to_manage, note, refused, rules::Size};
use crate::answer_of;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_discord::server_content::channels;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_games::archipelago_config::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    /// Of the next seas: the one under way keeps its own.
    sea_size: Size,
    /// `None` for the channel the members play in.
    announce_channel_id: Option<String>,
}

impl From<Model> for Settings {
    fn from(row: Model) -> Self {
        Self {
            sea_size: Size::named(&row.sea_size).unwrap_or_default(),
            announce_channel_id: row.announce_channel_id,
        }
    }
}

/// A server that never chose plays with the usual ones.
pub(super) async fn of_server(db: &ADb, guild_id: &str) -> Result<Settings, DbErr> {
    let row = search!(Entity => GuildId eq guild_id).first(db).await?;
    Ok(row.map(Settings::from).unwrap_or_default())
}

/// What is sent, a field left out staying as it is. `None` when a value is wrong or
/// nothing is to change.
fn changes_in(sent: &Value) -> Option<ActiveModel> {
    let mut row = <ActiveModel as Default>::default();
    if let Some(size) = sent.get("seaSize") {
        let size = size.as_str().and_then(Size::named)?;
        row.sea_size = Set(size.name().to_string());
    }
    if let Some(channel) = sent.get("announceChannelId") {
        row.announce_channel_id = Set(match channel {
            Value::Null => None,
            Value::String(id) if is_discord_id(id) => Some(id.clone()),
            _ => return None,
        });
    }
    (row.sea_size.is_set() || row.announce_channel_id.is_set()).then_some(row)
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter_to_manage(db, &member).await?;
    let Some(mut row) = changes_in(&body) else {
        return Err(Failure::named(WRONG, "arc_bad_settings", &[]));
    };
    if let Set(Some(channel_id)) = &row.announce_channel_id
        && !channels::is_of_server(channel_id, guild_id).await?
    {
        let why = "api.archipelago_channel_missing";
        return Err(refused(WRONG, why, "arc_channel_missing"));
    }

    row.guild_id = Set(guild_id.to_string());
    let saved = Settings::from(create_or_change(db, row, &[Column::GuildId]).await?);

    let details = format!(
        "Taille des mers : {}, salon d'annonces : {}.",
        saved.sea_size.name(),
        saved
            .announce_channel_id
            .as_deref()
            .unwrap_or("salon de jeu"),
    );
    let action = "Mise à jour configuration L'Archipel";
    note(db, &member, action, &details).await;
    forget_server_at_once(&engine, guild_id).await;
    Ok(answer_of("config", saved))
}
