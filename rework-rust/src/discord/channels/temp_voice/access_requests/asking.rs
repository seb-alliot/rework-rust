//! The button of who is outside. Nothing of theirs is written in the channel itself.
use runique::prelude::tracing;

use base_discord::{
    requests::messages::Embed,
    server_content::server::{self, Member},
};
use guild_temp_voice::{
    acting::Action,
    open,
    requests::{Asked, RequestSettings},
};

use super::{card::RequestCard, delivery::deliver};
use crate::{
    actions::Stop,
    around::{Around, now_in_ms},
    channel::OnDiscord,
    clicks::click::Click,
    journal::lifetime::in_words,
    panel::icons::{CHECK, CROSS, CROWN, LOCK, UNLOCK, WARNING},
    sub_panels::{NEUTRAL, Screen},
    texts::{panel, panel_with},
    turns,
    writing::roles::reserved_role,
};

pub async fn ask(click: &mut Click<'_>) -> Result<(), Stop> {
    let around = &click.around;
    let settings = RequestSettings::read(around.db(), &around.guild_id).await;
    let was_refused = record(click, &settings).await?;
    let ends_at = now_in_ms() + settings.wait_ms;
    if let Err(why) = transmit(click, &settings, was_refused, ends_at).await {
        // Left waiting, they would expect an answer nobody can give.
        take_back(&click.around, &click.channel_id, &click.call.user_id).await;
        return Err(Stop::Told(panel(click.around.lang, why)));
    }
    let owner = [("owner", click.open.owner_id.as_str())];
    let sent = Embed {
        title: click.text(CHECK, "request_sent_title"),
        description: Some(panel_with(click.around.lang, "request_sent_desc", &owner)),
        color: NEUTRAL,
        ..Embed::default()
    };
    let screen = Screen::under(vec![sent], Vec::new());
    if let Err(failure) = click.answers.show(screen).await {
        let channel_id = &click.channel_id;
        tracing::warn!(%failure, channel_id, "demande d'accès envoyée sans pouvoir le dire");
    }
    Ok(())
}

/// Records the request, within the turn of the channel; gives whether they were refused not
/// long ago.
async fn record(click: &mut Click<'_>, settings: &RequestSettings) -> Result<bool, Stop> {
    let _turn = turns::wait_for_channel(&click.channel_id).await;
    click.look_again()?;
    if let Err(refusal) = click.may(Action::AskAccess) {
        return Err(Stop::Told(click.icons.before(CROWN, &refusal.said)));
    }
    // A panel from before the server turned them off still has the button.
    if !settings.are_enabled {
        return Err(Stop::Told(click.text(LOCK, "requests_disabled")));
    }
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    let channel = OnDiscord::read_alone(&around.guild_id, channel_id).await?;
    let is_reserved = reserved_role(around, channel_id).await.is_some();
    if !settings.may_be_asked(channel.rules.is_locked(), is_reserved) {
        return Err(Stop::Told(click.text(UNLOCK, "channel_open_just_join")));
    }

    let (member_id, now) = (click.call.user_id.as_str(), now_in_ms());
    let was_refused = click.open.requests.is_silenced(member_id, now);
    let asked = open::change(channel_id, |open| {
        open.requests.ask(member_id, settings, now)
    });
    let told = |icon: &str, name: &str, left: i64| {
        let duration = in_words(left, around.lang);
        let why = panel_with(around.lang, name, &[("duration", &duration)]);
        Err(Stop::Told(click.icons.before(icon, &why)))
    };
    match asked {
        None => Err(Stop::Told(panel(around.lang, "err_not_temp"))),
        Some(Asked::Silenced(left)) => told(CROSS, "request_cooldown", left),
        Some(Asked::AlreadyWaiting(left)) => told(WARNING, "request_pending", left),
        Some(Asked::Recorded) => {
            save(around, channel_id).await;
            Ok(was_refused)
        }
    }
}

/// Fails with the text that says why.
async fn transmit(
    click: &Click<'_>,
    settings: &RequestSettings,
    was_refused: bool,
    ends_at: i64,
) -> Result<(), &'static str> {
    let (around, channel_id) = (&click.around, click.channel_id.as_str());
    let Some(member) = who_asks(click).await else {
        return Err("err_profile_unreadable");
    };
    let icons = &click.icons;
    let card = RequestCard::of(around, icons, channel_id, &member, was_refused, ends_at);
    if deliver(around, settings, channel_id, &click.open.owner_id, &card).await {
        Ok(())
    } else {
        Err("err_request_undelivered")
    }
}

async fn who_asks(click: &Click<'_>) -> Option<Member> {
    let member_id = click.call.user_id.as_str();
    let asked = server::ask_member(&click.around.guild_id, member_id).await;
    asked.unwrap_or_else(|error| {
        tracing::warn!(%error, member_id, "auteur de la demande d'accès illisible");
        None
    })
}

async fn take_back(around: &Around, channel_id: &str, member_id: &str) {
    let _turn = turns::wait_for_channel(channel_id).await;
    open::change(channel_id, |open| open.requests.accept(member_id));
    save(around, channel_id).await;
}

/// A restart alone would lose it.
pub(super) async fn save(around: &Around, channel_id: &str) {
    if let Err(error) = open::save_panel_state(around.db(), channel_id).await {
        tracing::warn!(%error, channel_id, "demandes d'accès du salon vocal non enregistrées");
    }
}
