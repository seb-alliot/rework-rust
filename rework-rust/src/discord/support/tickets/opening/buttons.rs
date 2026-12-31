//! The panel: its button, or its menu of types. The rules are looked at before the form is
//! shown, so that nobody writes for nothing.
use super::{form, quota_reached};
use crate::{
    answers::{kept_out, tell, tell_text},
    ticket_here::is_admin,
};
use base_database::{data_server::data_server_of, server_part::ServerPart};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use entities_support::ticket;
use guild_tickets::{
    cycle::{
        limits::{panel_types::PanelType, quotas, support_hours},
        opening,
        staff_work::roles::TicketRoles,
    },
    setup::settings::TicketSettings,
};

/// `ticket:open_modal`, for the first type, or `ticket:open_modal:{type}`.
pub async fn pressed(call: &ComponentCall) -> Result<(), Failed> {
    let type_id = call.custom_id.strip_prefix("ticket:open_modal:");
    begin(call, type_id).await
}

/// `ticket:select_type`.
pub async fn type_chosen(call: &ComponentCall) -> Result<(), Failed> {
    begin(call, call.values.first().map(String::as_str)).await
}

async fn begin(call: &ComponentCall, type_id: Option<&str>) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let settings = TicketSettings::of_server(db, guild_id).await?;
    let chosen = settings
        .as_ref()
        .and_then(|settings| Some((settings, PanelType::chosen(settings, type_id, &lang)?)));
    let Some((settings, kind)) = chosen else {
        return tell_text(call, "y3_ticket_no_config").await;
    };

    let data_id = data_server_of(db, guild_id, ticket::Entity).await;
    if let Some(entry) = opening::kept_out(db, &data_id, &call.user_id).await? {
        return tell(call, kept_out(&entry, lang)).await;
    }
    let administers = is_admin(call);
    let refusal = support_hours::refusal(settings, &lang);
    if let Some(refusal) = refusal.filter(|_| !administers) {
        return tell(call, refusal).await;
    }
    let over = quotas::keeps_out(db, &data_id, &call.user_id, settings, &kind).await?;
    if let Some(over) = over {
        return tell(call, quota_reached(&over, lang)).await;
    }
    let roles = TicketRoles::of(settings, Some(&kind.id), None);
    if !administers && !roles.may_open(call.role_ids.iter().map(String::as_str)) {
        return tell_text(call, "y3_ticket_opener_refusal").await;
    }
    form::show(call, guild_id, settings, &kind).await
}
