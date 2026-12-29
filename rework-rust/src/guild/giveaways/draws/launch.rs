//! `POST /giveaways`: a draw starts, with its announcement on Discord and its event
//! there when asked.
use std::{borrow::Cow, ops::RangeInclusive};

use runique::chrono::TimeDelta;
use runique::{
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
    translation::{Lang, t},
    utils::aliases::ADb,
};

use super::{
    announcement,
    asked::{Asked, bad_request},
    look::{Look, shown_item},
};
use crate::{
    Doing,
    appearance::usable_appearance,
    enter,
    entry_conditions::{EntryCondition, LONGEST_TEXT},
    listing::{self, ListedDraw, PICTURE},
    settings::{self, ShownSettings},
};
use base_database::{db::now, whole_row::whole_row};
use base_discord::{
    requests::messages::{self, Mentions},
    server_content::{channels, server},
};
use base_discord_people::present_members::known_members;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{clamped, cut_text};
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use entities_team::staff_server_link as staff_link;
use guild_core::{
    access::Own,
    mirrored_events::{self, Mirrored, Told, not_gone_by},
};

/// Of coins and of experience.
const REWARD: RangeInclusive<i32> = 0..=1_000_000;
/// How long the event on Discord lasts, from the moment of the draw.
const EVENT_LASTS: TimeDelta = TimeDelta::hours(1);

/// Whether the switch `name` was sent on.
fn is_on(sent: &Value, name: &str) -> bool {
    sent.get(name).and_then(Value::as_bool) == Some(true)
}

/// The conditions of the server, which a draw takes for its own when it starts.
fn conditions_of<'a>(settings: &ShownSettings<'a>) -> Vec<EntryCondition<'a>> {
    let mut conditions = Vec::new();
    for (kind, roles) in [
        ("roles_any", settings.required_role_ids),
        ("roles_none", settings.blocked_role_ids),
    ] {
        if !roles.is_empty() {
            conditions.push(EntryCondition {
                kind,
                role_ids: Some(roles.iter().map(String::as_str).collect()),
                ..Default::default()
            });
        }
    }
    for (kind, days) in [
        ("account_age", settings.min_account_age_days),
        ("member_age", settings.min_member_age_days),
    ] {
        if days > 0 {
            conditions.push(EntryCondition {
                kind,
                days: Some(i64::from(days)),
                ..Default::default()
            });
        }
    }
    if settings.min_level > 0 {
        conditions.push(EntryCondition {
            kind: "level",
            min: Some(i64::from(settings.min_level)),
            ..Default::default()
        });
    }
    conditions
}

/// Gives their name to the other servers a member must be in: the bot may leave them
/// before the draw ends.
async fn name_servers(conditions: &mut [EntryCondition<'_>]) {
    for condition in conditions {
        let (Some(id), None) = (condition.guild_id, &condition.guild_name) else {
            continue;
        };
        if let Ok(found) = server::server(id).await
            && let Some(found) = &*found
        {
            let name = cut_text(&found.name, LONGEST_TEXT).to_string();
            condition.guild_name = Some(Cow::Owned(name));
        }
    }
}

async fn is_staff_server(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let links = search!(staff_link::Entity => StaffGuildId eq guild_id, Enabled eq true);
    Ok(links.count(db).await? > 0)
}

/// `POST /giveaways`
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let user_id = member.session.user_id.as_str();
    let data_id = enter(db, &member, Doing::RunningDraws).await?;
    if !(sent.is_object() || sent.is_array()) {
        return Err(bad_request(&t("api.request_body_invalid")));
    }
    let in_force = settings::in_force(&engine, guild_id).await?;
    let lang = Lang::from(if in_force.french { "fr" } else { "en" });
    let asked = Asked::read(&sent, lang)?;
    let wrong = |key: &str| bad_request(&lang.get(key));
    if is_staff_server(db, guild_id).await? {
        return Err(wrong("bot.gvw_err_staff_server"));
    }
    if let Some(item_id) = asked.item_id
        && shown_item(db, &data_id, item_id).await?.is_none()
    {
        return Err(wrong("bot.gvw_err_item"));
    }
    let channel = channels::to_write_in(guild_id, asked.channel_id).await?;
    let channel = channel.ok_or_else(|| wrong("bot.gvw_err_channel"))?;

    let settings = in_force.shown(guild_id);
    let conditions = asked.conditions.clone();
    let mut conditions = conditions.unwrap_or_else(|| conditions_of(&settings));
    name_servers(&mut conditions).await;
    let changes = sent.get("styleOverrides").map(usable_appearance);
    let changes = changes.filter(|changes| !changes.is_empty());
    let reward = |name: &str| {
        let sent = sent.get(name).filter(|sent| sent.is_number());
        clamped(sent, REWARD, 0)
    };
    let needs_staff = is_on(&sent, "needValidation");
    let row = ActiveModel {
        guild_id: Set(data_id),
        channel_id: Set(asked.channel_id.to_string()),
        prize: Set(asked.prize.to_string()),
        description: Set(asked.description.map(str::to_string)),
        winner_count: Set(asked.winners),
        ends_at: Set(now() + TimeDelta::minutes(i64::from(asked.minutes))),
        rpg_xp: Set(reward("rpgXp")),
        rpg_coins: Set(reward("rpgCoins")),
        rpg_item_id: Set(asked.item_id.map(str::to_string)),
        need_validation: Set(needs_staff),
        validation_status: Set(if needs_staff { "PENDING" } else { "APPROVED" }.to_string()),
        created_by_id: Set(Some(user_id.to_string())),
        style_overrides: Set(changes.map(Value::Object)),
        ignore_bonuses: Set(is_on(&sent, "ignoreBonuses")),
        conditions: Set(Some(serde_json::to_value(&conditions)?)),
        ..Default::default()
    };
    let mut draw = row.insert(db).await?;
    publish(&engine, guild_id, &mut draw, lang).await?;
    if is_on(&sent, "createDiscordEvent") {
        plan(db, guild_id, &mut draw, &channel.name).await?;
    }

    let known = known_members(db, guild_id, &[user_id], PICTURE).await?;
    let shown = ListedDraw {
        row: whole_row(&draw),
        creator_profile: Some(listing::profile(user_id, &known)),
        winner_profiles: Vec::new(),
        pending_winner_profiles: Vec::new(),
    };
    Ok(Json(json!({ "giveaway": shown })).into_response())
}

/// Posts the announcement and keeps its identifier. A draw nobody could enter isn't
/// kept: its row goes when Discord refuses.
async fn publish(
    engine: &AEngine,
    guild_id: &str,
    draw: &mut Model,
    lang: Lang,
) -> Result<(), Failure> {
    let db = &engine.db;
    let posted = async {
        let look = Look::read(engine, guild_id, draw).await?;
        let message = announcement::open(draw, &look).notifying(Mentions::Members);
        let message_id = messages::post(&draw.channel_id, &message).await?;
        let kept = keep(db, draw, Column::MessageId, &message_id).await;
        if let Err(error) = kept {
            if let Err(error) = messages::remove(&draw.channel_id, &message_id, "").await {
                tracing::warn!(%error, message_id, "annonce de giveaway non supprimée");
            }
            return Err(Failure::from(error));
        }
        Ok(message_id)
    };
    match posted.await {
        Ok(message_id) => {
            draw.message_id = Some(message_id);
            Ok(())
        }
        Err(failure) => {
            if let Err(error) = Entity::delete_by_id(&draw.id).exec(db).await {
                tracing::error!(%error, giveaway = %draw.id, "giveaway non publié encore en base");
            }
            let reason = failure
                .said()
                .unwrap_or_else(|| t("api.internal").into_owned());
            let why = lang.get("bot.gvw_err_publish");
            Err(bad_request(&why.replace("{reason}", &reason)))
        }
    }
}

/// The event on Discord, which leads to the announcement. The draw lives without it.
async fn plan(db: &ADb, guild_id: &str, draw: &mut Model, channel_name: &str) -> Result<(), DbErr> {
    let told = Told {
        title: &draw.prize,
        description: draw.description.as_deref(),
        guild_id,
        channel_id: Some(&draw.channel_id),
        channel_name,
        message_id: draw.message_id.as_deref(),
    };
    let event = Mirrored::leading_to(&told, not_gone_by(draw.ends_at), EVENT_LASTS);
    if let Some(event_id) = mirrored_events::create(guild_id, &event).await {
        keep(db, draw, Column::DiscordEventId, &event_id).await?;
        draw.discord_event_id = Some(event_id);
    }
    Ok(())
}

async fn keep(db: &ADb, draw: &Model, column: Column, id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(column, Expr::value(id))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(draw.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}
