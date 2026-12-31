//! Whether a member writes, whatever the mode of the channel says.
use runique::prelude::tracing;

use base_discord::{DiscordError, requests::changes::Target, rights::permissions::SEND_MESSAGES};
use discord_shared::voices::voice;
use guild_temp_voice::{
    acting::{MemberAction, may_act_on},
    open,
    rights::change_to,
    writing::{Origin, WriteMode},
};

use super::{Stop, enter, members};
use crate::{
    around::Around,
    channel::{OnDiscord, held::may_everyone_write},
    clicks::{click::Click, doors},
    panel::icons::{MESSAGE, WARNING},
    sub_panels::member_card,
    texts::{panel, panel_with},
};

pub async fn choose(click: &mut Click<'_>, member_id: &str, chosen: &str) -> Result<(), Stop> {
    let lang = click.around.lang;
    let (choice, writes) = match chosen {
        "allow" => ("allow", Some(true)),
        "deny" => ("deny", Some(false)),
        _ => ("follow", None),
    };
    let member = members::read(click, member_id).await?;
    if member.user.bot {
        return Err(Stop::Told(panel(lang, "err_member_not_found")));
    }
    let done = {
        let _turn = enter(click).await?;
        let mut channel = OnDiscord::read(&click.around.guild_id, &click.channel_id).await?;
        let target = member_card::target(click, &channel, &member);
        if target.is_owner {
            return Err(Stop::Told(click.text(WARNING, "chat_exception_owner")));
        }
        let rights = &click.settings.staff_rights;
        // The same rule as for trusting them.
        let may = may_act_on(click.role, MemberAction::Trust, rights, &target, lang);
        may.map_err(|refusal| Stop::Told(click.icons.before(WARNING, &refusal.said)))?;
        let done = put(&click.around, &mut channel, member.id(), writes).await;
        done.map_err(Stop::from)
    };
    click.refresh_after(&done);
    done?;
    doors::redraw_card(click, &member).await;
    let choice = panel(lang, &format!("chat_exception_{choice}"));
    let values = [("name", member.shown_name()), ("choice", choice.as_str())];
    let text = panel_with(lang, "chat_exception_done", &values);
    click.answers.tell(click.icons.before(MESSAGE, &text)).await;
    Ok(())
}

/// Lets the member write or not, `None` for what the mode gives them. Within the turn of
/// the channel, just read. Nothing is remembered of what Discord refuses.
pub async fn put(
    around: &Around,
    channel: &mut OnDiscord,
    member_id: &str,
    writes: Option<bool>,
) -> Result<(), DiscordError> {
    let channel_id = channel.id.clone();
    let Some(open) = open::read(&channel_id) else {
        return Ok(());
    };
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let mode = WriteMode::in_fact(&open, &channel.rules, may_everyone_write);
    let place = voice::place_of(&around.guild_id, member_id);
    let is_present = place.as_deref() == Some(channel_id.as_str());
    let by_presence = writes.is_none() && mode == WriteMode::InVoice && is_present;

    let said = writes.or(by_presence.then_some(true));
    let member = Target::Member(member_id);
    channel
        .write(member, change_to(SEND_MESSAGES, said))
        .await?;
    let exceptions = open::change(&channel_id, |open| {
        match writes {
            Some(writes) => {
                open.write_exceptions.insert(member_id.to_string(), writes);
                // Being there decides no longer: leaving would take the exception with it.
                if open.origins.of(member_id) == Some(Origin::Presence) {
                    open.origins.forget(member_id);
                }
            }
            None => {
                open.write_exceptions.remove(member_id);
                if by_presence {
                    open.origins.mark(member_id, Origin::Presence);
                }
            }
        }
        open.write_exceptions.clone()
    });
    // It holds on Discord: only a restart would lose it.
    if let Some(exceptions) = exceptions
        && let Err(error) = open::save_write_exceptions(around.db(), &channel_id, &exceptions).await
    {
        tracing::warn!(%error, channel_id, "exceptions d'écriture du salon vocal non enregistrées");
    }
    Ok(())
}
