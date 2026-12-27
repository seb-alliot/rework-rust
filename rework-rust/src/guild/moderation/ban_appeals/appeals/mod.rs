//! `GET /appeals` and `/appeals/{appeal_id}`: the appeals of a server, and one
//! of them with what the staff needs to judge it.
mod answers;

use answers::{
    AppealAnswer, AppealsAnswer, ContestedLine, Contesting, ListedEarlierAppeal,
    ListedPastSanction, ShownAppeal, ShownContested,
};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::enter;
use base_web::response::Failure;
use base_writing::format::iso_date;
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

    let mut contested = contested_by(db, &appeals).await?;
    let appeals = appeals
        .iter()
        .map(|one| Contesting {
            appeal: ShownAppeal::of(one),
            sanctions: contested.remove(&one.id).unwrap_or_default(),
        })
        .collect();
    Ok(Json(AppealsAnswer { appeals }).into_response())
}

/// The sanctions each of `appeals` contests, in the order they were added.
async fn contested_by(
    db: &ADb,
    appeals: &[appeal::Model],
) -> Result<HashMap<String, Vec<ContestedLine>>, DbErr> {
    let mut contested: HashMap<_, Vec<_>> = HashMap::new();
    if appeals.is_empty() {
        return Ok(contested);
    }
    let sanctions = contested::Entity::find()
        .select_only()
        .columns([
            contested::Column::AppealId,
            contested::Column::Id,
            contested::Column::SanctionType,
            contested::Column::Outcome,
        ])
        .filter(contested::Column::AppealId.is_in(appeals.iter().map(|one| one.id.as_str())))
        .order_by_asc(contested::Column::CreatedAt)
        .into_tuple::<(
            String,
            String,
            contested::SanctionType,
            contested::AppealItemOutcome,
        )>()
        .all(db)
        .await?;
    for (appeal_id, id, kind, outcome) in sanctions {
        contested.entry(appeal_id).or_default().push(ContestedLine {
            id,
            sanction_type: kind.db_value(),
            outcome: outcome.db_value(),
        });
    }
    Ok(contested)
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

    Ok(Json(AppealAnswer {
        appeal: Contesting {
            appeal: ShownAppeal::of(&found),
            sanctions: contested.iter().map(ShownContested::of).collect(),
        },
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

/// The member's latest sanctions on the server, archived ones included.
async fn record_of(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Vec<ListedPastSanction>, DbErr> {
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
async fn earlier_appeals(
    db: &ADb,
    data_id: &str,
    appeal: &appeal::Model,
) -> Result<Vec<ListedEarlierAppeal>, DbErr> {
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
