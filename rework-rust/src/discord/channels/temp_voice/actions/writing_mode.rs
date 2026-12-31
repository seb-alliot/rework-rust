//! Choosing who writes in the chat of the channel.
use discord_shared::voices::voice;
use guild_temp_voice::{
    acting::Action,
    writing::{EVERYONE_EMOJI, WriteMode, writes},
};

use super::{Begun, Stop, begin, write_questions};
use crate::{
    channel::OnDiscord,
    clicks::{click::Click, doors},
    panel::icons::{MESSAGE, SETTINGS, of_mode},
    sub_panels::Tab,
    texts::{panel, panel_with},
    writing::change_mode,
};

/// What a change of mode went from and to, `None` for what the category says.
struct Changed {
    former: Option<WriteMode>,
    next: Option<WriteMode>,
    channel: OnDiscord,
}

pub async fn choose(click: &mut Click<'_>, chosen: &str) -> Result<(), Stop> {
    let next = WriteMode::chosen(chosen);
    let changed = write(click, |_| next).await;
    click.refresh_after(&changed);
    let changed = changed?;

    let lang = click.around.lang;
    let label = next.map_or_else(
        || panel(lang, "mode_inherit_label"),
        |mode| mode.label(lang),
    );
    let text = panel_with(lang, "mode_applied", &[("mode", &label)]);
    let text = match next {
        Some(WriteMode::Everyone) => format!("{EVERYONE_EMOJI} {text}"),
        Some(mode) => click.icons.before(of_mode(mode), &text),
        None => click.icons.before(SETTINGS, &text),
    };
    doors::redraw(click, Tab::Channel).await;
    click.answers.tell(text).await;
    write_questions::ask(click, &changed.channel, changed.former, changed.next).await;
    Ok(())
}

/// The button of the former panels: open to all, or to the owner alone.
pub async fn toggle_chat(click: &mut Click<'_>) -> Result<(), Stop> {
    let changed = write(click, |channel| {
        let is_open = writes(channel.rules.of_everyone()) != Some(false);
        Some(if is_open {
            WriteMode::OwnerOnly
        } else {
            WriteMode::Everyone
        })
    });
    let changed = changed.await;
    click.refresh_after(&changed);
    let changed = changed?;
    let text = if changed.next == Some(WriteMode::OwnerOnly) {
        format!("💬 {}", panel(click.around.lang, "chat_closed"))
    } else {
        click.text(MESSAGE, "chat_open")
    };
    click.answers.tell(text).await;
    write_questions::ask(click, &changed.channel, changed.former, changed.next).await;
    Ok(())
}

async fn write(
    click: &mut Click<'_>,
    next: impl FnOnce(&OnDiscord) -> Option<WriteMode>,
) -> Result<Changed, Stop> {
    let Begun {
        mut channel,
        turn: _turn,
    } = begin(click, Action::ChangeWriteMode).await?;
    let next = next(&channel);
    let around = &click.around;
    let present = voice::present_in(&around.guild_id, &channel.id);
    change_mode(around, &mut channel, next, &present).await?;
    Ok(Changed {
        former: click.open.write_mode,
        next,
        channel,
    })
}
