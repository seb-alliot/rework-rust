//! `/api/dashboard/guilds/{guild_id}/campaigns`: the messages the server
//! sends in several steps to part of its members, and what came of them.
//!
//! Counting the audience stays with the bot, which knows every member; so does
//! sending the steps when they are due.
pub mod changes;
pub mod formulaires;
mod routes;
mod sent_fields;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{Condition, JoinType};

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_channels::{campaign, campaign_step as step};
use entities_measures::member_invite;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};
use sea_query::ExprTrait;

/// The module, and its section.
const CAMPAIGNS: &str = "campaigns";

#[derive(Deserialize)]
pub struct CampaignInPath {
    campaign_id: String,
}

/// Refuses a server where the module is off and anyone but an administrator.
/// Gives the server whose data this one uses.
async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    Sections::of(db, member, CAMPAIGNS).await?;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

#[derive(Serialize)]
pub struct CampaignsAnswer {
    pub campaigns: Vec<Value>,
}

/// `GET /campaigns`: every campaign, the latest first, with its steps in
/// order.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let campaigns = campaign::Entity::find()
        .filter(campaign::Column::GuildId.eq(data_id))
        .order_by_desc(campaign::Column::CreatedAt)
        .all(db)
        .await?;
    if campaigns.is_empty() {
        return Ok(Json(json!({ "campaigns": [] })).into_response());
    }
    let steps = step::Entity::find()
        .filter(
            step::Column::CampaignId.is_in(campaigns.iter().map(|campaign| campaign.id.as_str())),
        )
        .order_by_asc(step::Column::Position)
        .all(db)
        .await?;
    let campaigns: Vec<_> = campaigns
        .iter()
        .map(|campaign| campaign_with_steps(campaign, &steps))
        .collect();
    Ok(Json(CampaignsAnswer { campaigns }).into_response())
}

#[derive(Serialize)]
pub struct ReportAnswer {
    pub report: ShownReport,
}

#[derive(Serialize)]
pub struct ShownReport {
    pub recipients: i64,
    pub delivered: i64,
    pub failed: i64,
    pub reactions: i64,
    pub joins: u64,
}

/// `GET /campaigns/{campaign_id}/report`: how many members the steps
/// reached, and how many joined through the campaign's invitation since it
/// started.
pub async fn read_report(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CampaignInPath { campaign_id }): Path<CampaignInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let campaign = campaign::Entity::find_by_id(campaign_id.as_str())
        .filter(campaign::Column::GuildId.eq(data_id))
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    let steps = step::Entity::find()
        .filter(step::Column::CampaignId.eq(campaign_id.as_str()))
        .all(db)
        .await?;
    let total = |count: fn(&step::Model) -> i32| -> i64 {
        steps.iter().map(|step| i64::from(count(step))).sum()
    };
    let joins = match (&campaign.invite_code, campaign.start_at) {
        (Some(code), Some(started)) => {
            member_invite::Entity::find()
                .filter(member_invite::Column::GuildId.eq(campaign.guild_id.as_str()))
                .filter(member_invite::Column::InviteCode.eq(code.as_str()))
                .filter(member_invite::Column::JoinedAt.gte(started))
                .count(db)
                .await?
        }
        _ => 0,
    };
    let report = ShownReport {
        recipients: total(|step| step.recipient_count),
        delivered: total(|step| step.delivered_count),
        failed: total(|step| step.failed_count),
        reactions: total(|step| step.reaction_count),
        joins,
    };
    Ok(Json(ReportAnswer { report }).into_response())
}

/// How many members joined through the invitation of each campaign of the server
/// since it started: the `joins` of [`read_report`], for all of them at once.
/// Whoever calls it has gone through [`read`].
pub async fn joins_of_each(db: &ADb, guild_id: &str) -> Result<HashMap<String, i64>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let through_invite = campaign::Entity::belongs_to(member_invite::Entity)
        .from(campaign::Column::GuildId)
        .to(member_invite::Column::GuildId)
        .on_condition(|campaigns, invites| {
            let invited = |column| Expr::col((invites.clone(), column));
            Condition::all()
                .add(
                    invited(member_invite::Column::InviteCode)
                        .equals((campaigns.clone(), campaign::Column::InviteCode)),
                )
                .add(
                    invited(member_invite::Column::JoinedAt)
                        .gte(Expr::col((campaigns, campaign::Column::StartAt))),
                )
        });
    let joins: Vec<(String, i64)> = campaign::Entity::find()
        .select_only()
        .column(campaign::Column::Id)
        .column_as(member_invite::Column::Id.count(), "joins")
        .join(JoinType::InnerJoin, through_invite.into())
        .filter(campaign::Column::GuildId.eq(data_id))
        .group_by(campaign::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    Ok(joins.into_iter().collect())
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.campaign_not_found"))
}

/// The campaign with its own among `steps`, in the order they come.
fn campaign_with_steps(campaign: &campaign::Model, steps: &[step::Model]) -> Value {
    let mut shown = campaign_as_json(campaign);
    shown["steps"] = steps
        .iter()
        .filter(|step| step.campaign_id == campaign.id)
        .map(shown_step)
        .collect();
    shown
}

fn campaign_as_json(campaign: &campaign::Model) -> Value {
    json!({
        "id": campaign.id,
        "guildId": campaign.guild_id,
        "name": campaign.name,
        "description": campaign.description,
        "status": campaign.status.db_value(),
        "startAt": campaign.start_at.as_ref().map(iso_date),
        "audienceRoleIds": campaign.audience_role_ids.as_deref().unwrap_or_default(),
        "audienceExcludeRoleIds": campaign.audience_exclude_role_ids.as_deref().unwrap_or_default(),
        "audienceMinLevel": campaign.audience_min_level,
        "audienceMinTenureDays": campaign.audience_min_tenure_days,
        "audienceInactiveDays": campaign.audience_inactive_days,
        "targetGuildIds": campaign.target_guild_ids.as_deref().unwrap_or_default(),
        "inviteCode": campaign.invite_code,
        "createdByUserId": campaign.created_by_user_id,
        "createdAt": iso_date(&campaign.created_at),
        "updatedAt": iso_date(&campaign.updated_at),
    })
}

fn shown_step(step: &step::Model) -> Value {
    json!({
        "id": step.id,
        "campaignId": step.campaign_id,
        "position": step.position,
        "offsetMinutes": step.offset_minutes,
        "delivery": step.delivery.db_value(),
        "channelId": step.channel_id,
        "content": step.content,
        "embed": step.embed,
        "status": step.status.db_value(),
        "sentAt": step.sent_at.as_ref().map(iso_date),
        "messageId": step.message_id,
        "lastError": step.last_error,
        "recipientCount": step.recipient_count,
        "deliveredCount": step.delivered_count,
        "failedCount": step.failed_count,
        "reactionCount": step.reaction_count,
        "metricsAt": step.metrics_at.as_ref().map(iso_date),
        "createdAt": iso_date(&step.created_at),
        "updatedAt": iso_date(&step.updated_at),
    })
}
