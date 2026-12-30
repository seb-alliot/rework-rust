//! When the owner changes who writes, they are asked in private what becomes of the
//! exception of each member there.
use std::sync::{Mutex, MutexGuard, PoisonError};

use runique::{
    prelude::{Arc, HashMap, LazyLock, tracing},
    translation::Lang,
};

use base_discord::{
    requests::messages::{
        Message, SentInPrivate,
        components::{Component, Style},
        edit, remove, tell_and_locate,
    },
    server_content::server::{self, Member},
};
use discord_shared::voice;
use guild_temp_voice::{
    open,
    own_settings::{ask_about, not_asked_about},
    presentation::Components,
    writing::WriteMode,
};

use super::{Stop, members, write_exception::put};
use crate::{
    channel::OnDiscord,
    clicks::{click::Click, doors},
    panel::{
        buttons::button,
        icons::{LOCK, MESSAGE, WARNING},
    },
    sub_panels::notice,
    texts::{panel, panel_with},
    turns,
    writing::lets_write,
};

/// The owner asked, then the member it is about.
type About = (String, String);

/// The questions without an answer yet, by channel: another change writes over them.
static WAITING: LazyLock<Mutex<HashMap<String, HashMap<About, SentInPrivate>>>> =
    LazyLock::new(Mutex::default);

fn waiting() -> MutexGuard<'static, HashMap<String, HashMap<About, SentInPrivate>>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn forget_channel(channel_id: &str) {
    waiting().remove(channel_id);
}

/// Takes the question out of those that wait.
fn take(channel_id: &str, about: &About) -> Option<SentInPrivate> {
    let mut waiting = waiting();
    let of_channel = waiting.get_mut(channel_id)?;
    let sent = of_channel.remove(about);
    if of_channel.is_empty() {
        waiting.remove(channel_id);
    }
    sent
}

fn keep(channel_id: &str, about: About, sent: SentInPrivate) {
    // Closed while it was sent: nothing would ever forget it.
    if open::is_open(channel_id) {
        let mut waiting = waiting();
        let of_channel = waiting.entry(channel_id.to_string()).or_default();
        of_channel.insert(about, sent);
    }
}

/// The three answers, closed once one is given.
pub fn buttons(member_id: &str, channel_id: &str, lang: Lang, is_closed: bool) -> Component {
    let answer = |action: &str, name: &str, style| {
        let id = format!("{action}:{member_id}:{channel_id}");
        button(style, &id, panel(lang, name)).disabled(is_closed)
    };
    Component::buttons(vec![
        answer("ecr_appliquer", "chat_ask_apply", Style::Primary),
        answer("ecr_garder", "chat_ask_keep", Style::Secondary),
        answer("ecr_jamais", "chat_ask_never", Style::Secondary),
    ])
}

/// One message for each member there whose exception goes against the new mode, `None` for
/// what the category says. Only for the owner, and never within the turn of the channel.
/// `channel` is as the change left it.
pub async fn ask(
    click: &Click<'_>,
    channel: &OnDiscord,
    former: Option<WriteMode>,
    next: Option<WriteMode>,
) {
    if !click.is_owner() || former == next {
        return;
    }
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    let guild_id = around.guild_id.as_str();
    let mut exceptions: Vec<(String, bool)> =
        click.open_now().write_exceptions.into_iter().collect();
    let present = voice::present_in(guild_id, channel_id);
    exceptions.retain(|(member_id, _)| present.contains(member_id));
    if exceptions.is_empty() {
        return;
    }
    exceptions.sort();
    let owner_id = click.call.user_id.as_str();
    let silenced = not_asked_about(around.db(), guild_id, owner_id).await;
    exceptions.retain(|(member_id, _)| !silenced.contains(member_id));

    let _turn = turns::wait_for_questions(channel_id).await;
    // A later change asks its own questions, and may have passed before.
    if click.open_now().write_mode != next {
        return;
    }
    for (member_id, writes) in exceptions {
        let member = server::member(guild_id, &member_id).await;
        let member = member.unwrap_or_else(|error| {
            tracing::warn!(%error, member_id, "membre de la question d'écriture illisible");
            Arc::new(None)
        });
        let member = (*member).as_ref();
        if writes != lets_write(around, channel, next, member) {
            let question = question(click, channel, &member_id, member, writes, next);
            send(click, (owner_id.to_string(), member_id), question).await;
        }
    }
}

fn question(
    click: &Click<'_>,
    channel: &OnDiscord,
    member_id: &str,
    member: Option<&Member>,
    writes: bool,
    next: Option<WriteMode>,
) -> Message {
    let lang = click.around.lang;
    let exception = if writes {
        "chat_exception_allow"
    } else {
        "chat_exception_deny"
    };
    let exception = panel(lang, exception);
    let mode = next.map_or_else(
        || panel(lang, "mode_inherit_label"),
        |mode| mode.label(lang),
    );
    let values = [
        ("name", member.map_or(member_id, Member::shown_name)),
        ("exception", exception.as_str()),
        ("mode", mode.as_str()),
        ("channel", channel.name.as_str()),
    ];
    let text = panel_with(lang, "chat_ask", &values);
    Message {
        embeds: vec![notice(click.icons.before(MESSAGE, &text))],
        components: Some(vec![buttons(member_id, &channel.id, lang, false)]),
        keeps_embeds: click.presentation.components == Components::Embed,
        ..Message::default()
    }
}

/// Over the one that waits about the same member, else as a new one.
async fn send(click: &Click<'_>, about: About, question: Message) {
    const NO_REASON: &str = "";

    let channel_id = click.channel_id.as_str();
    if let Some(sent) = take(channel_id, &about) {
        let (conversation_id, message_id) = (&sent.channel_id, &sent.message_id);
        let Err(error) = edit(conversation_id, message_id, &question).await else {
            return keep(channel_id, about, sent);
        };
        // Removed by hand, or made of containers when it may no longer be: replaced.
        tracing::debug!(%error, channel_id, "question d'écriture non réécrite");
        if let Err(error) = remove(conversation_id, message_id, NO_REASON).await {
            tracing::debug!(%error, channel_id, "ancienne question d'écriture non supprimée");
        }
    }
    match tell_and_locate(&about.0, question, &click.around.sent_from()).await {
        Ok(sent) => keep(channel_id, about, sent),
        Err(refusal) => {
            let (owner_id, why) = (&about.0, refusal.in_full());
            tracing::warn!(owner_id, why, "question d'écriture non remise");
        }
    }
}

/// One of the three answers. Everything is looked at again: who owns the channel, who is
/// there, what the exception is.
pub async fn answered(click: &mut Click<'_>, member_id: &str, action: &str) -> Result<(), Stop> {
    let done = answer(click, member_id, action).await;
    if !matches!(done, Err(Stop::Failed(_))) {
        let about = (click.call.user_id.clone(), member_id.to_string());
        take(&click.channel_id, &about);
    }
    if action == "ecr_appliquer" {
        click.refresh_after(&done);
    }
    click.answers.tell(done?).await;
    Ok(())
}

async fn answer(click: &mut Click<'_>, member_id: &str, action: &str) -> Result<String, Stop> {
    let guild_id = click.around.guild_id.clone();
    let member = server::member(&guild_id, member_id).await?;
    let name = (*member).as_ref().map_or(member_id, Member::shown_name);

    let _turn = turns::wait_for_channel(&click.channel_id).await;
    click.look_again()?;
    let lang = click.around.lang;
    let refused = |text: String| Stop::Told(click.icons.before(WARNING, &text));
    if !click.is_owner() {
        let stop = refused(panel(lang, "chat_ask_not_owner"));
        click.outcome.is_refused = true;
        return Err(stop);
    }
    let about_them = |text: &str| panel_with(lang, text, &[("name", name)]);
    let place = voice::place_of(&guild_id, member_id);
    if place.as_deref() != Some(click.channel_id.as_str()) {
        let stop = refused(about_them("chat_ask_gone"));
        click.outcome.is_refused = true;
        return Err(stop);
    }
    let around = &click.around;
    let text = if !click.open.write_exceptions.contains_key(member_id) {
        "chat_ask_no_exception"
    } else if action == "ecr_appliquer" {
        let mut channel = OnDiscord::read(&guild_id, &click.channel_id).await?;
        put(around, &mut channel, member_id, None).await?;
        "chat_ask_applied"
    } else if action == "ecr_jamais" {
        let owner_id = &click.call.user_id;
        ask_about(around.db(), &guild_id, owner_id, member_id, false).await?;
        "chat_ask_never_done"
    } else {
        "chat_ask_kept"
    };
    Ok(click.icons.before(MESSAGE, &about_them(text)))
}

/// From the card: the owner said not to be asked about them again, and changes their mind.
pub async fn ask_again(click: &mut Click<'_>, member_id: &str) -> Result<(), Stop> {
    let member = members::read(click, member_id).await?;
    let lang = click.around.lang;
    click.look_again()?;
    // It is their choice: the staff doesn't take it back for them.
    if !click.is_owner() {
        click.outcome.is_refused = true;
        return Err(Stop::Told(click.text(LOCK, "err_owner_only")));
    }
    let around = &click.around;
    let owner_id = &click.call.user_id;
    ask_about(around.db(), &around.guild_id, owner_id, member.id(), true).await?;
    doors::redraw_card(click, &member).await;
    let text = panel_with(
        lang,
        "chat_ask_reset_done",
        &[("name", member.shown_name())],
    );
    click.answers.tell(click.icons.before(MESSAGE, &text)).await;
    Ok(())
}
