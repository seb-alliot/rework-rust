//! What becomes of those already in a channel that was just reserved for a role they don't
//! have: left there, moved, or taken out, as the server or the owner decides.
use runique::prelude::tracing;

use base_bot::told::voice_intents::{VoiceAct, announced};
use base_discord::{
    DiscordError,
    members::nickname_and_voice::{disconnect_or_why, move_to},
    requests::{
        a_few_at_once,
        messages::{
            Embed,
            components::{Component, Style},
        },
    },
    server_content::server::{self, kind},
};
use discord_shared::{language::said_with, voices::voice};
use guild_temp_voice::{
    acting::Action,
    open,
    reservation::{OverflowPlan, Present, without_role},
};

use crate::{
    actions::{Stop, allowed, enter},
    clicks::click::Click,
    panel::{
        buttons::button,
        icons::{CHECK, UNLOCK, VOICE, WARNING},
    },
    sub_panels::{ACCENT, Screen},
    texts::{panel, panel_with},
};

const MOST_AT_ONCE: usize = 5;

/// What the owner answers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Move,
    Disconnect,
}

/// Where they go.
struct Leaving {
    member_ids: Vec<String>,
    /// `None` out of any voice channel.
    to: Option<String>,
    /// They were to be moved, and no channel is set for it.
    lacks_channel: bool,
}

/// The reservation holds whatever becomes of this: nothing here fails.
pub async fn after_reserving(click: &mut Click<'_>, role_id: &str) {
    let member_ids = concerned(click, role_id).await;
    let reservation = &click.settings.reservation;
    let (to, lacks_channel) = match reservation.overflow_plan(&member_ids) {
        OverflowPlan::Nothing => return,
        OverflowPlan::Ask {
            fallback_channel_id,
        } => return ask(click, &member_ids, fallback_channel_id.is_some()).await,
        OverflowPlan::MoveTo(channel_id) => (Some(channel_id), false),
        OverflowPlan::Disconnect {
            for_want_of_channel,
        } => (None, for_want_of_channel),
    };
    let leaving = Leaving {
        member_ids,
        to,
        lacks_channel,
    };
    make_leave(click, leaving).await;
}

/// Those there without the role. Their roles are read again: someone may have just been
/// given it. Who can't be read is left alone.
async fn concerned(click: &Click<'_>, role_id: &str) -> Vec<String> {
    let guild_id = click.around.guild_id.as_str();
    let mut present: Vec<String> = voice::present_in(guild_id, &click.channel_id)
        .into_iter()
        .collect();
    present.sort();
    let asked = present.into_iter().map(|id| {
        let guild_id = guild_id.to_string();
        async move { server::read_member_again(&guild_id, &id).await }
    });
    let read = a_few_at_once(MOST_AT_ONCE, asked.collect()).await;
    let mut known: Vec<(String, bool, Vec<String>)> = Vec::new();
    for member in read {
        match member {
            Ok(member) => known.extend((*member).as_ref().map(|member| {
                let role_ids = member.role_ids().map(str::to_string).collect();
                (member.id().to_string(), member.user.bot, role_ids)
            })),
            Err(error) => {
                tracing::warn!(%error, guild_id, "membre du salon réservé illisible");
            }
        }
    }
    known.sort();
    let present: Vec<Present<'_>> = known
        .iter()
        .map(|(id, is_bot, role_ids)| Present {
            id,
            is_bot: *is_bot,
            role_ids,
        })
        .collect();
    without_role(&present, role_id, &click.open_now().owner_id)
}

/// The three ways out, asked to who reserved rather than decided for them.
async fn ask(click: &Click<'_>, member_ids: &[String], has_channel: bool) {
    let lang = click.around.lang;
    let (title, description) = if member_ids.len() > 1 {
        ("overflow_title_many", "overflow_desc_many")
    } else {
        ("overflow_title_one", "overflow_desc_one")
    };
    let count = member_ids.len().to_string();
    let title = panel_with(lang, title, &[("count", &count)]);
    let names: Vec<String> = member_ids.iter().map(|id| format!("<@{id}>")).collect();
    let names = names.join(", ");
    let embed = Embed {
        title: click.icons.before(WARNING, &title),
        description: Some(panel_with(lang, description, &[("names", &names)])),
        color: ACCENT,
        ..Embed::default()
    };
    let move_them = if has_channel {
        "btn_move_them"
    } else {
        "btn_move_them_none"
    };
    let answer = |style, action, name| button(style, action, panel(lang, name));
    let answers = vec![
        answer(Style::Secondary, "resa_rien", "btn_leave_them"),
        answer(Style::Primary, "resa_deplacer", move_them),
        answer(Style::Danger, "resa_deconnecter", "btn_disconnect_them"),
    ];
    let screen = Screen::under(vec![embed], vec![Component::buttons(answers)]);
    click.answers.ask(screen).await;
}

pub async fn leave_them(click: &Click<'_>) -> Result<(), Stop> {
    let text = click.text(CHECK, "overflow_nobody_moved");
    click.answers.tell(text).await;
    Ok(())
}

/// Who is concerned is looked at again: since the question, some may have left, come, or
/// been given the role.
pub async fn answered(click: &mut Click<'_>, wish: Wish) -> Result<(), Stop> {
    let role_id = {
        let _turn = enter(click).await?;
        allowed(click, Action::Reserve)?;
        open::reserved_role(click.around.db(), &click.channel_id).await?
    };
    let Some(role_id) = role_id else {
        return Err(Stop::Told(click.text(UNLOCK, "overflow_nothing_left")));
    };
    let member_ids = concerned(click, &role_id).await;
    if member_ids.is_empty() {
        return Err(Stop::Told(click.text(CHECK, "overflow_nobody_affected")));
    }
    click
        .answers
        .tell(click.text(VOICE, "overflow_working"))
        .await;
    let fallback = click.settings.reservation.fallback_channel_id.clone();
    let to = fallback.filter(|_| wish == Wish::Move);
    let leaving = Leaving {
        member_ids,
        lacks_channel: wish == Wish::Move && to.is_none(),
        to,
    };
    make_leave(click, leaving).await;
    Ok(())
}

/// Moves them, or takes them out, and tells how many.
async fn make_leave(click: &mut Click<'_>, leaving: Leaving) {
    let lang = click.around.lang;
    // The channel to go to may be gone since it was set: they leave all the same.
    let to = leaving.to.filter(|id| {
        let channel = click.around.server().channel(id);
        channel.is_some_and(|channel| channel.kind == kind::VOICE)
    });
    let mut gone = Vec::new();
    for member_id in leaving.member_ids {
        if is_gone(click, &member_id, to.as_deref()).await {
            gone.push(member_id);
        }
    }
    if gone.is_empty() {
        return;
    }
    let name = match (to.is_some(), gone.len()) {
        (true, 1) => "overflow_moved_one",
        (true, _) => "overflow_moved_many",
        (false, 1) => "overflow_disconnected_one",
        (false, _) => "overflow_disconnected_many",
    };
    let place = to.as_ref();
    let place = place.map(|id| panel_with(lang, "overflow_to", &[("channel", id)]));
    let why = leaving
        .lacks_channel
        .then(|| panel(lang, "overflow_no_fallback"));
    let count = gone.len().to_string();
    let values = [
        ("count", count.as_str()),
        ("where", place.as_deref().unwrap_or_default()),
        ("why", why.as_deref().unwrap_or_default()),
    ];
    let text = panel_with(lang, name, &values);
    click.outcome.without_role = gone;
    click.outcome.moved_to = to;
    click.answers.tell(click.icons.before(VOICE, &text)).await;
}

/// Whether they left the channel by this. The journal of the server is told who asked.
async fn is_gone(click: &Click<'_>, member_id: &str, to: Option<&str>) -> bool {
    let (around, lang) = (&click.around, click.around.lang);
    let guild_id = around.guild_id.as_str();
    if voice::place_of(guild_id, member_id).as_deref() != Some(click.channel_id.as_str()) {
        return false;
    }
    let reason = panel(lang, "audit_reserved_role");
    let tag = click.call.user_tag();
    let author = said_with(lang, "log_tempvoice_author_reserved", &[("tag", &tag)]);
    let kind = match to {
        Some(_) => VoiceAct::Move,
        None => VoiceAct::Disconnect,
    };
    let act = async {
        match to {
            Some(channel_id) => move_to(guild_id, member_id, channel_id, &reason).await,
            None => disconnect_or_why(guild_id, member_id, &reason)
                .await
                .map_err(DiscordError::from),
        }
    };
    let done = announced(guild_id, member_id, kind, &author, act).await;
    if let Err(error) = &done {
        let channel_id = &click.channel_id;
        tracing::warn!(%error, channel_id, member_id, "membre sans le rôle non sorti du salon réservé");
    }
    done.is_ok()
}
