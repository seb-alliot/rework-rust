//! `POST /backups`: the server read on Discord and Kotbo's settings, kept together.
mod messages;
mod server_parts;

use runique::prelude::serde_json::{self, Value};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{ListedBackup, backup_as_json, enter, kotbo_settings, note, saved_server::SavedServer};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::server::read_again;
use base_discord_people::identities::icon_of;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values;
use entities_settings::server_backup::{ActiveModel, Entity, Model};
use guild_core::{access::InGuild, free_plan, hold_server};

/// How many a server on the free plan keeps.
const FREE_LIMIT: (&str, u64) = ("bot.x10_freequota_label_backups", 2);
const USUAL_DAYS: i64 = 15;

/// What goes in a copy.
struct Wanted {
    name: String,
    description: String,
    messages: bool,
    members: bool,
    roles: bool,
    channels: bool,
    emojis: bool,
    stickers: bool,
    kotbo: bool,
    /// How old the messages may be.
    days: i64,
}

impl Wanted {
    /// Everything but the messages, unless `body` says otherwise.
    fn read(body: &Value) -> Self {
        let part = |name: &str, usual: bool| match &body[name] {
            Value::Null => usual,
            sent => sent_values::is_truthy(sent),
        };
        let text = |name: &str| body[name].as_str().unwrap_or_default().to_string();
        let days = sent_values::number(body.get("messagesDays")).map(|days| days.floor() as i64);
        // As without any.
        let days = days.filter(|days| *days != 0);
        Self {
            name: text("name"),
            description: text("description"),
            messages: part("includeMessages", false),
            members: part("includeMembers", true),
            roles: part("includeRoles", true),
            channels: part("includeChannels", true),
            emojis: part("includeEmojis", true),
            stickers: part("includeStickers", true),
            kotbo: part("includeKotbo", true),
            days: days.unwrap_or(USUAL_DAYS).clamp(1, 365),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedAnswer<'a> {
    #[serde(flatten)]
    backup: ListedBackup<'a>,
    hidden_channels_count: usize,
}

/// `POST /backups`
pub async fn create_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let (backup, hidden_channels_count) = create(&engine, &member, &body).await?;
    Ok(Json(CreatedAnswer {
        backup: backup_as_json(&backup),
        hidden_channels_count,
    })
    .into_response())
}

/// Keeps a copy of the server; gives it with how many channels the bot couldn't see.
pub async fn create(
    engine: &AEngine,
    member: &InGuild,
    body: &Value,
) -> Result<(Model, usize), Failure> {
    enter(member).await?;
    if !sent_values::is_truthy(body) {
        let why = t("api.backup_unreadable");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    check_room(db, db, guild_id).await?;
    let wanted = Wanted::read(body);
    let (saved, row) = copy(db, member, &wanted).await?;

    // Reading the server takes long: another copy may have been kept meanwhile.
    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    check_room(db, &transaction, guild_id).await?;
    let backup = row.insert(&transaction).await?;
    transaction.commit().await?;

    forget_server_at_once(engine, guild_id).await;
    let name = if wanted.name.is_empty() {
        "Sans nom".to_string()
    } else {
        wanted.name.clone()
    };
    let description = if wanted.description.is_empty() {
        "Aucune"
    } else {
        &wanted.description
    };
    let details = format!(
        "Nom: {name} | Description: {description} | Messages: {} | Membres: {} | Rôles: {} | \
         Salons: {} | Émojis: {} | Stickers: {}",
        wanted.messages,
        wanted.members,
        wanted.roles,
        wanted.channels,
        wanted.emojis,
        wanted.stickers
    );
    note(db, member, "Création sauvegarde", name, &details).await;
    Ok((backup, saved.hidden_channels()))
}

/// Refuses one copy more than the plan of the server allows.
async fn check_room<C: ConnectionTrait>(
    db: &ADb,
    connection: &C,
    guild_id: &str,
) -> Result<(), Failure> {
    if !free_plan::is_on(db, guild_id).await? {
        return Ok(());
    }
    let kept = search!(Entity => GuildId eq guild_id, IsPreset eq false)
        .into_select()
        .count(connection)
        .await?;
    if kept >= FREE_LIMIT.1 {
        return Err(free_plan::over_limit(db, guild_id, FREE_LIMIT).await);
    }
    Ok(())
}

/// The server as `wanted`, and the row that keeps it.
async fn copy(
    db: &ADb,
    member: &InGuild,
    wanted: &Wanted,
) -> Result<(SavedServer, ActiveModel), Failure> {
    let guild_id = member.guild_id.as_str();
    let server = read_again(guild_id).await?;
    let Some(server) = (*server).as_ref() else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let mut saved = SavedServer::default();
    if wanted.roles {
        saved.roles = server_parts::roles(server);
    }
    if wanted.channels {
        saved.channels = server_parts::channels(server).await?;
    }
    if wanted.members {
        saved.members = server_parts::members(guild_id).await?;
    }
    if wanted.emojis {
        saved.emojis = server_parts::emojis(guild_id).await?;
    }
    if wanted.stickers {
        saved.stickers = server_parts::stickers(guild_id).await?;
    }
    if wanted.messages {
        saved.messages = Some(messages::latest(server, wanted.days).await);
    }
    if wanted.kotbo {
        saved.kotbo = Some(kotbo_settings::read(db, guild_id).await?);
    }
    let count = |number: usize| Set(i32::try_from(number).unwrap_or(i32::MAX));
    let visible = saved.channels.len() - saved.hidden_channels();
    let row = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(wanted.name.clone()),
        description: Set(Some(wanted.description.clone())),
        data: Set(serde_json::to_value(&saved)?),
        include_messages: Set(wanted.messages),
        include_members: Set(wanted.members),
        include_roles: Set(wanted.roles),
        include_channels: Set(wanted.channels),
        include_emojis: Set(wanted.emojis),
        include_stickers: Set(wanted.stickers),
        created_by_user_id: Set(member.session.user_id.clone()),
        created_by_username: Set(member.session.username.clone()),
        created_by_tag: Set(Some("0000".to_string())),
        server_name: Set(server.name.clone()),
        server_icon: Set(icon_of(server, 256)),
        size_bytes: count(serde_json::to_vec(&saved)?.len()),
        roles_count: count(saved.roles.len()),
        channels_count: count(visible),
        members_count: count(saved.members.len()),
        messages_count: count(saved.messages.as_ref().map_or(0, Vec::len)),
        emojis_count: count(saved.emojis.len()),
        stickers_count: count(saved.stickers.len()),
        ..Default::default()
    };
    Ok((saved, row))
}
