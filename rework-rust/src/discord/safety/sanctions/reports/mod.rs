//! What the members report to the staff of their server. What the staff makes of it is in
//! `guild_raid_protection::incidents`, for the dashboard and the buttons alike.
// Bot: reportService.ts, reportInteractions.ts.
mod context;
pub mod form;
mod incident;
mod new_report;
mod published;
pub mod sent;

use runique::prelude::*;

use discord_shared::sending::calls::Call;
use entities_protection::raid_protection_config::{Entity, Model as Settings};

/// The form: the member, then the channel and the message, `0` without any.
pub const SENT: &str = "report_form:";
/// The one of the forms opened before.
pub const FORMER: &str = "report_modal:";

/// The names of its fields.
const CATEGORY: &str = "category";
const REASON: &str = "reason";
const ACTION: &str = "action";
/// What the trusted members may ask besides.
const URGENT: &str = "URGENT";
const PREVENTIVE: &str = "PREVENTIVE";

const LONGEST_REASON: u16 = 1000;

/// The server's own, even inside a network. `None` when it never set anything.
async fn settings(db: &ADb, guild_id: &str) -> Result<Option<Settings>, DbErr> {
    search!(Entity => GuildId eq guild_id).first(db).await
}

/// Whether who reports has the role the server trusts.
fn is_trusted(call: &Call, settings: &Settings) -> bool {
    let role = settings.reports_trusted_role_id.as_ref();
    role.is_some_and(|role| call.role_ids.contains(role))
}
