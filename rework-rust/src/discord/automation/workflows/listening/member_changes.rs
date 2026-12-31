//! What changes of a member: their roles, one run for each, their nickname, their boost and
//! their exclusion for a time.
// Bot: memberUpdateReading.ts.
use runique::prelude::serde_json::{Value, json};
use twilight_model::gateway::{
    event::Event,
    payload::incoming::{GuildCreate, MemberUpdate},
};

use super::{
    echoes::{self, Change, Origin},
    in_ms,
    members_before::{self, Before, State},
    now_ms, start,
};
use crate::launching;
use base_bot::told::cascade;
use base_redis::role_echoes;
use discord_shared::{checks::failures::Failed, module::Heard, sending::calls::tag_of};

/// Heard even where the module is off: what is known of the members must stay true until it
/// is on again.
pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Some(guild)) = (&heard.guild_id, heard.event.guild_id()) else {
        return Ok(());
    };
    let (guild, turn) = (guild.get(), heard.turn);
    match &heard.event {
        Event::GuildCreate(found) => {
            if let GuildCreate::Available(server) = &**found {
                members_before::learn(server, turn);
            }
        }
        Event::GuildDelete(_) => members_before::forget_server(guild),
        Event::RoleDelete(gone) => members_before::forget_role(guild, gone.role_id.get()),
        Event::MemberAdd(add) => {
            let member = add.member.user.id.get();
            members_before::change(guild, member, State::from(&add.member), turn);
        }
        Event::MemberRemove(left) => members_before::forget(guild, left.user.id.get()),
        Event::MemberUpdate(update) => {
            // Before anything is waited for: the next update may follow at once.
            let now = State::from(&**update);
            let was = members_before::change(guild, update.user.id.get(), now.clone(), turn);
            follow(heard, guild_id, update, was, now).await;
        }
        _ => {}
    }
    Ok(())
}

async fn follow(heard: &Heard, guild_id: &str, update: &MemberUpdate, was: Before, now: State) {
    let user_id = update.user.id.to_string();
    let user_id = user_id.as_str();
    let was = match was {
        Before::Known(was) => was,
        Before::Told => return,
        Before::Unknown => {
            let known = members_before::written_down(&heard.engine, guild_id, user_id, &now).await;
            // As a member discord.js never met: nobody knows what changed.
            let Some(known) = known else {
                return;
            };
            known
        }
    };
    follow_exclusion(heard, guild_id, update, &was, &now).await;
    if was.is_boosting && !now.is_boosting {
        start(
            heard,
            guild_id,
            "member:unboost",
            || json!({ "guildId": guild_id, "userId": user_id, "timestamp": now_ms() }),
        )
        .await;
    }

    let added = missing_from(&was.roles, &now.roles);
    let removed = missing_from(&now.roles, &was.roles);
    let is_new_boost = !was.is_boosting && now.is_boosting;
    // The same for all that follows, as `member:update` on the bus.
    let payload = json!({
        "guildId": guild_id,
        "userId": user_id,
        "oldNickname": was.nick,
        "newNickname": now.nick,
        "addedRoles": added,
        "removedRoles": removed,
        "isBoosting": is_new_boost,
        "timestamp": now_ms(),
    });
    for role_id in &added {
        follow_role(heard, (guild_id, user_id), role_id, Change::Added, &payload).await;
    }
    for role_id in &removed {
        let change = Change::Removed;
        follow_role(heard, (guild_id, user_id), role_id, change, &payload).await;
    }
    if was.nick != now.nick && !echoes::is_own_nickname(guild_id, user_id, now.nick.as_deref()) {
        start(heard, guild_id, "member:nickname", || payload.clone()).await;
    }
    if is_new_boost {
        start(heard, guild_id, "member:boost", || payload).await;
    }
}

/// Those of `these` that aren't among `others`.
fn missing_from(others: &[u64], these: &[u64]) -> Vec<String> {
    let missing = these.iter().filter(|id| !others.contains(id));
    missing.map(ToString::to_string).collect()
}

/// A change made by an automation goes on from its depth, or two of them could answer each
/// other for ever.
async fn follow_role(
    heard: &Heard,
    (guild_id, user_id): (&str, &str),
    role_id: &str,
    change: Change,
    payload: &Value,
) {
    let engine = &heard.engine;
    // Taken even when nothing listens to it: it answers for this change only.
    let depth = match echoes::role_origin(guild_id, user_id, role_id, change) {
        Origin::Someone => None,
        Origin::Automation(depth) => Some(depth),
        Origin::Quiet => return,
    };
    let event = match change {
        Change::Added => "member:role-added",
        Change::Removed => "member:role-removed",
    };
    if !launching::is_wanted(engine, guild_id, event).await {
        return;
    }
    if depth.is_none()
        && change == Change::Added
        && role_echoes::take(engine, guild_id, user_id, role_id).await
    {
        return;
    }
    let mut payload = payload.clone();
    payload["roleId"] = json!(role_id);
    cascade::at(depth.unwrap_or_default(), async {
        launching::dispatch_soon(engine, guild_id, event, payload);
    })
    .await;
}

/// One that ends by itself is told by nothing. One made longer doesn't count: an automation
/// that excludes again would start itself for ever.
async fn follow_exclusion(
    heard: &Heard,
    guild_id: &str,
    update: &MemberUpdate,
    was: &State,
    now: &State,
) {
    let at = now_ms();
    let was_excluded = was.silenced_until.is_some_and(|until| in_ms(until) > at);
    let user_id = update.user.id.to_string();
    match now.silenced_until.map(in_ms) {
        None if was_excluded => {
            start(heard, guild_id, "sanction:revoked", || {
                json!({
                    "guildId": guild_id,
                    "targetId": user_id,
                    "targetTag": tag_of(&update.user),
                    "moderatorId": "",
                    "type": "UNTIMEOUT",
                    "sanctionId": null,
                    "timestamp": at,
                })
            })
            .await;
        }
        Some(until) if until > at && !was_excluded => {
            start(heard, guild_id, "member:timeout", || {
                json!({
                    "guildId": guild_id, "userId": user_id, "until": until, "timestamp": at,
                })
            })
            .await;
        }
        _ => {}
    }
}
