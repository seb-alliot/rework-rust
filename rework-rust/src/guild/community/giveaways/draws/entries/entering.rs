//! The button of an open draw: it enters the member, or takes them out.
use std::{sync::Mutex, time::Instant};

use runique::{prelude::*, sea_orm::TransactionTrait};

use crate::{
    draws::{
        conditions::{server_conditions::conditions_of, shown_conditions},
        display::{
            look::{Look, Settings},
            server_texts::{entrants, in_message, reply},
        },
        entries::{
            checking::{lacking, own_conditions},
            entrants::tell_of,
            linked_accounts::other_accounts,
        },
        named,
    },
    settings::ShownSettings,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_locks::LockAnyway;
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};

/// Between two clicks of a member on the same draw.
const WAIT: Duration = Duration::from_secs(2);

/// The last clicks, by member and draw.
static CLICKS: LazyLock<Mutex<HashMap<(String, String), Instant>>> = LazyLock::new(Mutex::default);

/// How the server refuses who doesn't meet its own conditions: the first one lacking
/// decides, in this order.
const REFUSALS: [(&str, &str); 5] = [
    ("roles_none", "deniedBlockedTemplate"),
    ("roles_any", "deniedRequiredTemplate"),
    ("account_age", "deniedAccountAgeTemplate"),
    ("member_age", "deniedMemberAgeTemplate"),
    ("level", "deniedLevelTemplate"),
];

/// Enters the member, or takes them out when they are in: that is always possible, even
/// for who no longer meets the conditions. Gives what to tell them.
pub async fn enter_or_leave(
    engine: &AEngine,
    guild_id: &str,
    giveaway_id: &str,
    member: &Member,
) -> Result<String, DbErr> {
    let (db, user_id) = (&engine.db, member.id());
    let settings = Settings::read(engine, guild_id).await?;
    let shown = settings.in_force.shown(guild_id);
    let said = |key: &str| settings.in_force.lang().get(key).into_owned();
    if is_too_soon(user_id, giveaway_id) {
        return Ok(said("bot.gvw_cooldown"));
    }
    if shown.blocked_user_ids.iter().any(|id| id == user_id) {
        return Ok(said("bot.gvw_blocked_user"));
    }
    let draw = named(db, guild_id, giveaway_id).await?;
    let Some(draw) = draw.filter(|draw| !draw.ended) else {
        return Ok(said("bot.gvw_join_ended"));
    };
    let look = settings.look_of(db, &draw).await?;
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let server = server.map_or("", |server| server.name.as_str());

    let is_leaving = draw.participants.iter().flatten().any(|id| id == user_id);
    let mut accounts = Vec::new();
    if !is_leaving {
        let refusal = refusal(engine, guild_id, &draw, &shown, &look, server, member);
        if let Some(why) = refusal.await {
            return Ok(why);
        }
        if look.folds_linked {
            accounts = other_accounts(db, &draw.guild_id, user_id)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, guild_id, "comptes liés non lus");
                    Vec::new()
                });
        }
    }
    let draw = match change(db, &draw.id, user_id, is_leaving, &accounts).await? {
        Changed::Done(draw) => {
            if !is_leaving {
                tell_workflows(guild_id, &draw, user_id);
            }
            tell_of(engine, guild_id, vec![(*draw).clone()]);
            draw
        }
        Changed::AlreadySo(draw) => draw,
        Changed::Over => return Ok(said("bot.gvw_join_ended")),
        Changed::AnotherAccountIn => {
            return Ok(reply(&draw, &look, "deniedLinkedTemplate", server));
        }
    };
    let key = if is_leaving {
        "leaveReplyTemplate"
    } else {
        "joinReplyTemplate"
    };
    Ok(reply(&draw, &look, key, server))
}

fn is_too_soon(user_id: &str, giveaway_id: &str) -> bool {
    let mut clicks = CLICKS.lock_anyway();
    clicks.retain(|_, clicked_at| clicked_at.elapsed() < WAIT);
    let click = (user_id.to_string(), giveaway_id.to_string());
    if clicks.contains_key(&click) {
        return true;
    }
    clicks.insert(click, Instant::now());
    false
}

/// Why the member may not enter, `None` when they may.
async fn refusal(
    engine: &AEngine,
    guild_id: &str,
    draw: &Model,
    shown: &ShownSettings<'_>,
    look: &Look,
    server: &str,
    member: &Member,
) -> Option<String> {
    if let Some(conditions) = own_conditions(draw) {
        let lacking = lacking(engine, guild_id, draw, conditions, member).await;
        let listed = || in_message(&shown_conditions::lacking(&lacking, look.lang), look);
        return (!lacking.is_empty()).then(listed);
    }
    let lacking = lacking(engine, guild_id, draw, conditions_of(shown), member).await;
    let (_, key) = REFUSALS
        .iter()
        .find(|(kind, _)| lacking.iter().any(|condition| condition.kind == *kind))?;
    Some(reply(draw, look, key, server))
}

/// What came of a click, with the draw as it is now.
enum Changed {
    Done(Box<Model>),
    /// The website did it meanwhile.
    AlreadySo(Box<Model>),
    Over,
    AnotherAccountIn,
}

/// Does what the member saw the button do. It isn't turned around when the list changed
/// since: someone taken out meanwhile would enter without being checked.
async fn change(
    db: &ADb,
    giveaway_id: &str,
    user_id: &str,
    is_leaving: bool,
    accounts: &[String],
) -> Result<Changed, DbErr> {
    let transaction = db.begin().await?;
    let held = Entity::find_by_id(giveaway_id)
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(mut draw) = held.filter(|held| !held.ended) else {
        return Ok(Changed::Over);
    };
    let entered = draw.participants.get_or_insert_default();
    if entered.iter().any(|id| id == user_id) != is_leaving {
        return Ok(Changed::AlreadySo(Box::new(draw)));
    }
    if is_leaving {
        entered.retain(|id| id != user_id);
    } else if entered.iter().any(|id| accounts.contains(id)) {
        return Ok(Changed::AnotherAccountIn);
    } else {
        entered.push(user_id.to_string());
    }
    let change = ActiveModel {
        participants: Set(draw.participants.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(giveaway_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(Changed::Done(Box::new(draw)))
}

/// Someone who leaves starts nothing.
fn tell_workflows(guild_id: &str, draw: &Model, user_id: &str) {
    let event = BusinessEvent::GiveawayEntry {
        giveaway_id: draw.id.clone(),
        user_id: user_id.to_string(),
        prize: draw.prize.clone(),
        channel_id: draw.channel_id.clone(),
        participant_count: i64::try_from(entrants(draw)).unwrap_or(i64::MAX),
    };
    announce(guild_id, &event);
}
