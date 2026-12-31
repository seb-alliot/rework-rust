//! `/rank`: the card of a member, with their level and their XP.
use runique::prelude::*;

use super::{refuse_outside_servers, shown_picture, signed, standing::Standing};
use crate::boosts::{Boosts, written_multiplier};
use base_bot::told::leveling::{RankCard, rank_card_picture};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component},
};
use base_settings::SETTINGS;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use guild_progression::levels::LevelSettings;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "b5_guild_only").await;
    };
    call.answer_later().await?;

    let target = call.member("membre");
    if target
        .as_ref()
        .is_some_and(|target| target.member.is_none())
    {
        let absent = said(call.lang, "b5_rank_member_not_found");
        return call.edit_answer(&signed(":error:", &absent).await).await;
    }
    let user_id = target.map_or_else(|| call.user_id.clone(), |target| target.user.id.to_string());
    let shown = match card_of(call, guild_id, &user_id).await {
        Ok(card) => call.edit_answer(&card).await,
        Err(failure) => Err(failure),
    };
    let Err(failure) = shown else {
        return Ok(());
    };
    tracing::error!(%failure, guild_id, user_id, "carte de niveau non montrée");
    let sorry = said(call.lang, "b5_rank_gen_error");
    call.edit_answer(&signed(":error:", &sorry).await).await
}

async fn card_of(call: &CommandCall, guild_id: &str, user_id: &str) -> Result<Message, Failed> {
    let (engine, lang) = (&call.engine, call.lang);
    let settings = LevelSettings::read(&engine.db, guild_id).await?;
    let (standing, boosts) = tokio::join!(
        Standing::read(&engine.db, guild_id, user_id, &settings.curve),
        Boosts::read_or_none(engine, guild_id),
    );
    let standing = standing?;
    let asked = RankCard {
        guild_id,
        user_id,
        level: standing.level,
        xp: standing.xp,
        rank: standing.rank,
        locale: lang.code(),
    };
    let picture = rank_card_picture(&asked).await.map_err(|error| {
        tracing::error!(error, guild_id, "carte de niveau non dessinée");
        Failed::Undelivered("carte de niveau non dessinée")
    })?;

    let mut parts = Vec::new();
    if let Some(boost) = boosts.strongest_for(user_id, Utc::now()) {
        let text = if boost.user_id.is_some() {
            "lvl_boost_rank_line_birthday"
        } else {
            "lvl_boost_rank_line"
        };
        let multiplier = written_multiplier(boost.multiplier, lang);
        let end = format!("<t:{}:R>", boost.ends_at.timestamp());
        let values = [("multiplier", multiplier.as_str()), ("end", end.as_str())];
        parts.push(Component::text(format!(
            "-# {}",
            said_with(lang, text, &values)
        )));
    }
    // The page changes the card of who opens it: useless under someone else's.
    if user_id == call.user_id {
        let page = format!("{}/me", SETTINGS.dashboard_url);
        let button = Button::link(page, said(lang, "b5_rank_edit_button"));
        parts.push(Component::buttons(vec![button]));
    }
    Ok(shown_picture("rank-card.png", picture, PRIMARY, parts))
}
