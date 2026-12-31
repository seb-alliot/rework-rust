//! The seats, the name and the status of the channel, once their form is sent.
use runique::prelude::{ADb, tracing};

use base_discord::{
    DiscordError,
    server_content::{
        channel_changes::{ChannelSettings, edit, set_voice_status},
        channels,
    },
};
use base_writing::sent_values::{cut_text, leading_number};
use discord_shared::sending::brief_wait::{Waited, briefly};
use guild_temp_voice::{acting::Action, generators::MOST_SEATS, open};

use super::{Stop, allowed, banned_words, enter};
use crate::{
    around::now_in_ms,
    clicks::click::Click,
    panel::icons::{PROFILE, WARNING},
    texts::{panel, panel_with},
};

pub const LONGEST_STATUS: u16 = 500;
const LONGEST_NAME: usize = 100;
const NO_REASON: &str = "";

pub async fn limit(click: &mut Click<'_>, written: &str) -> Result<(), Stop> {
    let lang = click.around.lang;
    let seats = leading_number(written).and_then(|seats| u32::try_from(seats).ok());
    let Some(seats) = seats.filter(|seats| *seats <= MOST_SEATS) else {
        let most = MOST_SEATS.to_string();
        let why = panel_with(lang, "err_invalid_number", &[("max", &most)]);
        return Err(Stop::Told(why));
    };
    let changed = set_seats(click, seats).await;
    click.refresh_after(&changed);
    changed?;
    let text = if seats == 0 {
        panel(lang, "limit_removed")
    } else {
        panel_with(lang, "limit_set", &[("limit", &seats.to_string())])
    };
    click.answers.tell(click.icons.before(PROFILE, &text)).await;
    Ok(())
}

async fn set_seats(click: &mut Click<'_>, seats: u32) -> Result<(), Stop> {
    let _turn = enter(click).await?;
    allowed(click, Action::Limit)?;
    let settings = ChannelSettings {
        user_limit: Some(seats),
        ..ChannelSettings::default()
    };
    Ok(edit(&click.channel_id, &settings, NO_REASON).await?)
}

/// A name and a status are free texts everyone sees: the words the server bans apply.
async fn stop_banned_words(click: &Click<'_>, written: &str) -> Result<(), Stop> {
    let around = &click.around;
    if banned_words::are_in(around.db(), &around.guild_id, written).await {
        return Err(Stop::Told(panel(around.lang, "err_banned_word")));
    }
    Ok(())
}

/// Within the turn, when a name is about to be sent: Discord counts what it holds back
/// too, and that is what the button must say.
pub async fn count_new_name(db: &ADb, channel_id: &str) {
    open::change(channel_id, |open| open.renames.note(now_in_ms()));
    if let Err(error) = open::save_panel_state(db, channel_id).await {
        tracing::warn!(%error, channel_id, "renommage du salon vocal non compté en base");
    }
}

/// Never within the turn: Discord may hold the name back for minutes.
pub async fn send_new_name(channel_id: &str, name: &str, reason: &str) -> Waited<DiscordError> {
    let (channel_id, name) = (channel_id.to_string(), name.to_string());
    let reason = reason.to_string();
    briefly(async move {
        let renamed = channels::rename(&channel_id, &name, &reason).await;
        renamed.inspect_err(|error| {
            tracing::warn!(%error, channel_id, "salon vocal non renommé");
        })
    })
    .await
}

pub async fn rename(click: &mut Click<'_>, written: &str) -> Result<(), Stop> {
    let lang = click.around.lang;
    stop_banned_words(click, written).await?;
    if written.is_empty() {
        return Err(Stop::Told(panel(lang, "err_name_empty")));
    }
    let name = cut_text(written, LONGEST_NAME).to_string();
    {
        let _turn = enter(click).await?;
        allowed(click, Action::Rename)?;
        count_new_name(click.around.db(), &click.channel_id).await;
    }
    let text = match send_new_name(&click.channel_id, &name, NO_REASON).await {
        Waited::Done => {
            let text = panel_with(lang, "renamed", &[("name", &name)]);
            format!("✏️ {text}")
        }
        Waited::Pending => panel(lang, "rename_unconfirmed"),
        // Gone while they were writing: the name has nothing to do with it.
        Waited::Refused(DiscordError::Refused(404)) => panel(lang, "err_channel_gone"),
        Waited::Refused(_) => panel(lang, "err_name_rejected"),
    };
    // Even refused, one name less is left.
    click.refresh_after::<()>(&Ok(()));
    click.answers.tell(text).await;
    Ok(())
}

pub async fn set_status(click: &mut Click<'_>, written: &str) -> Result<(), Stop> {
    const UNKNOWN_CHANNEL: u32 = 10003;
    const MISSING_PERMISSIONS: u32 = 50013;

    let lang = click.around.lang;
    stop_banned_words(click, written).await?;
    {
        let _turn = enter(click).await?;
        allowed(click, Action::ChangeStatus)?;
    }
    let status = cut_text(written, usize::from(LONGEST_STATUS)).to_string();
    let channel_id = click.channel_id.clone();
    let changed = briefly(async move {
        let changed = set_voice_status(&channel_id, &status).await;
        changed.inspect_err(|refusal| {
            let why = refusal.in_full();
            tracing::warn!(why, channel_id, "statut du salon vocal non changé");
        })
    });
    let text = match changed.await {
        Waited::Done if written.is_empty() => panel(lang, "status_cleared"),
        Waited::Done => panel(lang, "status_set"),
        Waited::Pending => panel(lang, "status_unconfirmed"),
        Waited::Refused(refusal) => match refusal.code {
            Some(UNKNOWN_CHANNEL) => panel(lang, "err_channel_gone"),
            Some(MISSING_PERMISSIONS) => click.text(WARNING, "err_status_permission"),
            _ => panel(lang, "err_status_rejected"),
        },
    };
    click.answers.tell(text).await;
    Ok(())
}
