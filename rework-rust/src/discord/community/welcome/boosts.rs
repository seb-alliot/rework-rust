//! What follows a boost: the thanks of the server, then the points of the clan.
use runique::prelude::*;
use twilight_model::gateway::event::Event;

use super::{marks, newcomer::Newcomer, texts};
use base_bot::told::welcome::{self, Card};
use base_database::data_server::data_server;
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{Mentions, Message, post_or_why},
    },
    server_content::server::Member,
};
use discord_shared::{checks::failures::Failed, messages::described::AsDescribed, module::Heard};
use entities_servers::guild;
use guild_progression::clans::{
    self,
    contributions::{Points, credit},
    member_points::{clan_among, tell_changed},
};
use guild_welcome::messages;

/// As the journal of the clans names where the points come from.
const BOOST: &str = "BOOST";
/// Discord doesn't say what the member was before: a boost is new while it is younger than
/// this, in seconds, and served once.
const NEW_FOR: i64 = 300;

pub async fn follow(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberUpdate(update) = &heard.event else {
        return Ok(());
    };
    let Some(since) = update.premium_since.map(|since| since.as_secs()) else {
        return Ok(());
    };
    if Utc::now().timestamp() - since > NEW_FOR {
        return Ok(());
    }
    let engine = &heard.engine;
    let guild_id = update.guild_id.to_string();
    let user_id = update.user.id.to_string();
    if !marks::claim_boost(engine, &guild_id, &user_id, since).await {
        return Ok(());
    }
    let Some(member) = update.as_described().map(Arc::new) else {
        return Err(Failed::Undelivered("membre qui booste illisible"));
    };
    if let Err(failure) = thank(engine, &guild_id, &member).await {
        tracing::error!(%failure, guild_id, user_id, "boost non remercié");
    }
    Ok(give_points(engine, &guild_id, &member).await?)
}

async fn thank(engine: &AEngine, guild_id: &str, member: &Arc<Member>) -> Result<(), Failed> {
    let settings = messages::settings_of(&engine.db, guild_id).await?;
    if !settings.boost_enabled {
        return Ok(());
    }
    let Some(booster) = Newcomer::on(engine, guild_id, member).await else {
        return Ok(());
    };
    let Some(channel_id) = booster.channel(settings.boost_channel_id.as_deref()) else {
        return Ok(());
    };
    let template = settings.boost_message.as_str();
    let counts = texts::counts_for(guild_id, &[template]).await;
    let text = texts::filled(template, booster.server(), member, counts);
    let mut message = Message::text(text).notifying(Mentions::AsWritten);
    if settings.boost_image_enabled {
        let name = &member.user.username;
        match welcome::card(guild_id, member.id(), name, Card::Boost).await {
            Ok(content) => message.files.push(AttachedFile {
                name: "boost-card.png".to_string(),
                content: content.into(),
            }),
            // As the TypeScript bot: no thanks without their card.
            Err(why) => {
                tracing::error!(
                    guild_id,
                    user_id = member.id(),
                    why,
                    "carte de boost non dessinée"
                );
                return Ok(());
            }
        }
    }
    post_or_why(channel_id, &message).await?;
    Ok(())
}

/// The points a boost brings to the clan of the member (`awardClanPointsOnBoost`).
async fn give_points(engine: &AEngine, guild_id: &str, member: &Member) -> Result<(), DbErr> {
    let db = &engine.db;
    if member.user.bot {
        return Ok(());
    }
    let settings: Option<(bool, i32, bool, i32)> = search!(guild::Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .columns([
            guild::Column::ClansEnabled,
            guild::Column::CurrentClanSeason,
            guild::Column::ClanXpFromBoost,
            guild::Column::ClanXpPerBoost,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, season, true, amount)) = settings else {
        return Ok(());
    };
    if amount <= 0 {
        return Ok(());
    }
    let data_id = data_server(db, guild_id).await;
    let known = clans::of_server(db, &data_id).await?;
    let Some(clan) = clan_among(&known, member) else {
        return Ok(());
    };
    let account = clans::main_account(db, &data_id, member.id()).await?;
    let points = Points::new(&clan.id, &account, season, i64::from(amount));
    // What repaid a debt isn't written as gained.
    let credited = credit(db, guild_id, points, BOOST, |done| done.granted, None).await?;
    if credited.granted > 0 {
        tell_changed(engine, guild_id).await;
    }
    Ok(())
}
