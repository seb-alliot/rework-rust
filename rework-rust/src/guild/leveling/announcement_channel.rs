//! `POST /leveling/level-up-channel`: the channel the levels are announced in, made
//! and picked in one click.
use runique::{prelude::*, translation::t};

use super::{LEVELING, settings::usual_settings};
use base_cache::shared_with_bot::{forget_key, forget_server_at_once};
use base_database::db::create_or_change;
use base_discord::server_content::server;
use base_web::response::Failure;
use entities_progression::level_config::{ActiveModel, Column, Entity};
use guild_core::{
    access::Own,
    announcement_channel::{self, Wanted},
    features::sections::Sections,
    journal,
    provisioning::{UnderWay, check_not_in_a_row},
};

/// What the settings hold instead of a channel: the level is told in private.
const IN_PRIVATE: &str = "DM";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelAnswer {
    pub channel_id: String,
    pub name: String,
    pub created: bool,
    pub level_up_message: String,
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

pub async fn make(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    check_not_in_a_row(&member)?;
    Sections::of(db, &member, LEVELING).await?;
    // The rules of the section aren't enough here: it makes a channel.
    if !member.access.can_manage_settings() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.level_channel_forbidden",
        ));
    }
    if server::server(guild_id).await?.is_none() {
        let why = "api.ticket_setup_server_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    }
    let key = format!("leveling-channel:{guild_id}");
    let Some(_under_way) = UnderWay::start(&key) else {
        return Err(refused(StatusCode::CONFLICT, "api.channel_being_made"));
    };

    let settings = search!(Entity => GuildId eq guild_id)
        .first(db)
        .await?
        .unwrap_or_else(|| usual_settings(guild_id));
    let known = settings.level_up_channel_id.as_deref();
    let known = known.filter(|id| *id != IN_PRIVATE);
    let wanted = Wanted {
        name: "bot.setup_channel_leveling",
        reason: "bot.setup_reason_leveling",
    };
    let channel = announcement_channel::keep_or_make(&engine, &member, &key, known, wanted).await?;
    let mut message = settings.level_up_message;
    if channel.created {
        // The usual message is written down with the channel: an empty field wouldn't
        // tell what is going to be posted.
        message = match message.trim() {
            "" => {
                let usual = "bot.leveling_levelup_default_message";
                channel.lang.get(usual).into_owned()
            }
            written => written.to_string(),
        };
        // Saved at once: a channel nothing names would stay there for good.
        let row = ActiveModel {
            guild_id: Set(guild_id.to_string()),
            level_up_channel_id: Set(Some(channel.id.clone())),
            level_up_message: Set(message.clone()),
            ..Default::default()
        };
        create_or_change(db, row, &[Column::GuildId]).await?;
        forget_key(&engine, &format!("guild:{guild_id}:level_config")).await;
        forget_server_at_once(&engine, guild_id).await;
        announcement_channel::pause(&engine, &member, &key).await;
        let entry = journal::Entry {
            module: "Leveling",
            action: "Création du salon d'annonce des niveaux",
            details: &format!("Salon créé : #{}", channel.name),
            kind: "Manuel",
            channel_id: Some(&channel.id),
        };
        journal::note(db, &member, entry).await;
    }
    Ok(Json(ChannelAnswer {
        channel_id: channel.id,
        name: channel.name,
        created: channel.created,
        level_up_message: message,
    })
    .into_response())
}
