//! The link a server gives first.
use runique::{prelude::*, utils::aliases::ADb};

use crate::invites::invitation_links::is_code;
use base_discord::server_content::{previews, server::Server};
use entities_measures::guild_invite::{Column, Entity};

/// The link the server gives first, and where it comes from: its own address, its widget,
/// else its most used lasting link.
pub(super) async fn of(
    db: &ADb,
    guild_id: &str,
    known: Option<&Server>,
) -> Result<Option<(String, &'static str)>, DbErr> {
    if let Some(own) = known.and_then(|server| server.vanity_url_code.clone()) {
        return Ok(Some((own, "vanity")));
    }
    let widget = previews::recent_widget(guild_id).await.ok();
    let of_widget = widget
        .as_deref()
        .and_then(Option::as_ref)
        .and_then(|widget| widget.instant_invite.as_deref())
        .and_then(|address| address.trim_end_matches('/').rsplit('/').next())
        .filter(|code| is_code(code));
    if let Some(code) = of_widget {
        return Ok(Some((code.to_string(), "widget")));
    }
    let most_used = search!(Entity =>
        GuildId eq guild_id, ExpiresAt isnull, IsTemporary eq false, IsDeleted eq false,
        IsSuspended eq false, desc Uses)
    .into_select()
    .select_only()
    .column(Column::Code)
    .into_tuple::<String>()
    .one(db)
    .await?;
    Ok(most_used.map(|code| (code, "tracked")))
}
