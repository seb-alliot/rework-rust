//! `POST /custom-bot/branding`: whether the messages the bot sends on a server still say
//! "Kotbo". The bot takes the name out as it sends them.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base_cache::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;
use guild_core::{access::InGuild, free_plan, journal, not_found, save};

const MODULE: &str = "Custom Bot";
const ACTION: &str = "Nom Kotbo";

/// `{ hideBranding }`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let Some(is_hidden) = body["hideBranding"].as_bool() else {
        let why = t("api.value_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    if !hide(&engine, &member, is_hidden).await? {
        return Ok(not_found());
    }
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Kept from a server on the free plan; `false` for a server the database doesn't know.
pub async fn hide(engine: &AEngine, member: &InGuild, is_hidden: bool) -> Result<bool, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    if free_plan::is_on(db, guild_id).await? {
        let why = t("dashboard.cbx_plan_locked");
        let code = Some("plan_required");
        return Err(Failure::refused_with(StatusCode::FORBIDDEN, &why, code));
    }
    let changes = guild::ActiveModel {
        hide_branding: Set(is_hidden),
        ..Default::default()
    };
    if !save(db, guild_id, changes).await? {
        return Ok(false);
    }
    forget_server_at_once(engine, guild_id).await;
    let entry = journal::Entry {
        module: MODULE,
        action: ACTION,
        details: if is_hidden {
            "Nom Kotbo retiré des messages Discord."
        } else {
            "Nom Kotbo réaffiché."
        },
        kind: "Configuration",
        channel_id: None,
    };
    journal::note_about(db, member, entry, MODULE.to_string()).await;
    Ok(true)
}
