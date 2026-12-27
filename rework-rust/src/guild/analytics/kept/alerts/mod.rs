//! `/analytics/alerts`: "tell me when the activity drops by 30 %". The bot
//! weighs the rules every five minutes; here they are read and written.
mod alert_rules;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use crate::{enter, enter_to_configure, formulaires::AlertRule};
use alert_rules::{ShownEvent, ShownRule, rule_as_json, rule_in, shown_event, wrong_field};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_measures::{
    analytics_alert_event as event,
    analytics_alert_rule::{ActiveModel, Column, Entity, Model},
};
use form_shared::{save_in_row, why_refused};
use guild_core::{
    access::{InGuild, Own},
    hold_server,
};

const MOST_PER_SERVER: u64 = 30;

const EVENTS_SHOWN: u64 = 50;

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
}

#[derive(Serialize)]
pub struct AlertsAnswer<'a> {
    pub rules: Vec<ShownRule<'a>>,
    pub events: Vec<ShownEvent<'a>>,
}

fn not_found() -> Failure {
    let why = t("api.analytics_alert_not_found");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

/// `GET /analytics/alerts`: the rules, the oldest first, and the last times
/// one of them rang. The free plan reads them too.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let rules = search!(Entity => GuildId eq guild_id, asc CreatedAt).all(db);
    let events = search!(event::Entity => GuildId eq guild_id, desc TriggeredAt)
        .limit(EVENTS_SHOWN)
        .all(db);
    let (rules, events) = tokio::try_join!(rules, events)?;
    Ok(Json(AlertsAnswer {
        rules: rules.iter().map(rule_as_json).collect(),
        events: events.iter().map(shown_event).collect(),
    })
    .into_response())
}

/// Refuses one rule too many. No other is added until the transaction ends.
async fn check_has_room(transaction: &DatabaseTransaction, guild_id: &str) -> Result<(), Failure> {
    hold_server(transaction, guild_id).await?;
    let kept = search!(Entity => GuildId eq guild_id)
        .into_select()
        .count(transaction)
        .await?;
    if kept >= MOST_PER_SERVER {
        let why = tf("api.analytics_alert_limit", &[MOST_PER_SERVER]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    Ok(())
}

/// Refuses a rule the server doesn't have.
async fn check_is_known(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    id: &str,
) -> Result<(), Failure> {
    let known = Entity::find_by_id(id)
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple::<String>()
        .one(transaction)
        .await?;
    known.map(|_| ()).ok_or_else(not_found)
}

async fn find_alert(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    Entity::find_by_id(id)
        .filter(Column::GuildId.eq(guild_id))
        .one(db)
        .await?
        .ok_or_else(not_found)
}

/// Saves the rule `sent` from the page: the rule `id`, or a new one without it. A
/// changed rule starts over, its next period is weighed again.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    id: Option<&str>,
    mut sent: AlertRule,
    request: &Page,
) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    // None of these is a field: the member can't send them.
    match id {
        Some(id) => {
            save_in_row(sent.forms_mut(), AlertRule::NAME, "id", id);
            sent.add_value("last_period_key", "");
        }
        None => {
            sent.add_value("guild_id", guild_id)
                .add_value("created_by_id", &member.session.user_id);
        }
    }
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    enter_to_configure(&engine.db, member).await?;
    let transaction = request.db_atomic().await?;
    match id {
        Some(id) => check_is_known(&transaction, guild_id, id).await?,
        None => check_has_room(&transaction, guild_id).await?,
    }
    if let Err(form) = Box::pin(form.save(&transaction)).await {
        return Err(why_refused(form.forms()));
    }
    transaction.commit().await?;
    forget_server_at_once(engine, guild_id).await;
    Ok(())
}

/// `POST /analytics/alerts`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = rule_in(&body).map_err(wrong_field)?;

    let guild_id = member.guild_id.as_str();
    let transaction = db.begin().await?;
    check_has_room(&transaction, guild_id).await?;
    let rule = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        name: Set(sent.name),
        metric: Set(sent.metric),
        condition: Set(sent.condition),
        threshold: Set(sent.threshold),
        window: Set(sent.window),
        channel_id: Set(sent.channel_id),
        notify_channel_id: Set(sent.notify_channel_id),
        notify_user_ids: Set(Some(sent.notify_user_ids)),
        enabled: Set(sent.enabled),
        cooldown_hours: Set(sent.cooldown_hours),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(rule_as_json(&rule))).into_response())
}

/// `PUT /analytics/alerts/{id}`: a changed rule starts over, its next period
/// is weighed again.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let sent = rule_in(&body).map_err(wrong_field)?;

    let mut rule: ActiveModel = find_alert(db, &member.guild_id, &id).await?.into();
    rule.name = Set(sent.name);
    rule.metric = Set(sent.metric);
    rule.condition = Set(sent.condition);
    rule.threshold = Set(sent.threshold);
    rule.window = Set(sent.window);
    rule.channel_id = Set(sent.channel_id);
    rule.notify_channel_id = Set(sent.notify_channel_id);
    rule.notify_user_ids = Set(Some(sent.notify_user_ids));
    rule.enabled = Set(sent.enabled);
    rule.cooldown_hours = Set(sent.cooldown_hours);
    rule.last_period_key = Set(None);
    rule.update(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /analytics/alerts/{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
