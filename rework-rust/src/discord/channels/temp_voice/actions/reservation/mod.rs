//! Reserving the channel: for a role, or for members by name.
pub mod for_members;
pub mod for_role;
pub mod offer;
pub mod overflow;
pub mod role_change;

use runique::prelude::tracing;

use base_discord::{
    DiscordError,
    requests::changes::Target,
    server_content::{channel_rules::RuleChange, server},
};
use discord_shared::voices::voice;
use guild_temp_voice::{
    open::{self, TempChannel},
    reservation::Offer,
    rights::LOCKED,
    writing::owner_kept_in,
};

use super::Stop;
use crate::{
    around::Around,
    channel::{
        OnDiscord, bot::let_bot_write, staff::keep_staff_in, trusting::offered_to_member,
        visibility::follow_access,
    },
    clicks::click::Click,
    panel::icons::LOCK,
};

/// The server keeps it for some roles, and they have none.
fn stop_without_role(click: &Click<'_>) -> Result<(), Stop> {
    if click.offer != Offer::Nothing {
        return Ok(());
    }
    Err(Stop::Told(click.text(LOCK, "err_reserve_no_role")))
}

/// What the owner keeps in their own channel once it closes; `None` for who left the
/// server, or when the category gives them nothing.
async fn kept_by_owner(
    around: &Around,
    open: &TempChannel,
    channel: &OnDiscord,
) -> Option<RuleChange> {
    let (guild_id, owner_id) = (around.guild_id.as_str(), open.owner_id.as_str());
    let owner = server::member(guild_id, owner_id).await;
    let owner = owner.inspect_err(|error| {
        tracing::warn!(%error, guild_id, owner_id, "propriétaire du salon vocal illisible");
    });
    let owner = owner.ok()?;
    let offered = offered_to_member(around, channel, (*owner).as_ref()?)?;
    let place = voice::place_of(guild_id, owner_id);
    let is_present = place.as_deref() == Some(channel.id.as_str());
    Some(owner_kept_in(offered, open.write_mode, is_present))
}

/// Closes the channel to `@everyone`, those it is reserved for already let in: the other
/// way round, a refusal in between would leave it closed to all. `acting_id` is who asked
/// for it from Discord, if anyone.
async fn close_to_others(
    around: &Around,
    open: &TempChannel,
    channel: &mut OnDiscord,
    is_for_members: bool,
    acting_id: Option<&str>,
) -> Result<(), DiscordError> {
    if let Some(kept) = kept_by_owner(around, open, channel).await {
        let owner = Target::Member(&open.owner_id);
        channel.write(owner, kept).await?;
    }
    keep_staff_in(around, channel, &open.owner_id, acting_id).await;
    let everyone = Target::Role(&around.guild_id);
    channel.write(everyone, LOCKED).await?;
    open::change(&channel.id, |open| {
        open.is_reserved_for_members = is_for_members;
    });
    let_bot_write(around, channel).await;
    follow_access(around, channel, open).await
}
