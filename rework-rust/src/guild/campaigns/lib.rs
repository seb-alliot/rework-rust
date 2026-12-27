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
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{Condition, JoinType};

use base_web::response::Failure;
use base_writing::format::iso_date;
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
struct CampaignsAnswer<'a> {
    campaigns: Vec<ShownCampaign<'a>>,
}

/// `GET /campaigns`: every campaign, the latest first, with its steps in
/// order.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let campaigns = search!(campaign::Entity => GuildId eq data_id, desc CreatedAt)
        .all(db)
        .await?;
    if campaigns.is_empty() {
        let campaigns = Vec::new();
        return Ok(Json(CampaignsAnswer { campaigns }).into_response());
    }
    let campaign_ids: Vec<&str> = campaigns
        .iter()
        .map(|campaign| campaign.id.as_str())
        .collect();
    let steps = search!(step::Entity => CampaignId in (campaign_ids), asc Position)
        .all(db)
        .await?;
    let mut by_campaign: HashMap<&str, Vec<&step::Model>> = HashMap::new();
    for step in &steps {
        by_campaign.entry(&step.campaign_id).or_default().push(step);
    }
    let campaigns: Vec<_> = campaigns
        .iter()
        .map(|campaign| {
            let own = by_campaign.remove(campaign.id.as_str());
            campaign_with_steps(campaign, own.unwrap_or_default())
        })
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
    let totals = step::Entity::find()
        .select_only()
        .column_as(step::Column::RecipientCount.sum(), "recipients")
        .column_as(step::Column::DeliveredCount.sum(), "delivered")
        .column_as(step::Column::FailedCount.sum(), "failed")
        .column_as(step::Column::ReactionCount.sum(), "reactions")
        .filter(step::Column::CampaignId.eq(campaign_id.as_str()))
        .into_tuple::<(Option<i64>, Option<i64>, Option<i64>, Option<i64>)>()
        .one(db);
    let joins = async {
        let (Some(code), Some(started)) = (&campaign.invite_code, campaign.start_at) else {
            return Ok(0);
        };
        search!(member_invite::Entity =>
            GuildId eq campaign.guild_id.as_str(),
            InviteCode eq code.as_str(),
            JoinedAt gte started)
        .count(db)
        .await
    };
    let (totals, joins) = tokio::try_join!(totals, joins)?;
    // The sums of a campaign without a step are empty.
    let (recipients, delivered, failed, reactions) = totals.unwrap_or_default();
    let report = ShownReport {
        recipients: recipients.unwrap_or(0),
        delivered: delivered.unwrap_or(0),
        failed: failed.unwrap_or(0),
        reactions: reactions.unwrap_or(0),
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownCampaign<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    status: &'static str,
    start_at: Option<String>,
    audience_role_ids: &'a [String],
    audience_exclude_role_ids: &'a [String],
    audience_min_level: Option<i32>,
    audience_min_tenure_days: Option<i32>,
    audience_inactive_days: Option<i32>,
    target_guild_ids: &'a [String],
    invite_code: Option<&'a str>,
    created_by_user_id: Option<&'a str>,
    created_at: String,
    updated_at: String,
    steps: Vec<ShownStep<'a>>,
}

/// The campaign with its own `steps`, in the order they come.
fn campaign_with_steps<'a>(
    campaign: &'a campaign::Model,
    steps: impl IntoIterator<Item = &'a step::Model>,
) -> ShownCampaign<'a> {
    ShownCampaign {
        id: &campaign.id,
        guild_id: &campaign.guild_id,
        name: &campaign.name,
        description: campaign.description.as_deref(),
        status: campaign.status.db_value(),
        start_at: campaign.start_at.as_ref().map(iso_date),
        audience_role_ids: campaign.audience_role_ids.as_deref().unwrap_or_default(),
        audience_exclude_role_ids: campaign
            .audience_exclude_role_ids
            .as_deref()
            .unwrap_or_default(),
        audience_min_level: campaign.audience_min_level,
        audience_min_tenure_days: campaign.audience_min_tenure_days,
        audience_inactive_days: campaign.audience_inactive_days,
        target_guild_ids: campaign.target_guild_ids.as_deref().unwrap_or_default(),
        invite_code: campaign.invite_code.as_deref(),
        created_by_user_id: campaign.created_by_user_id.as_deref(),
        created_at: iso_date(&campaign.created_at),
        updated_at: iso_date(&campaign.updated_at),
        steps: steps.into_iter().map(shown_step).collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownStep<'a> {
    id: &'a str,
    campaign_id: &'a str,
    position: i32,
    offset_minutes: i32,
    delivery: &'static str,
    channel_id: Option<&'a str>,
    content: &'a str,
    embed: Option<&'a Value>,
    status: &'static str,
    sent_at: Option<String>,
    message_id: Option<&'a str>,
    last_error: Option<&'a str>,
    recipient_count: i32,
    delivered_count: i32,
    failed_count: i32,
    reaction_count: i32,
    metrics_at: Option<String>,
    created_at: String,
    updated_at: String,
}

fn shown_step(step: &step::Model) -> ShownStep<'_> {
    ShownStep {
        id: &step.id,
        campaign_id: &step.campaign_id,
        position: step.position,
        offset_minutes: step.offset_minutes,
        delivery: step.delivery.db_value(),
        channel_id: step.channel_id.as_deref(),
        content: &step.content,
        embed: step.embed.as_ref(),
        status: step.status.db_value(),
        sent_at: step.sent_at.as_ref().map(iso_date),
        message_id: step.message_id.as_deref(),
        last_error: step.last_error.as_deref(),
        recipient_count: step.recipient_count,
        delivered_count: step.delivered_count,
        failed_count: step.failed_count,
        reaction_count: step.reaction_count,
        metrics_at: step.metrics_at.as_ref().map(iso_date),
        created_at: iso_date(&step.created_at),
        updated_at: iso_date(&step.updated_at),
    }
}
