//! `DELETE /api/admin/gdpr/{user_id}/wrapped`: everything that ties a member
//! to the Wrapped, erased when they ask for it. The counts of a whole server
//! or channel name nobody: they stay.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::{Condition, DatabaseTransaction, TransactionTrait};
use sea_query::IntoCondition;

use crate::{
    administration::{Admin, Decision},
    common::response::Failure,
    entities::{
        member_gain_daily_stat as gain, member_hourly_stat as hour, member_role_gain as role,
        staff_grade_change as grade, voice_co_presence_daily_stat as voice,
        wrapped_baseline as baseline, wrapped_slide_reaction as reaction,
        wrapped_snapshot as snapshot,
    },
};

#[derive(Deserialize)]
pub struct UserInPath {
    user_id: String,
}

async fn erase<E: EntityTrait>(
    transaction: &DatabaseTransaction,
    whose: impl IntoCondition,
) -> Result<u64, DbErr> {
    let erased = E::delete_many().filter(whose).exec(transaction).await?;
    Ok(erased.rows_affected)
}

pub async fn erase_member(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(UserInPath { user_id }): Path<UserInPath>,
) -> Result<Response, Failure> {
    let is_id =
        (5..=25).contains(&user_id.len()) && user_id.bytes().all(|byte| byte.is_ascii_digit());
    if !is_id {
        let why = t("api.discord_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let db = &engine.db;
    let id = user_id.as_str();
    let one_of_two = Condition::any()
        .add(voice::Column::UserIdA.eq(id))
        .add(voice::Column::UserIdB.eq(id));

    let all = db.begin().await?;
    let erased = [
        (
            "wrappedSnapshot",
            erase::<snapshot::Entity>(&all, snapshot::Column::UserId.eq(id)).await?,
        ),
        (
            "wrappedSlideReaction",
            erase::<reaction::Entity>(&all, reaction::Column::UserId.eq(id)).await?,
        ),
        (
            "memberHourlyStat",
            erase::<hour::Entity>(&all, hour::Column::UserId.eq(id)).await?,
        ),
        (
            "memberGainDailyStat",
            erase::<gain::Entity>(&all, gain::Column::UserId.eq(id)).await?,
        ),
        (
            "wrappedBaseline",
            erase::<baseline::Entity>(&all, baseline::Column::UserId.eq(id)).await?,
        ),
        (
            "memberRoleGain",
            erase::<role::Entity>(&all, role::Column::UserId.eq(id)).await?,
        ),
        (
            "voiceCoPresenceDailyStat",
            erase::<voice::Entity>(&all, one_of_two).await?,
        ),
        (
            "staffGradeChange",
            erase::<grade::Entity>(&all, grade::Column::UserId.eq(id)).await?,
        ),
    ];
    all.commit().await?;

    let total: u64 = erased.iter().map(|(_, rows)| rows).sum();
    let report: Map<String, Value> = erased
        .into_iter()
        .map(|(what, rows)| (what.to_string(), json!(rows)))
        .collect();
    let report = Value::Object(report);
    let decision = Decision {
        action: "gdpr.delete_wrapped",
        target_type: Some("user"),
        target_id: Some(id),
        summary: format!("Données Wrapped effacées ({total} lignes)"),
        metadata: Some(report.clone()),
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "deleted": report, "total": total })).into_response())
}
