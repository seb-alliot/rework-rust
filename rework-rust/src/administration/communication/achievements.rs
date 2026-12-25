//! `/api/admin/achievements`: the achievements of the rank card given by
//! hand. Listing and giving them shows Discord's profiles: the bot's.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use base_web::response::Failure;
use base_writing::format::is_discord_id;
use bot_administrators::{Admin, Decision};
use entities_progression::user_achievement::{Column, Entity};
use guild_core::user::rank_card::{
    self,
    catalogue::{ACHIEVEMENTS, MANUAL},
};

#[derive(Deserialize)]
pub struct GrantInPath {
    achievement_id: String,
    user_id: String,
}

/// `DELETE /api/admin/achievements/grants/{achievement_id}/{user_id}`.
pub async fn take_back(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(grant): Path<GrantInPath>,
) -> Result<Response, Failure> {
    let refused = |status, why: &str| Failure::refused(status, &t(why));
    let db = &engine.db;
    let user_id = grant.user_id.as_str();
    if !is_discord_id(user_id) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.discord_id_invalid"));
    }
    let achievement = ACHIEVEMENTS
        .iter()
        .find(|one| one.id == grant.achievement_id && one.metric == MANUAL)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.achievement_not_manual"))?;

    let removed = Entity::delete_many()
        .filter(Column::UserId.eq(user_id))
        .filter(Column::AchievementId.eq(achievement.id))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.achievement_not_held"));
    }
    rank_card::forget(&engine, user_id).await;

    let decision = Decision {
        action: "achievement.revoke",
        target_type: Some("user"),
        target_id: Some(user_id),
        summary: format!("Succès « {} » retiré à {user_id}", achievement.label.fr),
        metadata: Some(json!({ "achievementId": achievement.id })),
    };
    admin.log_named(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
