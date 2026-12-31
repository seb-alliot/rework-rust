//! Who arrives and who leaves, but for those the server turned away: neither their arrival
//! nor their departure starts anything. Nor do those of the bots.
use runique::prelude::{
    AEngine,
    serde_json::{self, json},
    tracing,
};
use twilight_model::gateway::{event::Event, payload::incoming::MemberAdd};

use super::now_ms;
use crate::launching;
use base_bot::told::welcome::{self, Verdict};
use base_discord::server_content::server::Member;
use discord_shared::{calls::tag_of, failures::Failed, module::Heard, owner};
use guild_raid_protection::{RAID_PROTECTION, arrivals};

const JOINED: &str = "member:join";
const LEFT: &str = "member:leave";

pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    let (engine, guild_id) = (&heard.engine, add.guild_id.to_string());
    let user = &add.member.user;
    if user.bot
        || !launching::is_wanted(engine, &guild_id, JOINED).await
        || !is_admitted(engine, &guild_id, add).await?
    {
        return Ok(());
    }
    let payload = json!({
        "guildId": guild_id,
        "userId": user.id.to_string(),
        "userTag": tag_of(user),
        "isBot": false,
        "timestamp": now_ms(),
    });
    launching::dispatch_soon(engine, &guild_id, JOINED, payload);
    Ok(())
}

/// By the bot that has the protection against raids.
async fn is_admitted(engine: &AEngine, guild_id: &str, add: &MemberAdd) -> Result<bool, Failed> {
    if owner::is_ours(engine, None, Some(RAID_PROTECTION)).await {
        // As it is described everywhere else.
        let member = serde_json::to_value(&add.member).and_then(serde_json::from_value::<Member>);
        let Ok(member) = member else {
            return Err(Failed::Undelivered("membre arrivé illisible"));
        };
        return Ok(arrivals::admitted(engine, guild_id, &member).await);
    }
    let user_id = add.member.user.id.to_string();
    match welcome::admission(guild_id, &user_id, false).await {
        Ok(admission) => Ok(admission.verdict == Verdict::Admitted),
        Err(why) => {
            tracing::warn!(
                guild_id,
                user_id,
                why,
                "bot TypeScript muet, arrivée sans automatisation"
            );
            Ok(false)
        }
    }
}

pub async fn on_departure(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberRemove(left) = &heard.event else {
        return Ok(());
    };
    let (engine, guild_id) = (&heard.engine, left.guild_id.to_string());
    let user_id = left.user.id.to_string();
    if left.user.bot
        || !launching::is_wanted(engine, &guild_id, LEFT).await
        || was_refused(engine, &guild_id, &user_id).await
    {
        return Ok(());
    }
    let payload = json!({
        "guildId": guild_id,
        "userId": user_id,
        "userTag": tag_of(&left.user),
        "isBot": false,
        "timestamp": now_ms(),
    });
    launching::dispatch_soon(engine, &guild_id, LEFT, payload);
    Ok(())
}

async fn was_refused(engine: &AEngine, guild_id: &str, user_id: &str) -> bool {
    if owner::is_ours(engine, None, Some(RAID_PROTECTION)).await {
        return arrivals::was_refused(guild_id, user_id).await;
    }
    match welcome::departure(guild_id, user_id).await {
        Ok(departure) => departure.is_refused,
        Err(why) => {
            // Rarely turned away: better a goodbye too many than none at all.
            tracing::warn!(
                guild_id,
                user_id,
                why,
                "refus d'arrivée impossible à vérifier"
            );
            false
        }
    }
}
