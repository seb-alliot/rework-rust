//! `/api/dashboard/guilds/{guild_id}/campaigns`: the messages the server
//! sends in several steps to part of its members, and what came of them.
//!
//! Counting the audience stays with the bot, which knows every member; so does
//! sending the steps when they are due.
pub mod changes;
mod sent_fields;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    common::{format::iso_date, response::Failure},
    entities::{campaign, campaign_step as step, member_invite},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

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
    let campaigns: Vec<Value> = campaigns
        .iter()
        .map(|campaign| shown_with(campaign, &steps))
        .collect();
    Ok(Json(json!({ "campaigns": campaigns })).into_response())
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
    let report = json!({
        "recipients": total(|step| step.recipient_count),
        "delivered": total(|step| step.delivered_count),
        "failed": total(|step| step.failed_count),
        "reactions": total(|step| step.reaction_count),
        "joins": joins,
    });
    Ok(Json(json!({ "report": report })).into_response())
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.campaign_not_found"))
}

/// The campaign with its own among `steps`, in the order they come.
fn shown_with(campaign: &campaign::Model, steps: &[step::Model]) -> Value {
    let mut shown = shown(campaign);
    shown["steps"] = steps
        .iter()
        .filter(|step| step.campaign_id == campaign.id)
        .map(shown_step)
        .collect();
    shown
}

fn shown(campaign: &campaign::Model) -> Value {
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
