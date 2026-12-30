//! `/leveling/boosts`: the periods during which every gain of experience is
//! multiplied. The bot applies them, and tells of their start and their end.
use runique::chrono::TimeDelta;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::IntoActiveModel;
use runique::{prelude::*, translation::t};

use super::{LEVELING, Right, enter_to_change, enter_to_read};
use base_database::{db::now, whole_row::whole_row};
use base_redis::shared_with_bot::{forget_key, forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::is_discord_id,
    sent_values::{cut_text, date_in, number, text},
};
use entities_progression::xp_boost::{ActiveModel, Entity};
use guild_core::{access::Own, network::data_server_of};

const LOWEST_MULTIPLIER: f64 = 1.1;
const HIGHEST_MULTIPLIER: f64 = 5.0;
/// A longer one is no longer an event, but another setting of the gains.
const LONGEST: TimeDelta = TimeDelta::days(31);
const LONGEST_LABEL: usize = 80;

/// How long a boost stays in the list once it is over.
const SHOWN_AFTER: TimeDelta = TimeDelta::days(30);
const MOST_SHOWN: u64 = 50;

#[derive(Deserialize)]
pub struct BoostInPath {
    boost_id: String,
}

#[derive(Serialize)]
pub struct BoostsAnswer {
    pub boosts: Vec<Value>,
}

#[derive(Serialize)]
pub struct BoostAnswer {
    pub boost: Value,
}

/// `GET /leveling/boosts`: those to come, under way and over for less than a
/// month. The ones birthdays give to a single member aren't among them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, LEVELING).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let boosts = search!(Entity =>
        GuildId eq data_id,
        UserId isnull,
        EndsAt gt now() - SHOWN_AFTER,
        desc StartsAt
    )
    .limit(MOST_SHOWN)
    .all(db)
    .await?;
    let boosts = boosts.iter().map(whole_row).collect();
    Ok(Json(BoostsAnswer { boosts }).into_response())
}

/// `POST /leveling/boosts`: `{ multiplier, startsAt, endsAt, label,
/// announceChannelId }`.
pub async fn plan(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member, LEVELING, Right::Configure).await?;
    let planned = sent_boost(&sent, now())
        .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &t(why)))?;
    let boost = ActiveModel {
        guild_id: Set(data_server_of(db, &member.guild_id, Entity).await),
        created_by_id: Set(Some(member.session.user_id.clone())),
        ..planned
    }
    .insert(db)
    .await?;

    forget_boosts(&engine, &member.guild_id).await;
    let boost = whole_row(&boost);
    Ok(Json(BoostAnswer { boost }).into_response())
}

/// `DELETE /leveling/boosts/{boost_id}`: one under way ends now, and the bot
/// tells it; the others are removed.
pub async fn stop(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(BoostInPath { boost_id }): Path<BoostInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member, LEVELING, Right::Delete).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let boost = search!(Entity => Id eq boost_id, GuildId eq data_id, UserId isnull)
        .first(db)
        .await?;
    let Some(boost) = boost else {
        let why = t("api.xp_boost_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let now = now();
    if boost.starts_at <= now && now < boost.ends_at {
        let mut boost = boost.into_active_model();
        boost.ends_at = Set(now);
        boost.update(db).await?;
    } else {
        boost.delete(db).await?;
    }

    forget_boosts(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// The boost asked for, or the key of why it can't be. Without a start, or with
/// one in the past, it starts now.
fn sent_boost(sent: &Value, now: NaiveDateTime) -> Result<ActiveModel, &'static str> {
    let multiplier = number(sent.get("multiplier"))
        .map(|multiplier| (multiplier * 100.0).round() / 100.0)
        .filter(|multiplier| (LOWEST_MULTIPLIER..=HIGHEST_MULTIPLIER).contains(multiplier))
        .ok_or("api.xp_boost_multiplier_invalid")?;
    let date = |name: &str| sent[name].as_str().and_then(date_in);
    let starts_at = match &sent["startsAt"] {
        Value::Null => Some(now),
        Value::String(start) if start.is_empty() => Some(now),
        _ => date("startsAt"),
    };
    let (Some(starts_at), Some(ends_at)) = (starts_at, date("endsAt")) else {
        return Err("api.xp_boost_period_invalid");
    };
    let starts_at = Ord::max(starts_at, now);
    if ends_at <= starts_at {
        return Err("api.xp_boost_period_invalid");
    }
    if ends_at - starts_at > LONGEST {
        return Err("api.xp_boost_too_long");
    }
    let label = cut_text(text(sent.get("label")), LONGEST_LABEL);
    let channel_id = sent["announceChannelId"].as_str();
    Ok(ActiveModel {
        multiplier: Set(multiplier),
        starts_at: Set(starts_at),
        ends_at: Set(ends_at),
        label: Set(Some(label.to_string()).filter(|label| !label.is_empty())),
        announce_channel_id: Set(channel_id
            .filter(|id| is_discord_id(id))
            .map(str::to_string)),
        ..Default::default()
    })
}

/// The bot keeps the boosts of a server a minute: each message reads them.
async fn forget_boosts(engine: &AEngine, guild_id: &str) {
    forget_key(engine, &format!("guild:{guild_id}:xp_boosts")).await;
    forget_server_at_once(engine, guild_id).await;
}
