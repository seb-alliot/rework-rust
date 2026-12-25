//! Taking a server out of its setup, and opening again the template that
//! creates its channels.
use runique::prelude::serde_json::json;
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{log, name_of};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::GuildInPath, response::Failure};
use bot_administrators::Admin;
use entities_servers::guild;
use guild_core::save;
use guild_onboarding::{self as onboarding, Skipped};

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.server_not_found"))
}

/// `POST /api/admin/guilds/{guild_id}/skip-onboarding`: the server keeps the
/// plan it has.
pub async fn skip(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = path.guild_id.ok_or_else(not_found)?;
    match onboarding::skip(&engine, &guild_id).await? {
        Skipped::UnknownServer => return Err(not_found()),
        Skipped::AlreadyDone => {
            let why = t("api.onboarding_already_done");
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        }
        Skipped::Done => {}
    }

    let name = name_of(db, &guild_id).await;
    let summary = format!("Parcours de configuration passé pour {name}");
    log(
        db,
        &admin,
        "guild.onboarding.skip",
        &guild_id,
        summary,
        None,
    )
    .await;
    let message = t("api.onboarding_skipped");
    Ok(Json(json!({ "ok": true, "message": message })).into_response())
}

/// `POST /api/admin/guilds/{guild_id}/reset-server-template`. What the
/// template created is remembered: a second run must not double it.
pub async fn reopen_template(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(path): Path<GuildInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = path.guild_id.ok_or_else(not_found)?;
    let applied: Option<(Option<NaiveDateTime>, Option<String>)> =
        guild::Entity::find_by_id(guild_id.as_str())
            .select_only()
            .columns([
                guild::Column::ServerTemplateAppliedAt,
                guild::Column::ServerTemplateAppliedBy,
            ])
            .into_tuple()
            .one(db)
            .await?;
    let (applied_at, applied_by) = applied.ok_or_else(not_found)?;
    if applied_at.is_none() {
        let why = t("api.template_never_applied");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let changes = guild::ActiveModel {
        server_template_applied_at: Set(None),
        server_template_applied_by: Set(None),
        server_template_sections: Set(Some(Vec::new())),
        ..Default::default()
    };
    save(db, &guild_id, changes).await?;
    forget_server_at_once(&engine, &guild_id).await;

    let summary = "Mise en place du serveur rouverte".to_string();
    let metadata = json!({ "previouslyAppliedBy": applied_by });
    let action = "guild.reset_template";
    log(db, &admin, action, &guild_id, summary, Some(metadata)).await;
    let by = applied_by.unwrap_or_else(|| t("api.an_administrator").into_owned());
    let message = tf("api.template_reopened", &[&by]);
    Ok(Json(json!({ "ok": true, "message": message })).into_response())
}
