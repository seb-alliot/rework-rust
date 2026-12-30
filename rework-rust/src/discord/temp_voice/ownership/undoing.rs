//! The staff undoes the claim of a member: the channel is that of the owner who left again,
//! and there to be claimed as long as they don't come back.
use base_discord::server_content::server::{self, Member};
use guild_temp_voice::open;

use super::{
    change::{Changed, change_owner},
    claim_message::ClaimMessage,
    claim_offer,
    notes::own_with,
    stages::{self, Stage},
};
use crate::{
    actions::{Stop, enter},
    channel::OnDiscord,
    clicks::click::Click,
    panel::icons::{CROSS, LOCK, WARNING},
    texts::panel_with,
};

/// `claimant_id` is who the button was made for.
pub async fn undo(click: &mut Click<'_>, claimant_id: &str) -> Result<(), Stop> {
    if !click.is_staff {
        return Err(click.refuse(click.text(LOCK, "claim_staff_only")));
    }
    // The button may be older than the setting.
    if !click.settings.ownership.staff_may_undo {
        return Err(click.refuse(click.text(WARNING, "claim_stale")));
    }
    let message = claim_of(click, claimant_id)?;
    let former_id = message.offer.former_id;
    let former = server::ask_member(&click.around.guild_id, &former_id).await?;
    let Some(former) = former else {
        return Err(click.refuse(click.text(WARNING, "claim_previous_owner_gone")));
    };
    let done = give_back(click, claimant_id, &former).await;
    click.refresh_after(&done);
    let (changed, message) = done?;

    let (around, moderator_id) = (&click.around, click.call.user_id.as_str());
    let who = [("user", claimant_id), ("mod", moderator_id)];
    let text = panel_with(around.lang, "claim_cancelled_by", &who);
    let text = click.icons.before(CROSS, &text);
    message.sent.close(text.clone()).await;
    click.answers.tell(text).await;
    changed.note(click, &former).await;
    let who = [("claimant", claimant_id), ("moderator", moderator_id)];
    let why = own_with(around.lang, "motif_claim_cancelled", &who);
    claim_offer::post(around, &click.channel_id, former.id(), why).await;
    Ok(())
}

/// The message of the claim, as long as it may be undone and the channel is still theirs.
fn claim_of(click: &Click<'_>, claimant_id: &str) -> Result<ClaimMessage, Stop> {
    let is_theirs = |open: open::TempChannel| open.owner_id == claimant_id;
    match stages::read(&click.channel_id) {
        Some(Stage::Claimed {
            claimant_id: claimant,
            message,
        }) if claimant == claimant_id && open::read(&click.channel_id).is_some_and(is_theirs) => {
            Ok(message)
        }
        _ => Err(Stop::Told(click.text(WARNING, "claim_stale"))),
    }
}

async fn give_back(
    click: &mut Click<'_>,
    claimant_id: &str,
    former: &Member,
) -> Result<(Changed, ClaimMessage), Stop> {
    let _turn = enter(click).await?;
    let message = claim_of(click, claimant_id)?;
    // The same member may have claimed it again since, from someone else.
    if message.offer.former_id != former.id() {
        return Err(Stop::Told(click.text(WARNING, "claim_stale")));
    }
    let mut channel = OnDiscord::read(&click.around.guild_id, &click.channel_id).await?;
    let changed = change_owner(click, &mut channel, former).await?;
    stages::end(&click.channel_id);
    Ok((changed, message))
}
