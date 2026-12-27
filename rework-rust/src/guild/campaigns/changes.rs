//! Writing a campaign, removing it, starting it and stopping it. The bot sends
//! nothing at that moment: every minute, it looks in the database for the steps
//! that are due.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{
    CampaignInPath, campaign_with_steps, enter, not_found,
    sent_fields::{bad_request, fields, ids, steps},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_discord::server_content::server;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::text};
use entities_channels::{
    campaign::{self, CampaignStatus},
    campaign_step as step,
    campaign_step::{CampaignDelivery, CampaignStepStatus},
};
use guild_core::{access::InGuild, journal};

/// `POST /campaigns`: a new campaign, which stays a draft until it is started.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    if text(body.get("name")).is_empty() {
        return Err(bad_request(&t("api.campaign_name_missing")));
    }
    let steps = steps(body.get("steps"))?;
    let mut row = fields(&body)?;
    check_targets(&member, body.get("targetGuildIds")).await?;
    row.guild_id = Set(data_id);
    row.created_by_user_id = Set(Some(member.session.user_id.clone()));

    let transaction = db.begin().await?;
    let campaign = row.insert(&transaction).await?;
    let count = steps.len();
    add_steps(&transaction, &campaign.id, steps).await?;
    let steps = steps_of(&transaction, &campaign.id).await?;
    transaction.commit().await?;

    let details = format!("{} · {count} étape(s)", campaign.name);
    note(&engine, &member, "Création de campagne", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    let answer = json!({ "campaign": campaign_with_steps(&campaign, &steps) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// `PATCH /campaigns/{campaign_id}`: only what is sent changes. The steps sent
/// replace all of those in place, in a draft only: those of a campaign that has
/// left hold what came of them.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CampaignInPath { campaign_id }): Path<CampaignInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let existing = campaign::Entity::find_by_id(campaign_id.as_str())
        .filter(campaign::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let sent_steps = body.get("steps");
    if sent_steps.is_some() {
        check_draft(&existing)?;
    }
    let mut row = fields(&body)?;
    let steps = sent_steps.map(|sent| steps(Some(sent))).transpose()?;
    check_targets(&member, body.get("targetGuildIds")).await?;

    let transaction = db.begin().await?;
    let existing = locked(&transaction, &campaign_id, &data_id).await?;
    if let Some(steps) = steps {
        // It may have been started since it was read.
        check_draft(&existing)?;
        step::Entity::delete_many()
            .filter(step::Column::CampaignId.eq(campaign_id.as_str()))
            .exec(&transaction)
            .await?;
        add_steps(&transaction, &campaign_id, steps).await?;
    }
    row.id = Set(campaign_id);
    let campaign = row.update(&transaction).await?;
    // A draft is still being written: only what is due to leave is checked.
    if matches!(
        campaign.status,
        CampaignStatus::Scheduled | CampaignStatus::Running
    ) {
        check_audience(&transaction, &campaign).await?;
    }
    let steps = steps_of(&transaction, &campaign.id).await?;
    transaction.commit().await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "campaign": campaign_with_steps(&campaign, &steps) })).into_response())
}

/// `DELETE /campaigns/{campaign_id}`: its steps go with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CampaignInPath { campaign_id }): Path<CampaignInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let removed = campaign::Entity::delete_many()
        .filter(campaign::Column::Id.eq(campaign_id.as_str()))
        .filter(campaign::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_found());
    }
    note(&engine, &member, "Suppression de campagne", &campaign_id).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

/// `POST /campaigns/{campaign_id}/status`: `{ status }`, to start a campaign,
/// cancel it or make it a draft again. The bot alone says that it runs, then
/// that it is over.
pub async fn change_status(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CampaignInPath { campaign_id }): Path<CampaignInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let transaction = db.begin().await?;
    let existing = locked(&transaction, &campaign_id, &data_id).await?;
    let wanted = match body.get("status").and_then(Value::as_str) {
        Some("SCHEDULED") => CampaignStatus::Scheduled,
        Some("CANCELLED") => CampaignStatus::Cancelled,
        Some("DRAFT") => CampaignStatus::Draft,
        _ => return Err(bad_request(&t("api.campaign_status_refused"))),
    };
    if wanted == CampaignStatus::Scheduled {
        if existing.start_at.is_none() {
            return Err(bad_request(&t("api.campaign_without_date")));
        }
        check_audience(&transaction, &existing).await?;
    }
    if wanted == CampaignStatus::Draft {
        // The steps that failed are sent again when it restarts.
        step::Entity::update_many()
            .set(step::ActiveModel {
                status: Set(CampaignStepStatus::Pending),
                last_error: Set(None),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(step::Column::CampaignId.eq(campaign_id.as_str()))
            .filter(step::Column::Status.eq(CampaignStepStatus::Failed))
            .exec(&transaction)
            .await?;
    }
    let action = format!("Campagne : {}", wanted.db_value());
    let row = campaign::ActiveModel {
        id: Set(campaign_id),
        status: Set(wanted),
        ..Default::default()
    };
    let campaign = row.update(&transaction).await?;
    let steps = steps_of(&transaction, &campaign.id).await?;
    transaction.commit().await?;

    note(&engine, &member, &action, &existing.name).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "campaign": campaign_with_steps(&campaign, &steps) })).into_response())
}

/// The campaign, which nobody else changes until the end of `transaction`.
async fn locked(
    transaction: &DatabaseTransaction,
    campaign_id: &str,
    data_id: &str,
) -> Result<campaign::Model, Failure> {
    campaign::Entity::find_by_id(campaign_id)
        .filter(campaign::Column::GuildId.eq(data_id))
        .lock_exclusive()
        .one(transaction)
        .await?
        .ok_or_else(not_found)
}

fn check_draft(campaign: &campaign::Model) -> Result<(), Failure> {
    if campaign.status == CampaignStatus::Draft {
        return Ok(());
    }
    let why = t("api.campaign_steps_locked");
    Err(Failure::refused(StatusCode::CONFLICT, &why))
}

/// Refuses a campaign that would write privately to the whole server: a step
/// sent by direct message needs a criterion that leaves members out. The bot
/// says the API refuses it and never did.
async fn check_audience(
    transaction: &DatabaseTransaction,
    campaign: &campaign::Model,
) -> Result<(), Failure> {
    let names_roles =
        |roles: &Option<Vec<String>>| roles.as_ref().is_some_and(|ids| !ids.is_empty());
    // 0 keeps everyone, as no limit does.
    let narrows = |limit: Option<i32>| limit.is_some_and(|limit| limit > 0);
    if names_roles(&campaign.audience_role_ids)
        || names_roles(&campaign.audience_exclude_role_ids)
        || narrows(campaign.audience_min_level)
        || narrows(campaign.audience_min_tenure_days)
        || narrows(campaign.audience_inactive_days)
    {
        return Ok(());
    }
    let direct_step: Option<String> = step::Entity::find()
        .select_only()
        .column(step::Column::Id)
        .filter(step::Column::CampaignId.eq(campaign.id.as_str()))
        .filter(step::Column::Delivery.eq(CampaignDelivery::Dm))
        .into_tuple()
        .one(transaction)
        .await?;
    if direct_step.is_some() {
        return Err(bad_request(&t("api.campaign_direct_without_audience")));
    }
    Ok(())
}

/// Refuses a server the member doesn't manage on Discord: the campaign would
/// write there in their place. Administering Kotbo isn't enough.
async fn check_targets(member: &InGuild, sent: Option<&Value>) -> Result<(), Failure> {
    for target in sent.map(ids).unwrap_or_default() {
        if target != member.guild_id && !manages(&target, &member.session.user_id).await? {
            let why = t("api.campaign_targets_not_managed");
            return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
        }
    }
    Ok(())
}

async fn manages(guild_id: &str, user_id: &str) -> Result<bool, Failure> {
    if !is_discord_id(guild_id) {
        return Ok(false);
    }
    // Asked first: Discord tells nothing of the members of a server without the bot.
    let server = server::server(guild_id).await?;
    let Some(server) = &*server else {
        return Ok(false);
    };
    let member = server::member(guild_id, user_id).await?;
    let Some(member) = &*member else {
        return Ok(false);
    };
    Ok(server.is_admin(member))
}

async fn add_steps(
    transaction: &DatabaseTransaction,
    campaign_id: &str,
    mut steps: Vec<step::ActiveModel>,
) -> Result<(), DbErr> {
    for step in &mut steps {
        step.campaign_id = Set(campaign_id.to_string());
    }
    step::Entity::insert_many(steps)
        .exec_without_returning(transaction)
        .await?;
    Ok(())
}

async fn steps_of(
    transaction: &DatabaseTransaction,
    campaign_id: &str,
) -> Result<Vec<step::Model>, DbErr> {
    step::Entity::find()
        .filter(step::Column::CampaignId.eq(campaign_id))
        .order_by_asc(step::Column::Position)
        .all(transaction)
        .await
}

async fn note(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Campagnes",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
}
