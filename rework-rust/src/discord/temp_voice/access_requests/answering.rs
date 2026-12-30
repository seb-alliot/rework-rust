//! The owner lets in who asked, refuses, or refuses and bans.
use base_discord::{
    requests::changes::Target,
    server_content::server::{self, Member},
};
use guild_temp_voice::{
    acting::{MemberAction, may_act_on},
    open,
    requests::RequestSettings,
    rights::BANNED,
};

use super::{asking::save, told_back};
use crate::{
    actions::{Stop, enter, members::take_out_if_there},
    around::now_in_ms,
    channel::{
        OnDiscord,
        trusting::{let_in, offered_to_member},
    },
    clicks::{asked::Asked, click::Click},
    panel::icons::{BAN, CHECK, CROSS, LOCK, WARNING},
    sent_message::SentMessage,
    sub_panels::member_card,
    texts::{panel, panel_with},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    LetIn,
    Refuse,
    Ban,
}

enum Done {
    /// With the name of the channel they may enter.
    LetIn(String),
    Refused,
    Banned,
    /// The card can still be clicked once the request is over.
    TooLate,
}

pub async fn answer(click: &mut Click<'_>, asked: &Asked<'_>, answer: Answer) -> Result<(), Stop> {
    let (db, guild_id) = (click.around.db(), &click.around.guild_id);
    let settings = RequestSettings::read(db, guild_id).await;
    may_answer(click, &settings)?;
    let member_id = asked.member_id.unwrap_or_default();
    let member = server::ask_member(guild_id, member_id).await?;
    let lang = click.around.lang;
    let Some(member) = member else {
        return Err(Stop::Told(panel(lang, "err_member_not_found_server")));
    };

    let done = settle(click, &settings, &member, answer).await;
    // Refusing changes nothing of what the panel shows.
    if !matches!(done, Ok(Done::Refused | Done::TooLate)) {
        click.refresh_after(&done);
    }
    let done = done?;
    let (icon, on_card, told) = match &done {
        Done::LetIn(_) => (CHECK, "allowed_in", "allowed_to_join"),
        Done::Refused => (CROSS, "denied", "denied"),
        Done::Banned => (BAN, "denied_banned_card", "denied_banned_reply"),
        Done::TooLate => (WARNING, "request_expired_card", "request_expired_reply"),
    };
    let text = |name: &str| {
        let text = panel_with(lang, name, &[("name", member.shown_name())]);
        click.icons.before(icon, &text)
    };
    let (on_card, told) = (text(on_card), text(told));
    if done.is_ban() {
        let reason = "audit_request_denied_ban";
        take_out_if_there(click, member.id(), reason, "author_request_denied").await;
    }
    if let Some(card) = SentMessage::clicked(asked) {
        card.close(on_card).await;
    }
    match done {
        Done::LetIn(channel_name) => {
            told_back::accepted(click, member.id(), &channel_name).await;
        }
        Done::Refused | Done::Banned => {
            told_back::refused(click, member.id(), settings.silence_ms).await;
        }
        Done::TooLate => {}
    }
    click.answers.tell(told).await;
    Ok(())
}

impl Done {
    const fn is_ban(&self) -> bool {
        matches!(self, Self::Banned)
    }
}

fn may_answer(click: &Click<'_>, settings: &RequestSettings) -> Result<(), Stop> {
    let may = settings.may_answer(click.role, click.around.lang);
    may.map_err(|refusal| Stop::Told(click.icons.before(LOCK, &refusal.said)))
}

/// Within the turn of the channel. The request is only over once Discord took the answer:
/// until then, another may be given.
async fn settle(
    click: &mut Click<'_>,
    settings: &RequestSettings,
    member: &Member,
    answer: Answer,
) -> Result<Done, Stop> {
    let _turn = enter(click).await?;
    may_answer(click, settings)?;
    let (around, member_id) = (&click.around, member.id());
    if !click.open.requests.is_waiting(member_id, now_in_ms()) {
        return Ok(Done::TooLate);
    }
    let done = match answer {
        Answer::LetIn => {
            let mut channel = OnDiscord::read(&around.guild_id, &click.channel_id).await?;
            let Some(offered) = offered_to_member(around, &channel, member) else {
                let name = [("name", member.shown_name())];
                let why = panel_with(around.lang, "err_category_denies", &name);
                return Err(Stop::Told(why));
            };
            let_in(&mut channel, &click.open, member_id, offered).await?;
            Done::LetIn(channel.name)
        }
        Answer::Ban => {
            let mut channel = OnDiscord::read(&around.guild_id, &click.channel_id).await?;
            let target = member_card::target(click, &channel, member);
            let rights = &click.settings.staff_rights;
            let may = may_act_on(click.role, MemberAction::Ban, rights, &target, around.lang);
            may.map_err(|refusal| Stop::Told(click.icons.before(WARNING, &refusal.said)))?;
            channel.write(Target::Member(member_id), BANNED).await?;
            Done::Banned
        }
        Answer::Refuse => Done::Refused,
    };
    open::change(&click.channel_id, |open| match done {
        Done::LetIn(_) => open.requests.accept(member_id),
        _ => {
            if done.is_ban() {
                open.origins.forget(member_id);
            }
            open.requests.refuse(member_id, settings, now_in_ms());
        }
    });
    save(around, &click.channel_id).await;
    Ok(done)
}
