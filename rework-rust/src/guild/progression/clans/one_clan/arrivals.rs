//! The clan of who joins the server.
// Bot: clanService.ts, `autoAssignClanOnJoin`.
use runique::{prelude::*, sea_orm::Condition};

use super::{Rules, align};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::server_part::ServerPart;
use base_discord::{
    members::roles,
    server_content::server::{ask_member, ask_role_sizes, server},
};
use base_web::response::Failure;
use entities_sanctions::linked_account::{self as link, LinkedAccountStatus};
use guild_core::{journal, language::spoken_on, network::data_server};
use guild_progression::clans::{member_points::clan_among, of_server};

/// Gives the newcomer the clan of their other account; else the smallest one, on the
/// servers that give one to who joins.
pub async fn give_on_arrival(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), Failure> {
    let rules = Rules::of_server(db, guild_id).await?;
    let Some(rules) = rules.filter(|rules| rules.clans_enabled) else {
        return Ok(());
    };
    let data_id = data_server(db, guild_id).await;
    if let Some((first, second)) = link_of(db, &data_id, user_id).await? {
        return align(db, guild_id, &first, &second).await;
    }
    if !rules.clan_auto_assign_on_join {
        return Ok(());
    }

    let clans = of_server(db, &data_id).await?;
    let Some(member) = ask_member(guild_id, user_id).await? else {
        return Ok(());
    };
    if clans.is_empty() || member.user.bot || clan_among(&clans, &member).is_some() {
        return Ok(());
    }
    let (server, sizes) = tokio::try_join!(server(guild_id), ask_role_sizes(guild_id))?;
    let Some(server) = &*server else {
        return Ok(());
    };
    // A clan whose role is gone would always be the smallest.
    let there = clans
        .iter()
        .filter(|clan| server.role(&clan.role_id).is_some());
    let smallest = there.min_by_key(|clan| sizes.get(&clan.role_id).copied().unwrap_or(0));
    let Some(clan) = smallest else {
        return Ok(());
    };
    let lang = spoken_on(db, guild_id).await;
    let reason = lang.get("bot.x3_clan_autojoin_reason");
    roles::give(guild_id, user_id, &clan.role_id, &reason).await?;

    let details = format!(
        "Clan \"{}\" attribué automatiquement à {} à son arrivée sur le serveur.",
        clan.name,
        member.user.tag()
    );
    let entry = journal::Entry {
        module: "Clans",
        action: "Attribution automatique de clan",
        details: &details,
        kind: "Automatique",
        channel_id: None,
    };
    let who = "Système (Auto-assignation)".to_owned();
    journal::note_from(db, guild_id, who, entry).await;
    tell_pages(guild_id, live_updates::CLANS);
    Ok(())
}

/// Both accounts of a confirmed link of the member.
async fn link_of(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Option<(String, String)>, DbErr> {
    let is_theirs = Condition::any()
        .add(link::Column::User1Id.eq(user_id))
        .add(link::Column::User2Id.eq(user_id));
    search!(link::Entity => GuildId eq data_id, Status eq LinkedAccountStatus::Validated)
        .filter(is_theirs)
        .into_select()
        .select_only()
        .columns([link::Column::User1Id, link::Column::User2Id])
        .into_tuple()
        .one(db)
        .await
}
