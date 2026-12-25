//! `GET /appeals` and `/appeals/{appeal_id}`: the appeals of a server, and one
//! of them with what the staff needs to judge it.
mod answers;

pub use answers::{AppealAnswer, AppealsAnswer, ListedEarlierAppeal, ListedPastSanction};
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_sanctions::{
    ban_appeal as appeal, ban_appeal::BanAppealStatus, ban_appeal_sanction as contested, sanction,
};
use guild_core::{access::InGuild, network::data_server};

/// The most appeals listed, and the most sanctions shown of a member's record.
const MOST_APPEALS: u64 = 200;
const MOST_OF_RECORD: u64 = 25;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    status: String,
}

#[derive(Deserialize)]
pub struct AppealInPath {
    appeal_id: String,
}

/// `GET /appeals?status=`: the latest appeals first, each with the sanctions
/// it contests.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let status = match asked.status.as_str() {
        "" => None,
        sent => Some(status_named(sent).ok_or_else(|| {
            Failure::refused(StatusCode::BAD_REQUEST, &t("api.appeal_status_invalid"))
        })?),
    };
    let data_id = data_server(db, &member.guild_id).await;

    let mut appeals = appeal::Entity::find().filter(appeal::Column::GuildId.eq(data_id));
    if let Some(status) = status {
        appeals = appeals.filter(appeal::Column::Status.eq(status));
    }
    let appeals = appeals
        .order_by_desc(appeal::Column::CreatedAt)
        .limit(MOST_APPEALS)
        .all(db)
        .await?;

    let contested: Vec<(
        String,
        String,
        contested::SanctionType,
        contested::AppealItemOutcome,
    )> = if appeals.is_empty() {
        Vec::new()
    } else {
        contested::Entity::find()
            .select_only()
            .columns([
                contested::Column::AppealId,
                contested::Column::Id,
                contested::Column::SanctionType,
                contested::Column::Outcome,
            ])
            .filter(contested::Column::AppealId.is_in(appeals.iter().map(|one| one.id.as_str())))
            .order_by_asc(contested::Column::CreatedAt)
            .into_tuple()
            .all(db)
            .await?
    };

    let appeals: Vec<Value> = appeals
        .iter()
        .map(|one| {
            let sanctions: Vec<_> = contested
                .iter()
                .filter(|(appeal_id, ..)| *appeal_id == one.id)
                .map(|(_, id, kind, outcome)| {
                    json!({
                        "id": id,
                        "sanctionType": kind.db_value(),
                        "outcome": outcome.db_value(),
                    })
                })
                .collect();
            let mut shown = appeal_as_json(one);
            shown["sanctions"] = Value::Array(sanctions);
            shown
        })
        .collect();
    Ok(Json(AppealsAnswer { appeals }).into_response())
}

/// `GET /appeals/{appeal_id}`: the appeal, the member's whole record and
/// their earlier appeals. The record keeps the sanctions already cancelled:
/// the staff judges with them in sight.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(AppealInPath { appeal_id }): Path<AppealInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let found = appeal::Entity::find_by_id(appeal_id.as_str())
        .filter(appeal::Column::GuildId.eq(data_id.as_str()))
        .one(db)
        .await?;
    let Some(found) = found else {
        let why = t("api.appeal_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let contested = contested::Entity::find()
        .filter(contested::Column::AppealId.eq(appeal_id.as_str()))
        .order_by_asc(contested::Column::CreatedAt)
        .all(db);
    let (contested, record, earlier) = tokio::try_join!(
        contested,
        record_of(db, &data_id, &found.user_id),
        earlier_appeals(db, &data_id, &found),
    )?;

    let mut appeal = appeal_as_json(&found);
    appeal["sanctions"] = contested.iter().map(contested_shown).collect();
    Ok(Json(AppealAnswer {
        appeal,
        sanctions: record,
        previous_appeals: earlier,
    })
    .into_response())
}

fn status_named(sent: &str) -> Option<BanAppealStatus> {
    use BanAppealStatus::{Accepted, Denied, DeniedPermanent, NeedsInfo, Pending};
    [Pending, NeedsInfo, Accepted, Denied, DeniedPermanent]
        .into_iter()
        .find(|status| status.db_value() == sent)
}

fn appeal_as_json(appeal: &appeal::Model) -> Value {
    json!({
        "id": appeal.id,
        "guildId": appeal.guild_id,
        "userId": appeal.user_id,
        "userTag": appeal.user_tag,
        "avatar": appeal.avatar,
        "data": appeal.data,
        "formId": appeal.form_id,
        "status": appeal.status.db_value(),
        "banReason": appeal.ban_reason,
        "staffChannelId": appeal.staff_channel_id,
        "staffMessageId": appeal.staff_message_id,
        "infoRequest": appeal.info_request,
        "infoResponse": appeal.info_response,
        "infoRequestedAt": appeal.info_requested_at.as_ref().map(iso_date),
        "messages": appeal.messages,
        "decidedByUserId": appeal.decided_by_user_id,
        "decidedByTag": appeal.decided_by_tag,
        "decisionReason": appeal.decision_reason,
        "decidedAt": appeal.decided_at.as_ref().map(iso_date),
        "dmDelivered": appeal.dm_delivered,
        "createdAt": iso_date(&appeal.created_at),
        "updatedAt": iso_date(&appeal.updated_at),
    })
}

fn contested_shown(sanction: &contested::Model) -> Value {
    json!({
        "id": sanction.id,
        "appealId": sanction.appeal_id,
        "guildId": sanction.guild_id,
        "sanctionId": sanction.sanction_id,
        "sanctionType": sanction.sanction_type.db_value(),
        "sanctionReason": sanction.sanction_reason,
        "sanctionCreatedAt": iso_date(&sanction.sanction_created_at),
        "moderatorUserId": sanction.moderator_user_id,
        "moderatorTag": sanction.moderator_tag,
        "memberStatement": sanction.member_statement,
        "outcome": sanction.outcome.db_value(),
        "outcomeNote": sanction.outcome_note,
        "decidedAt": sanction.decided_at.as_ref().map(iso_date),
        "decidedByUserId": sanction.decided_by_user_id,
        "decidedByTag": sanction.decided_by_tag,
        "createdAt": iso_date(&sanction.created_at),
        "updatedAt": iso_date(&sanction.updated_at),
    })
}

/// The member's latest sanctions on the server, archived ones included.
async fn record_of<'a>(
    db: &'a ADb,
    data_id: &'a str,
    user_id: &'a str,
) -> Result<Vec<ListedPastSanction<'a>>, DbErr> {
    type Row = (
        String,
        sanction::SanctionType,
        sanction::SanctionStatus,
        String,
        NaiveDateTime,
        Option<String>,
        Option<NaiveDateTime>,
        bool,
    );
    let record: Vec<Row> = sanction::Entity::find()
        .select_only()
        .columns([
            sanction::Column::Id,
            sanction::Column::Kind,
            sanction::Column::Status,
            sanction::Column::Reason,
            sanction::Column::CreatedAt,
            sanction::Column::ModeratorTag,
            sanction::Column::ArchivedAt,
            sanction::Column::Appealable,
        ])
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::TargetUserId.eq(user_id))
        .order_by_desc(sanction::Column::CreatedAt)
        .limit(MOST_OF_RECORD)
        .into_tuple()
        .all(db)
        .await?;
    Ok(record
        .into_iter()
        .map(
            |(id, kind, status, reason, created_at, moderator_tag, archived_at, appealable)| {
                ListedPastSanction {
                    id,
                    kind: kind.db_value(),
                    status: status.db_value(),
                    reason,
                    created_at: iso_date(&created_at),
                    moderator_tag,
                    archived_at: archived_at.as_ref().map(iso_date),
                    appealable,
                }
            },
        )
        .collect())
}

/// The other appeals of the same member, the latest first.
async fn earlier_appeals<'a>(
    db: &'a ADb,
    data_id: &'a str,
    appeal: &'a appeal::Model,
) -> Result<Vec<ListedEarlierAppeal<'a>>, DbErr> {
    type Row = (
        String,
        BanAppealStatus,
        NaiveDateTime,
        Option<NaiveDateTime>,
        Option<String>,
    );
    let earlier: Vec<Row> = appeal::Entity::find()
        .select_only()
        .columns([
            appeal::Column::Id,
            appeal::Column::Status,
            appeal::Column::CreatedAt,
            appeal::Column::DecidedAt,
            appeal::Column::DecisionReason,
        ])
        .filter(appeal::Column::GuildId.eq(data_id))
        .filter(appeal::Column::UserId.eq(appeal.user_id.as_str()))
        .filter(appeal::Column::Id.ne(appeal.id.as_str()))
        .order_by_desc(appeal::Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    Ok(earlier
        .into_iter()
        .map(
            |(id, status, created_at, decided_at, decision_reason)| ListedEarlierAppeal {
                id,
                status: status.db_value(),
                created_at: iso_date(&created_at),
                decided_at: decided_at.as_ref().map(iso_date),
                decision_reason,
            },
        )
        .collect())
}
