//! A draw starts, with its announcement on Discord and its event there when asked:
//! from the dashboard as from the command.
use runique::{
    chrono::TimeDelta,
    prelude::{
        serde_json::{self, Value},
        *,
    },
    translation::{Lang, t},
};

use crate::{
    draws::{
        conditions::server_conditions::{conditions_of, name_servers},
        display::{
            announcement,
            look::{Look, shown_item},
        },
        launching::asked::Asked,
    },
    settings,
};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Mentions},
    server_content::channels,
};
use base_web::response::Failure;
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use entities_team::staff_server_link as staff_link;
use guild_core::{
    mirrored_events::{self, Mirrored, Told, not_gone_by},
    network::data_server,
};

/// How long the event on Discord lasts, from the moment of the draw.
const EVENT_LASTS: TimeDelta = TimeDelta::hours(1);

async fn is_staff_server(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let links = search!(staff_link::Entity => StaffGuildId eq guild_id, Enabled eq true);
    Ok(links.count(db).await? > 0)
}

/// Starts the draw `user_id` asks for. What keeps it from starting is said in the
/// language of the server.
pub async fn start(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    asked: Asked<'_>,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let in_force = settings::in_force(engine, guild_id).await?;
    let lang = in_force.lang();
    let asked = asked.checked(lang)?;
    let wrong = |key: &str| Failure::wrong_saying(&lang.get(key));
    if is_staff_server(db, guild_id).await? {
        return Err(wrong("bot.gvw_err_staff_server"));
    }
    if let Some(item_id) = asked.item_id
        && shown_item(db, guild_id, item_id).await?.is_none()
    {
        return Err(wrong("bot.gvw_err_item"));
    }
    let channel = channels::to_write_in(guild_id, asked.channel_id).await?;
    let channel = channel.ok_or_else(|| wrong("bot.gvw_err_channel"))?;

    let settings = in_force.shown(guild_id);
    let conditions = asked.conditions;
    let mut conditions = conditions.unwrap_or_else(|| conditions_of(&settings));
    conditions.extend(asked.more_conditions);
    name_servers(&mut conditions).await;
    let look = Some(asked.look).filter(|look| !look.is_empty());
    let status = if asked.needs_staff {
        "PENDING"
    } else {
        "APPROVED"
    };
    let row = ActiveModel {
        guild_id: Set(data_id),
        channel_id: Set(asked.channel_id.to_string()),
        prize: Set(asked.prize.to_string()),
        description: Set(asked.description.map(str::to_string)),
        winner_count: Set(asked.winners),
        ends_at: Set(now() + TimeDelta::minutes(i64::from(asked.minutes))),
        rpg_xp: Set(asked.xp),
        rpg_coins: Set(asked.coins),
        rpg_item_id: Set(asked.item_id.map(str::to_string)),
        need_validation: Set(asked.needs_staff),
        validation_status: Set(status.to_string()),
        created_by_id: Set(Some(user_id.to_string())),
        style_overrides: Set(look.map(Value::Object)),
        ignore_bonuses: Set(asked.ignores_bonuses),
        conditions: Set(Some(serde_json::to_value(&conditions)?)),
        ..Default::default()
    };
    let mut draw = row.insert(db).await?;
    publish(engine, guild_id, &mut draw, lang).await?;
    if asked.plans_event {
        plan(db, guild_id, &mut draw, &channel.name).await?;
    }
    Ok(draw)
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
            Err(Failure::wrong_saying(&why.replace("{reason}", &reason)))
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
