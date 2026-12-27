//! The reputation of a member, for the page of their file.
use chrono::TimeDelta;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::{Condition, DerivePartialModel, QueryTrait};
use sea_query::{Asterisk, ExprTrait, Func};

use super::{PICTURE, REPUTATION};
use base_database::db::now;
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::{is_discord_id, iso_date};
use entities_progression::reputation_vote::{Column, Entity, ReputationVoteKind};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

const RECENT_DAYS: i64 = 7;
const LATEST: u64 = 5;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// The points received, the thanks among them and those of the week. The points
/// the staff gave or took count in the first alone.
async fn received(db: &ADb, data_id: &str, user_id: &str) -> Result<(i64, i64, i64), DbErr> {
    let thanks = || Condition::all().add(Column::Kind.eq(ReputationVoteKind::Vote));
    let week = now() - TimeDelta::days(RECENT_DAYS);
    let count = || Func::count(Expr::col(Asterisk));
    let counted: Option<(Option<i64>, i64, i64)> = Entity::find()
        .select_only()
        .column_as(Column::Value.sum(), "points")
        .expr_as(count().filter(thanks()), "thanks")
        .expr_as(
            count().filter(thanks().add(Column::CreatedAt.gte(week))),
            "this_week",
        )
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::ReceiverId.eq(user_id))
        .into_tuple()
        .one(db)
        .await?;
    let (points, thanks, this_week) = counted.unwrap_or_default();
    Ok((points.unwrap_or_default(), thanks, this_week))
}

/// How many members have more points than `user_id`, plus one: a tie shares its rank.
async fn rank_of(db: &ADb, data_id: &str, user_id: &str) -> Result<u64, DbErr> {
    let points = Entity::find()
        .select_only()
        .column_as(Column::Value.sum(), "points")
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::ReceiverId.eq(user_id))
        .into_query();
    let points = Expr::SubQuery(None, Box::new(points.into()));
    let points = Func::coalesce([points, Expr::value(0_i64)]);
    let ahead = Entity::find()
        .select_only()
        .column(Column::ReceiverId)
        .filter(Column::GuildId.eq(data_id))
        .group_by(Column::ReceiverId)
        .having(Column::Value.sum().gt(points))
        .count(db)
        .await?;
    Ok(ahead + 1)
}

/// A vote the member received.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Received {
    id: String,
    kind: ReputationVoteKind,
    value: i32,
    giver_id: String,
    reason: Option<String>,
    created_at: NaiveDateTime,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryAnswer<'a> {
    pub total_rep: i64,
    pub rank: u64,
    pub received_votes: i64,
    pub given_votes: u64,
    pub received_last7_days: i64,
    pub recent: Vec<RecentVote<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentVote<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub value: i32,
    pub giver_id: &'a str,
    pub giver_name: Option<&'a str>,
    pub reason: Option<&'a str>,
    pub created_at: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, REPUTATION).await?;
    if !is_discord_id(&user_id) {
        let why = t("api.member_identifier_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let given = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::GiverId.eq(user_id.as_str()))
        .filter(Column::Kind.eq(ReputationVoteKind::Vote))
        .count(db);
    let latest = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::ReceiverId.eq(user_id.as_str()))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(LATEST)
        .into_partial_model::<Received>()
        .all(db);
    let (received, given, latest, rank) = tokio::try_join!(
        received(db, &data_id, &user_id),
        given,
        latest,
        rank_of(db, &data_id, &user_id),
    )?;
    let (points, thanks, this_week) = received;

    let givers = identities::once_each(latest.iter().map(|vote| vote.giver_id.as_str()));
    let known = identities::of_members(db, guild_id, &givers, PICTURE).await?;
    let recent = latest
        .iter()
        .map(|vote| RecentVote {
            id: &vote.id,
            kind: vote.kind.db_value(),
            value: vote.value,
            giver_id: &vote.giver_id,
            giver_name: identities::name_and_picture(&known, &vote.giver_id).0,
            reason: vote.reason.as_deref(),
            created_at: iso_date(&vote.created_at),
        })
        .collect();
    Ok(Json(SummaryAnswer {
        total_rep: points,
        rank,
        received_votes: thanks,
        given_votes: given,
        received_last7_days: this_week,
        recent,
    })
    .into_response())
}
