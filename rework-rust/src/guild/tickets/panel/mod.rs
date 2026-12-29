//! The panel members open a ticket from, and the channels the module needs.
mod provisioning;
mod published;
mod setting_up;

use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::cycle::NotDone;
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::{InGuild, Own};
pub use provisioning::{Item, Provisioned, provision};
pub use published::send as send_panel;
pub use setting_up::set_up;

/// Refuses who isn't an administrator, with the text under `key`.
pub(crate) fn admins_only(member: &InGuild, key: &str) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        Err(Failure::refused(StatusCode::FORBIDDEN, &t(key)))
    }
}

/// `POST /tickets/config/send-embed`: sends the panel, or the one of the kind `typeId`.
// Bot: modules/tickets.ts.
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    crate::enter(&engine.db, &member).await?;
    admins_only(&member, "api.ticket_panel_admins_only")?;
    let type_id = sent["typeId"].as_str().filter(|id| !id.is_empty());
    let sent = send_panel(&engine, &member.guild_id, type_id).await;
    sent.map_err(|why| {
        let why = match why {
            NotDone::Refused(why) => why,
            NotDone::Failed(why) => {
                tracing::error!(%why, "panneau des tickets non envoyé");
                t("api.ticket_panel_failed").into_owned()
            }
        };
        Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why)
    })?;
    Ok(Json(json!({ "success": true })).into_response())
}
