//! The eggs of a hunt: hidden one after the other, for the first member to pick up.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
};

use super::{Reward, give_role, whole};
use crate::{EGG, after, event_of, mention};
use base_database::{data_server::data_server_of, db::now};
use base_discord::requests::messages::{
    self, Embed, Message,
    components::{Button, Component, Style},
};
use base_security::crypto::random_bytes;
use base_writing::{format::strings_in, sent_values::text};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::DARK,
    sending::calls::ComponentCall,
};
use entities_community_life::{
    event::{self, EventStatus},
    event_egg::{ActiveModel, Column, Entity, Model},
};
use guild_core::language::spoken_on;
use guild_events::{
    on_discord::{
        place,
        seasons::{EGGS, undated},
        take_away,
    },
    players::count_one_more,
    seasonal_settings,
};

const GOLDEN: u32 = 0xFF_D7_00;
const DAY: TimeDelta = TimeDelta::days(1);
/// How many flown eggs are taken away by pass.
const MOST_TAKEN: u64 = 50;

/// A number from 0, under `limit`.
fn drawn(limit: usize) -> usize {
    let bytes = random_bytes::<8>().unwrap_or_default();
    let limit = u64::try_from(limit).unwrap_or(1).max(1);
    usize::try_from(u64::from_le_bytes(bytes) % limit).unwrap_or(0)
}

/// Always the same for an identifier, from 0 to 1 (FNV-1a): the next egg is computed again
/// at each pass, and nothing has to be kept.
fn share_of(id: &str) -> f64 {
    let hash = id.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    f64::from(hash) / 4_294_967_296.0
}

/// When the next egg comes: the usual gap, from half of it to one and a half, for nobody
/// to wait for it.
fn next_at(settings: &Value, last: &Model) -> NaiveDateTime {
    let by_day = whole(settings, "eggsPerDay").max(1);
    let gap = DAY.num_milliseconds() as f64 / f64::from(by_day);
    let wait = gap * (0.5 + share_of(&last.id));
    last.created_at + TimeDelta::milliseconds(wait as i64)
}

/// Hides an egg when one is due; one at the most, even after a stop.
pub async fn hide_due(
    db: &ADb,
    guild_id: &str,
    event: &event::Model,
    settings: &Value,
) -> Result<(), Failed> {
    let last = search!(Entity => EventId eq event.id.as_str(), desc CreatedAt)
        .first(db)
        .await?;
    if last.is_some_and(|last| next_at(settings, &last) > now()) {
        return Ok(());
    }
    let channels: Vec<&str> = strings_in(&settings["channelIds"]).collect();
    let Some(channel_id) = channels.get(drawn(channels.len())) else {
        return Ok(());
    };
    let is_golden = drawn(100) < usize::try_from(whole(settings, "goldenChance")).unwrap_or(0);
    let times = if is_golden {
        whole(settings, "goldenMultiplier")
    } else {
        1
    };
    let lasts = TimeDelta::minutes(whole(settings, "eggLifetimeMinutes").into());
    let egg = ActiveModel {
        event_id: Set(event.id.clone()),
        guild_id: Set(event.guild_id.clone()),
        channel_id: Set((*channel_id).to_string()),
        golden: Set(is_golden),
        amount: Set(whole(settings, "amount").saturating_mul(times)),
        expires_at: Set(now() + lasts),
        ..Default::default()
    };
    let egg = egg.insert(db).await?;

    // A channel that is gone counts as one egg: the next one falls elsewhere.
    let shown = show(db, guild_id, &egg).await;
    let shown = shown.inspect_err(|error| {
        tracing::warn!(%error, guild_id, channel_id = %egg.channel_id, "œuf non caché");
    });
    let changes = match shown.ok().flatten() {
        Some(message_id) => ActiveModel {
            message_id: Set(Some(message_id)),
            ..Default::default()
        },
        None => closed(),
    };
    change(db, &egg.id, changes).await?;
    Ok(())
}

fn closed() -> ActiveModel {
    ActiveModel {
        closed_at: Set(Some(now())),
        ..Default::default()
    }
}

async fn change(db: &ADb, egg_id: &str, changes: ActiveModel) -> Result<(), DbErr> {
    let egg = Entity::update_many().set(changes);
    egg.filter(Column::Id.eq(egg_id)).exec(db).await?;
    Ok(())
}

/// The message of the egg; `None` without a channel to write in.
async fn show(db: &ADb, guild_id: &str, egg: &Model) -> Result<Option<String>, Failed> {
    let Some(channel_id) = place(guild_id, Some(&egg.channel_id)).await? else {
        return Ok(None);
    };
    let lang = spoken_on(db, guild_id).await;
    let (title, color, emoji) = if egg.golden {
        ("season_egg_golden_title", GOLDEN, "✨")
    } else {
        ("season_egg_title", EGGS, "🥚")
    };
    let until = format!("<t:{}:R>", egg.expires_at.and_utc().timestamp());
    let told = said_with(lang, "season_egg_desc", &[("until", &until)]);
    let shown = undated(&said(lang, title), Some(told), color);
    let name = format!("{EGG}{}", egg.id);
    let button = Button::new(Style::Primary, name, said(lang, "season_egg_button"));
    let buttons = Component::buttons(vec![button.with_emoji(emoji)]);
    let message = Message::embed(shown).with_components(vec![buttons]);
    Ok(Some(messages::post(&channel_id, &message).await?))
}

/// Takes the eggs nobody found in time out of their channels.
pub async fn take_flown(db: &ADb, is_served: fn(&str) -> bool) -> Result<(), DbErr> {
    let flown = search!(Entity => ClosedAt isnull, ExpiresAt lt now())
        .limit(MOST_TAKEN)
        .all(db)
        .await?;
    for egg in flown.iter().filter(|egg| is_served(&egg.guild_id)) {
        let message_id = egg.message_id.as_deref();
        let event = search!(event::Entity => Id eq egg.event_id.as_str());
        let guild_id = match event.first(db).await? {
            Some(event) => guild_events::on_discord::held_on(&event).await.ok(),
            None => None,
        };
        let guild_id = guild_id.unwrap_or_else(|| egg.guild_id.clone());
        take_away(&guild_id, Some(&egg.channel_id), message_id).await;
        change(db, &egg.id, closed()).await?;
    }
    Ok(())
}

pub async fn pick_up(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return Ok(());
    };
    let (engine, lang) = (&call.engine, call.lang);
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let egg_id = after(&call.custom_id, EGG);
    let egg = search!(Entity => Id eq egg_id, GuildId eq data_id)
        .first(db)
        .await?;
    let event = match &egg {
        Some(egg) => event_of(db, guild_id, &egg.event_id).await?,
        None => None,
    };
    let event = event.filter(|event| event.status == EventStatus::Ongoing);
    let (Some(egg), Some(event)) = (egg, event) else {
        return crate::tell(call, said(lang, "season_egg_gone")).await;
    };
    if !take(db, &egg.id, &call.user_id).await? {
        let found = search!(Entity => Id eq egg.id.as_str()).first(db).await?;
        let is_found = found.is_some_and(|egg| egg.found_by_id.is_some());
        let key = if is_found {
            "season_egg_taken"
        } else {
            "season_egg_gone"
        };
        return crate::tell(call, said(lang, key)).await;
    }

    // Theirs from now on: what follows may take longer than Discord waits.
    call.update_later().await?;
    let settings = seasonal_settings::egg_hunt(event.config.as_ref());
    let kind = text(settings.get("rewardType"));
    let reward = Reward::payable(engine, guild_id, kind, egg.amount).await?;
    reward
        .pay(engine, guild_id, &call.user_id, Some(&egg.channel_id))
        .await;
    let count = count_one_more(db, guild_id, &event.id, &member).await?;
    let goal = whole(&settings, "goalEggs");
    let role_id = settings["goalRoleId"].as_str();
    let role = match role_id.filter(|_| goal > 0 && count >= goal) {
        Some(role_id) => give_role(db, guild_id, &member, Some(role_id), lang).await,
        None => None,
    };

    let count = count.to_string();
    let user = mention(&call.user_id);
    let key = if egg.golden {
        "season_egg_golden_found"
    } else {
        "season_egg_found"
    };
    let told = said_with(lang, key, &[("user", &user), ("count", &count)]);
    let found = Embed {
        description: Some(told),
        color: DARK,
        ..Embed::default()
    };
    call.update(Message::embed(found).with_components(Vec::new()))
        .await?;
    let parts = [
        Some(said_with(
            lang,
            "season_egg_you_found",
            &[("count", &count)],
        )),
        reward.told(lang),
        role,
    ];
    let told = parts.into_iter().flatten().collect::<Vec<_>>().join("\n");
    call.follow_up_privately(&Message::text(told)).await?;
    Ok(())
}

/// Of two members at once, only one has it.
async fn take(db: &ADb, egg_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let now = now();
    let taken = Entity::update_many()
        .set(ActiveModel {
            found_by_id: Set(Some(user_id.to_string())),
            found_at: Set(Some(now)),
            closed_at: Set(Some(now)),
            ..Default::default()
        })
        .filter(Column::Id.eq(egg_id))
        .filter(Column::FoundById.is_null())
        .filter(Column::ClosedAt.is_null())
        .filter(Column::ExpiresAt.gt(now))
        .exec(db)
        .await?;
    Ok(taken.rows_affected > 0)
}
