//! A member given a second clan loses the first: the points go to one clan only, and the
//! sizes would count them in both.
// Bot: events/clanEvents.ts.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    members::roles,
    requests::messages::{Embed, Message},
    server_content::server::Member,
};
use base_discord_people::identities::any_avatar_of;
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    messages::described::AsDescribed,
    module::Heard,
    server::members_before::{changed, missing_from},
};
use guild_core::{
    journal::{self, Entry},
    language::spoken_on,
    network::data_server,
};
use guild_discord_logs::event_channel;
use guild_progression::clans::{KnownClan, ServerClans, of_server};

const BLUE: u32 = 0x3a_86c8;
const PICTURE: u16 = 128;

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberUpdate(update)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    // Before anything is waited for: the next change may follow at once.
    let Some((was, is)) = changed(heard, update).await else {
        return Ok(());
    };
    let gained = missing_from(&was.roles, &is.roles);
    if gained.is_empty() || is.roles.len() < 2 {
        return Ok(());
    }
    let db = &heard.engine.db;
    let settings = ServerClans::of_server(db, guild_id.as_str()).await?;
    if !settings.is_some_and(|settings| settings.clans_enabled) {
        return Ok(());
    }
    let clans = of_server(db, &data_server(db, guild_id).await).await?;
    let Some(member): Option<Member> = update.as_described() else {
        return Err(Failed::Undelivered("membre modifié illisible"));
    };
    let joined = clans.iter().find(|clan| gained.contains(&clan.role_id));
    let Some(joined) = joined else {
        return Ok(());
    };
    let left = clans
        .iter()
        .filter(|clan| clan.id != joined.id && member.has_role(&clan.role_id));
    let left: Vec<&KnownClan> = left.collect();
    if left.is_empty() {
        return Ok(());
    }
    keep_newest(db, guild_id, &member, joined, &left).await
}

async fn keep_newest(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    joined: &KnownClan,
    left: &[&KnownClan],
) -> Result<(), Failed> {
    let lang = spoken_on(db, guild_id).await;
    let text = |name: &str| said(lang, &format!("x1_clanevent_{name}"));
    let taken: Vec<&str> = left.iter().map(|clan| clan.role_id.as_str()).collect();
    let user_id = member.id();
    roles::give_and_take(guild_id, user_id, &[], &taken, &text("role_reason")).await?;

    let (tag, joined) = (member.user.tag(), joined.name.as_str());
    let left: Vec<&str> = left.iter().map(|clan| clan.name.as_str()).collect();
    let left = left.join(", ");
    tracing::warn!(
        guild_id,
        user_id,
        joined,
        left,
        "membre ramené à un seul clan"
    );
    let embed = Embed {
        color: BLUE,
        title: text("title"),
        fields: vec![
            (text("member"), format!("<@{user_id}> `{tag}`"), false),
            (text("new_clan"), format!("`{joined}`"), true),
            (text("old_clans"), format!("`{left}`"), true),
        ],
        thumbnail: Some(any_avatar_of(guild_id, member, PICTURE)),
        footer: Some("Kotbo Clans Security".to_owned()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    event_channel::publish(db, guild_id, "automod_clans", None, Message::embed(embed)).await;
    let details = format!(
        "Double clan détecté pour {tag}. Rôles de [{left}] retirés pour conserver [{joined}]."
    );
    let entry = Entry {
        module: "Clans",
        action: "Correction automatique de clan",
        details: &details,
        kind: "Sécurité",
        channel_id: None,
    };
    journal::note_from(db, guild_id, "Automod Clans".to_owned(), entry).await;
    Ok(())
}
