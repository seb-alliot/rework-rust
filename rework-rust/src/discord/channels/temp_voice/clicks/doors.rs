//! What only opens or draws again one of the private messages.
use runique::prelude::tracing;

use base_discord::server_content::server::{self, Member};
use discord_shared::{checks::failures::Failed, voices::voice};
use guild_temp_voice::{acting::Role, presentation::PanelMode};

use super::click::Click;
use crate::{
    life::of_discord,
    panel::icons::LOCK,
    sub_panels::{Tab, channel, member_card, members, ownership},
    texts::panel,
};

pub async fn open(click: &Click<'_>, tab: Tab) -> Result<(), Failed> {
    let screen = match tab {
        Tab::Channel => channel::screen(click).await.map_err(of_discord)?,
        Tab::Members => members::screen(click).await,
        Tab::Ownership => ownership::screen(click),
    };
    click.answers.show(screen).await
}

/// Draws the door again once an action changed what it shows. Lost, it doesn't make what was
/// done a failure.
pub async fn redraw(click: &Click<'_>, tab: Tab) {
    log_if_lost(open(click, tab).await, click);
}

/// The same for the card of a member.
pub async fn redraw_card(click: &Click<'_>, member: &Member) {
    log_if_lost(show_card(click, member).await, click);
}

fn log_if_lost(shown: Result<(), Failed>, click: &Click<'_>) {
    if let Err(failure) = shown {
        let channel_id = &click.channel_id;
        tracing::warn!(%failure, channel_id, "sous-panneau vocal non redessiné");
    }
}

pub async fn open_settings(click: &Click<'_>) -> Result<(), Failed> {
    if click.role != Role::Admin {
        let why = click.text(LOCK, "admins_only_settings");
        click.answers.tell(why).await;
        return Ok(());
    }
    open(click, Tab::Channel).await
}

pub async fn show_present_member(click: &Click<'_>, member_id: &str) -> Result<(), Failed> {
    show_member(click, member_id, "err_member_left").await
}

/// Found by searching the whole server, which a flat panel doesn't let: the menu may come
/// from before the panel was one.
pub async fn show_any_member(click: &Click<'_>, member_id: &str) -> Result<(), Failed> {
    let place = voice::place_of(&click.around.guild_id, member_id);
    let is_present = place.as_deref() == Some(click.channel_id.as_str());
    if click.presentation.mode == PanelMode::Flat && !is_present {
        return open(click, Tab::Members).await;
    }
    show_member(click, member_id, "err_member_not_found").await
}

async fn show_member(click: &Click<'_>, member_id: &str, or_say: &str) -> Result<(), Failed> {
    let member = server::member(&click.around.guild_id, member_id).await;
    let member = member.map_err(of_discord)?;
    let Some(member) = &*member else {
        click.answers.tell(panel(click.around.lang, or_say)).await;
        return Ok(());
    };
    show_card(click, member).await
}

async fn show_card(click: &Click<'_>, member: &Member) -> Result<(), Failed> {
    let card = member_card::screen(click, member).await;
    click.answers.show(card.map_err(of_discord)?).await
}
