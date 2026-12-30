//! The owner who left chose the next one, from their private message.
use runique::prelude::tracing;

use base_discord::{
    requests::messages::{Message, post},
    server_content::server::{self, Member},
};

use super::{
    change::{Changed, change_owner},
    is_there,
    stages::{self, Stage},
};
use crate::{
    actions::Stop,
    channel::OnDiscord,
    clicks::{asked::Asked, click::Click},
    panel::icons::WARNING,
    sent_message::SentMessage,
    texts::panel_with,
    turns,
};

/// Someone chosen who left the voice channel is refused, and the message stays good until
/// its end. Anything else that happened since closes it.
pub async fn chosen(click: &mut Click<'_>, asked: &Asked<'_>) -> Result<(), Stop> {
    let next_id = asked.chosen();
    let next = server::ask_member(&click.around.guild_id, next_id).await?;
    let is_named = asked.member_id == Some(click.call.user_id.as_str());
    let card = SentMessage::clicked(asked);
    let done = give(click, is_named, next.as_ref()).await;
    if !matches!(done, Ok(Given::TooLate | Given::NextIsGone)) {
        click.refresh_after(&done);
    }
    let lang = click.around.lang;
    let changed = match done? {
        Given::Changed(changed) => changed,
        Given::TooLate => {
            let text = click.text(WARNING, "handover_stale");
            // The message is that of the owner alone: another click doesn't close it.
            if let Some(card) = card.filter(|_| is_named) {
                card.close(text.clone()).await;
            }
            return Err(Stop::Told(text));
        }
        Given::NextIsGone => {
            let name = next.as_ref().map_or(next_id, Member::shown_name);
            let why = panel_with(lang, "handover_gone", &[("name", name)]);
            return Err(click.refuse(click.icons.before(WARNING, &why)));
        }
    };

    let Some(next) = next else {
        return Ok(());
    };
    let who = [
        ("name", next.shown_name()),
        ("owner", click.call.user_id.as_str()),
    ];
    let text = panel_with(lang, "handover_named", &who);
    if let Some(card) = card {
        card.close(text.clone()).await;
    }
    click.answers.tell(text.as_str()).await;
    let channel_id = &click.channel_id;
    if let Err(error) = post(channel_id, &Message::text(text)).await {
        tracing::warn!(%error, channel_id, "nouveau propriétaire du salon vocal non annoncé");
    }
    changed.note(click, &next).await;
    Ok(())
}

enum Given {
    Changed(Changed),
    /// They came back, their time is up, or the channel went to someone.
    TooLate,
    NextIsGone,
}

/// `is_named` tells whether who clicks is the owner the message was sent to.
async fn give(click: &mut Click<'_>, is_named: bool, next: Option<&Member>) -> Result<Given, Stop> {
    let _turn = turns::wait_for_channel(&click.channel_id).await;
    click.look_again()?;
    let is_choosing = matches!(
        stages::read(&click.channel_id),
        Some(Stage::Handover { owner_id, .. }) if owner_id == click.call.user_id
    );
    if !is_named || !is_choosing || !click.is_owner() {
        return Ok(Given::TooLate);
    }
    let guild_id = click.around.guild_id.clone();
    let is_next =
        |member: &&Member| !member.user.bot && is_there(&guild_id, &click.channel_id, member.id());
    let Some(next) = next.filter(is_next) else {
        return Ok(Given::NextIsGone);
    };
    let mut channel = OnDiscord::read(&guild_id, &click.channel_id).await?;
    let changed = change_owner(click, &mut channel, next).await?;
    stages::end(&click.channel_id);
    Ok(Given::Changed(changed))
}
