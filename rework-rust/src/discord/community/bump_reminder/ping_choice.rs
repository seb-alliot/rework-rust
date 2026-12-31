//! `/bump-ping`: whether the reminder notifies the member who bumped last. It is sent
//! either way.
use runique::{prelude::*, translation::Lang};

use base_database::db::{create_or_change, now};
use base_discord::{
    requests::messages::Message,
    server_content::{commands, server},
};
use base_discord_people::new_profiles::profile_of;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::CommandCall,
};
use entities_servers::member_profile::{ActiveModel, Column, Entity};
use guild_core::{network::data_server, user::access};

const DISABLE: &str = "disable";
const ENABLE: &str = "enable";

pub async fn choose(call: &CommandCall) -> Result<(), Failed> {
    let lang = call.lang;
    let Some(guild_id) = &call.guild_id else {
        let refusal = said(lang, "bumpping_guild_only");
        return call.answer_privately(&Message::text(refusal)).await;
    };
    call.answer_later_privately().await?;
    let refuses = call.path() == [DISABLE];
    if call.settings.is_none() {
        // A profile belongs to a server the database knows.
        access::record(&call.engine.db, &[guild_id.as_str()]).await?;
    }
    keep(&call.engine.db, guild_id, &call.user_id, refuses).await?;
    let done = if refuses {
        let command = shown(guild_id, ENABLE, lang).await;
        said_with(lang, "bumpping_disabled", &[("command", &command)])
    } else {
        said(lang, "bumpping_enabled")
    };
    call.edit_answer(&Message::text(done)).await
}

async fn keep(db: &ADb, guild_id: &str, user_id: &str, refuses: bool) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let changed = Entity::update_many()
        .set(ActiveModel {
            bump_reminder_ping_opt_out: Set(refuses),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    if changed.rows_affected > 0 {
        return Ok(());
    }
    // Without an answer from Discord, the profile has no name until the member is next
    // seen.
    let member = server::ask_member(guild_id, user_id).await.ok().flatten();
    let mut profile = member
        .map(|member| profile_of(guild_id, &member))
        .unwrap_or_default();
    profile.guild_id = Set(data_id);
    profile.user_id = Set(user_id.to_string());
    profile.bump_reminder_ping_opt_out = Set(refuses);
    create_or_change(db, profile, &[Column::GuildId, Column::UserId]).await?;
    Ok(())
}

/// Whether the member takes being notified: yes, unless they said no. When it can't be
/// read, nobody who refused is disturbed.
pub async fn accepts(db: &ADb, guild_id: &str, user_id: &str) -> bool {
    let data_id = data_server(db, guild_id).await;
    let refuses = Entity::find()
        .select_only()
        .column(Column::BumpReminderPingOptOut)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(user_id))
        .into_tuple::<bool>()
        .one(db)
        .await;
    match refuses {
        Ok(refuses) => refuses != Some(true),
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "choix de mention du bump illisible");
            false
        }
    }
}

/// `/bump-ping disable`, clickable when Discord gives its identifier.
pub async fn shown_to_refuse(guild_id: &str, lang: Lang) -> String {
    shown(guild_id, DISABLE, lang).await
}

async fn shown(guild_id: &str, sub: &str, lang: Lang) -> String {
    match commands::id_of(guild_id, "bump-ping").await {
        Ok(Some(id)) => format!("</bump-ping {sub}:{id}>"),
        _ => {
            let name = said(lang, "bumpping_name");
            let sub = said(lang, &format!("bumpping_{sub}_name"));
            format!("/{name} {sub}")
        }
    }
}
